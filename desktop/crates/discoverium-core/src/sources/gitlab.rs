//! GitLab releases (port of upstream `app_sources/gitlab.dart`).
//!
//! Projects can sit in nested groups (`gitlab.com/group/sub/project`), so
//! the path up to GitLab's `/-/` marker is the project. A release's files are
//! its asset links plus files uploaded into its description. The token
//! (`gitlab-creds`) is sent as `Authorization: Bearer` to gitlab.com only (dropped on any
//! redirect to another host).

use anyhow::bail;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use url::Url;

use super::config::{self, Auth};
use super::github::{GhAsset, GhRelease, GitHub};
use super::{CommonSettings, ReleasePage, Source};
use crate::model::{AppNames, Release};

pub const GITLAB: &str = "gitlab.com";

/// GitLab's page size limit is 100.
const PAGE: u32 = 100;
const VERSIONS_PER_PAGE: u32 = 30;

#[derive(Debug, Clone, Default)]
pub struct GitLab;

#[derive(Debug, Deserialize)]
struct GlLink {
    name: Option<String>,
    url: Option<String>,
    direct_asset_url: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct GlAssets {
    #[serde(default)]
    links: Vec<GlLink>,
}

#[derive(Debug, Deserialize)]
struct GlRelease {
    tag_name: Option<String>,
    name: Option<String>,
    description: Option<String>,
    released_at: Option<DateTime<Utc>>,
    created_at: Option<DateTime<Utc>>,
    /// A release dated in the future (GitLab's "upcoming release").
    #[serde(default)]
    upcoming_release: bool,
    #[serde(default)]
    assets: GlAssets,
}

impl GitLab {
    /// The project path ("group/sub/project"): everything before `/-/`.
    fn project_path(url: &Url) -> anyhow::Result<String> {
        let segs: Vec<&str> = url
            .path_segments()
            .map(|s| s.take_while(|p| *p != "-").filter(|p| !p.is_empty()).collect())
            .unwrap_or_default();
        if segs.len() < 2 || segs.len() > 21 {
            bail!("not a GitLab project URL: {url}");
        }
        let mut path = segs.join("/");
        if let Some(p) = path.strip_suffix(".git") {
            path = p.to_string();
        }
        Ok(path)
    }

    /// Files uploaded into a release description: markdown links to
    /// `/uploads/…`, which belong to the project.
    fn uploads_in(description: &str, standard_url: &str) -> Vec<GhAsset> {
        description
            .split("](")
            .skip(1)
            .filter_map(|rest| rest.split(')').next())
            .filter(|link| link.starts_with("/uploads/"))
            .filter_map(|link| {
                let name = link.rsplit('/').next()?.to_string();
                name.contains('.').then(|| GhAsset {
                    name,
                    browser_download_url: format!("{standard_url}{link}"),
                    size: None,
                    digest: None,
                })
            })
            .collect()
    }

    /// GitLab's release in the shape the GitHub picker reads.
    fn to_gh(r: GlRelease, standard_url: &str) -> Option<GhRelease> {
        let tag = r.tag_name.or_else(|| r.name.clone())?;
        let job_file = format!("{standard_url}/-/jobs/");
        let mut assets: Vec<GhAsset> = r
            .assets
            .links
            .into_iter()
            .filter_map(|l| {
                let mut url = l.direct_asset_url.or(l.url).filter(|u| !u.is_empty())?;
                // A job artifact's /file/ page is HTML; /raw/ is the file.
                if url.starts_with(&job_file) && url.contains("/artifacts/file/") {
                    url = url.replacen("/artifacts/file/", "/artifacts/raw/", 1);
                }
                let name = l
                    .name
                    .filter(|n| !n.is_empty())
                    .or_else(|| url.rsplit('/').next().map(String::from))?;
                Some(GhAsset { name, browser_download_url: url, size: None, digest: None })
            })
            .collect();
        for up in Self::uploads_in(r.description.as_deref().unwrap_or(""), standard_url) {
            if !assets.iter().any(|a| a.name == up.name) {
                assets.push(up);
            }
        }
        Some(GhRelease {
            html_url: Some(format!("{standard_url}/-/releases/{}", urlencode(&tag))),
            tag_name: tag,
            name: r.name,
            body: r.description,
            prerelease: r.upcoming_release,
            draft: false,
            published_at: r.released_at.or(r.created_at),
            assets,
        })
    }

    async fn fetch(&self, client: &reqwest::Client, standard_url: &Url, per_page: u32, page: u32) -> anyhow::Result<Vec<GhRelease>> {
        let path = Self::project_path(standard_url)?;
        let url = format!("https://{GITLAB}/api/v4/projects/{}/releases?per_page={per_page}&page={page}", urlencode(&path));
        let token = config::current().gitlab_token;
        let raw: Vec<GlRelease> = config::api_get(client, &url, GITLAB, token.as_deref(), Auth::Bearer, "GitLab")
            .await?
            .json("Releases")?;
        let base = standard_url.as_str().trim_end_matches('/');
        Ok(raw.into_iter().filter_map(|r| Self::to_gh(r, base)).collect())
    }
}

fn urlencode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>().replace('+', "%20")
}

#[async_trait]
impl Source for GitLab {
    fn name(&self) -> &'static str {
        "GitLab"
    }

    fn hosts(&self) -> &'static [&'static str] {
        &[GITLAB]
    }

    fn standardize_url(&self, url: &Url) -> anyhow::Result<Url> {
        Ok(Url::parse(&format!("https://{GITLAB}/{}", Self::project_path(url)?))?)
    }

    fn names(&self, standard_url: &Url) -> AppNames {
        // As upstream: the first part is the author, the last the name.
        let path = Self::project_path(standard_url).unwrap_or_default();
        let author = path.split('/').next().unwrap_or_default().to_string();
        let name = path.rsplit('/').next().unwrap_or_default().to_string();
        AppNames { author, name }
    }

    async fn latest_release(&self, client: &reqwest::Client, standard_url: &Url, settings: &CommonSettings) -> anyhow::Result<Release> {
        let releases = self.fetch(client, standard_url, PAGE, 1).await?;
        if releases.is_empty() {
            bail!("no releases found");
        }
        GitHub::pick(releases, settings)
    }

    async fn repo_info(&self, client: &reqwest::Client, standard_url: &Url) -> anyhow::Result<super::RepoInfo> {
        #[derive(Deserialize)]
        struct Project {
            #[serde(default)]
            archived: bool,
            web_url: Option<String>,
        }
        let url = format!("https://{GITLAB}/api/v4/projects/{}", urlencode(&Self::project_path(standard_url)?));
        let token = config::current().gitlab_token;
        let p: Project = config::api_get(client, &url, GITLAB, token.as_deref(), Auth::Bearer, "GitLab").await?.json("Project")?;
        Ok(super::RepoInfo { archived: Some(p.archived), web_url: p.web_url })
    }

    async fn revision(&self, client: &reqwest::Client, standard_url: &Url, watch: &super::Watch) -> anyhow::Result<super::Revision> {
        use super::{query_value, Revision, Watch};
        #[derive(Deserialize)]
        struct Tag {
            name: String,
        }
        #[derive(Deserialize)]
        struct Commit {
            id: String,
            #[serde(default)]
            title: String,
        }
        #[derive(Deserialize)]
        struct File {
            blob_id: String,
        }
        let base = format!("https://{GITLAB}/api/v4/projects/{}/repository", urlencode(&Self::project_path(standard_url)?));
        let token = config::current().gitlab_token;
        let get = |url: String| {
            let token = token.clone();
            async move { config::api_get(client, &url, GITLAB, token.as_deref(), Auth::Bearer, "GitLab").await }
        };
        match watch {
            Watch::Tag => {
                let t: Vec<Tag> = get(format!("{base}/tags?per_page=1")).await?.json("Tags")?;
                t.first().map(|t| Revision::tag(&t.name)).ok_or_else(|| anyhow::Error::new(super::NoTagsYet))
            }
            Watch::Commit { branch } => {
                let b = branch.as_deref().map(|b| format!("&ref_name={}", query_value(b))).unwrap_or_default();
                let c: Vec<Commit> = get(format!("{base}/commits?per_page=1{b}")).await?.json("Commits")?;
                c.first().map(|c| Revision::sha(&c.id, &c.title)).ok_or_else(|| anyhow::anyhow!("no commits"))
            }
            Watch::File { branch, path } => {
                // GitLab wants the whole path as one encoded segment.
                let p = urlencode(path.trim_matches('/'));
                let f: File = get(format!("{base}/files/{p}?ref={}", query_value(branch.as_deref().unwrap_or("HEAD")))).await?.json("File")?;
                Ok(Revision::sha(&f.blob_id, ""))
            }
        }
    }

    async fn releases(&self, client: &reqwest::Client, standard_url: &Url, settings: &CommonSettings, page: u32) -> anyhow::Result<ReleasePage> {
        let raw = self.fetch(client, standard_url, VERSIONS_PER_PAGE, page.max(1)).await?;
        let more = raw.len() as u32 == VERSIONS_PER_PAGE;
        Ok(ReleasePage { releases: GitHub::list(raw, settings), more })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standardizes_nested_projects() {
        let g = GitLab;
        for (raw, want) in [
            ("https://gitlab.com/inkscape/inkscape", "https://gitlab.com/inkscape/inkscape"),
            ("https://gitlab.com/inkscape/inkscape/-/releases", "https://gitlab.com/inkscape/inkscape"),
            ("https://gitlab.com/group/sub/project/-/tags/v1", "https://gitlab.com/group/sub/project"),
            ("https://www.gitlab.com/a/b.git", "https://gitlab.com/a/b"),
        ] {
            assert_eq!(g.standardize_url(&Url::parse(raw).unwrap()).unwrap().as_str(), want, "{raw}");
        }
        assert!(g.standardize_url(&Url::parse("https://gitlab.com/inkscape").unwrap()).is_err());
        let names = g.names(&Url::parse("https://gitlab.com/group/sub/project").unwrap());
        assert_eq!((names.author.as_str(), names.name.as_str()), ("group", "project"));
        assert_eq!(urlencode("group/sub/project"), "group%2Fsub%2Fproject");
    }

    #[test]
    fn reads_links_uploads_and_job_artifacts() {
        let json = r#"[{"tag_name":"v1.2","name":"Version 1.2","released_at":"2026-12-01T10:00:00Z",
            "description":"Get it here: [setup](/uploads/abc123/tool-1.2-setup.exe) and [notes](https://example.com/notes)",
            "assets":{"links":[
              {"name":"Linux AppImage","url":"https://gitlab.com/g/tool/-/jobs/42/artifacts/file/tool-1.2.AppImage"},
              {"name":"tool-1.2-win64.zip","url":"https://x.example/tool.zip","direct_asset_url":"https://gitlab.com/g/tool/-/releases/v1.2/downloads/tool-1.2-win64.zip"}
            ],"sources":[{"format":"zip","url":"https://gitlab.com/g/tool/-/archive/v1.2/tool-v1.2.zip"}]}},
            {"name":"no tag here"}]"#;
        let raw: Vec<GlRelease> = serde_json::from_str(json).unwrap();
        let gh: Vec<GhRelease> = raw.into_iter().filter_map(|r| GitLab::to_gh(r, "https://gitlab.com/g/tool")).collect();
        assert_eq!(gh.len(), 2, "a release without a tag uses its name");
        let r = GitHub::pick(gh, &CommonSettings::default()).unwrap();
        assert_eq!(r.version, "v1.2");
        assert_eq!(r.title.as_deref(), Some("Version 1.2"));
        assert_eq!(r.url.as_deref(), Some("https://gitlab.com/g/tool/-/releases/v1.2"));
        let urls: Vec<&str> = r.assets.iter().map(|a| a.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://gitlab.com/g/tool/-/jobs/42/artifacts/raw/tool-1.2.AppImage",
                "https://gitlab.com/g/tool/-/releases/v1.2/downloads/tool-1.2-win64.zip",
                "https://gitlab.com/g/tool/uploads/abc123/tool-1.2-setup.exe",
            ],
            "direct link preferred, artifact /file/ becomes /raw/, uploads included, source archives left out"
        );
        assert_eq!(r.assets[2].name, "tool-1.2-setup.exe");
    }
}
