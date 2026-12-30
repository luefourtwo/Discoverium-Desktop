//! Codeberg (Forgejo) releases (port of upstream `app_sources/codeberg.dart`
//! and `forgejo_pagination.dart`). Forgejo's release API has the same shape
//! as GitHub's, so releases are picked the same way.
//!
//! The saved Codeberg token (`forgejo-creds`) goes to codeberg.org only, as
//! upstream scopes it; other Forgejo hosts would never see it.

use anyhow::{anyhow, bail};
use async_trait::async_trait;
use url::Url;

use super::config::{self, Auth};
use super::github::{GhRelease, GitHub};
use super::{CommonSettings, ReleasePage, Source};
use crate::model::{AppNames, Release};

pub const CODEBERG: &str = "codeberg.org";

/// Forgejo's page size limit on codeberg.org is 50.
const PAGE: u32 = 50;
/// Releases per page when listing versions.
const VERSIONS_PER_PAGE: u32 = 30;

#[derive(Debug, Clone, Default)]
pub struct Codeberg;

impl Codeberg {
    fn owner_repo(url: &Url) -> anyhow::Result<(String, String)> {
        let mut seg = url.path_segments().ok_or_else(|| anyhow!("no path"))?;
        match (seg.next().filter(|s| !s.is_empty()), seg.next().filter(|s| !s.is_empty())) {
            (Some(o), Some(r)) => Ok((o.to_string(), r.trim_end_matches(".git").to_string())),
            _ => bail!("not a Codeberg repository URL: {url}"),
        }
    }

    async fn fetch(&self, client: &reqwest::Client, standard_url: &Url, limit: u32, page: u32) -> anyhow::Result<Vec<GhRelease>> {
        let (o, r) = Self::owner_repo(standard_url)?;
        let url = format!("https://{CODEBERG}/api/v1/repos/{o}/{r}/releases?limit={limit}&page={page}");
        let token = config::current().forgejo_token;
        config::api_get(client, &url, CODEBERG, token.as_deref(), Auth::TokenHeader, "Codeberg")
            .await?
            .json("Releases")
    }
}

#[async_trait]
impl Source for Codeberg {
    fn name(&self) -> &'static str {
        "Codeberg"
    }

    fn hosts(&self) -> &'static [&'static str] {
        &[CODEBERG]
    }

    fn standardize_url(&self, url: &Url) -> anyhow::Result<Url> {
        let (o, r) = Self::owner_repo(url)?;
        Ok(Url::parse(&format!("https://{CODEBERG}/{o}/{r}"))?)
    }

    fn names(&self, standard_url: &Url) -> AppNames {
        let (author, name) = Self::owner_repo(standard_url).unwrap_or_default();
        AppNames { author, name }
    }

    async fn latest_release(&self, client: &reqwest::Client, standard_url: &Url, settings: &CommonSettings) -> anyhow::Result<Release> {
        // Upstream reads up to 10 pages of 50; the newest page is nearly
        // always enough, so a second page is read only when nothing passed.
        let first = self.fetch(client, standard_url, PAGE, 1).await?;
        let full = first.len() as u32 == PAGE;
        match GitHub::pick(first, settings) {
            Ok(r) => Ok(r),
            Err(_) if full && settings.fallback_to_older_releases => GitHub::pick(self.fetch(client, standard_url, PAGE, 2).await?, settings),
            Err(e) => Err(e),
        }
    }

    async fn repo_info(&self, client: &reqwest::Client, standard_url: &Url) -> anyhow::Result<super::RepoInfo> {
        #[derive(serde::Deserialize)]
        struct Repo {
            #[serde(default)]
            archived: bool,
            html_url: Option<String>,
        }
        let (o, r) = Self::owner_repo(standard_url)?;
        let token = config::current().forgejo_token;
        let url = format!("https://{CODEBERG}/api/v1/repos/{o}/{r}");
        let repo: Repo = config::api_get(client, &url, CODEBERG, token.as_deref(), Auth::TokenHeader, "Codeberg").await?.json("Repo")?;
        Ok(super::RepoInfo { archived: Some(repo.archived), web_url: repo.html_url })
    }

    async fn revision(&self, client: &reqwest::Client, standard_url: &Url, watch: &super::Watch) -> anyhow::Result<super::Revision> {
        use super::{path_segments, query_value, Revision, Watch};
        #[derive(serde::Deserialize)]
        struct Tag {
            name: String,
        }
        #[derive(serde::Deserialize)]
        struct CommitInner {
            message: String,
        }
        #[derive(serde::Deserialize)]
        struct Commit {
            sha: String,
            commit: CommitInner,
        }
        #[derive(serde::Deserialize)]
        struct Content {
            sha: String,
        }
        let (o, r) = Self::owner_repo(standard_url)?;
        let base = format!("https://{CODEBERG}/api/v1/repos/{o}/{r}");
        let token = config::current().forgejo_token;
        let get = |url: String| {
            let token = token.clone();
            async move { config::api_get(client, &url, CODEBERG, token.as_deref(), Auth::TokenHeader, "Codeberg").await }
        };
        match watch {
            Watch::Tag => {
                let t: Vec<Tag> = get(format!("{base}/tags?limit=1")).await?.json("Tags")?;
                t.first().map(|t| Revision::tag(&t.name)).ok_or_else(|| anyhow::Error::new(super::NoTagsYet))
            }
            Watch::Commit { branch } => {
                let b = branch.as_deref().map(|b| format!("&sha={}", query_value(b))).unwrap_or_default();
                let c: Vec<Commit> = get(format!("{base}/commits?limit=1&stat=false{b}")).await?.json("Commits")?;
                c.first().map(|c| Revision::sha(&c.sha, &c.commit.message)).ok_or_else(|| anyhow::anyhow!("no commits"))
            }
            Watch::File { branch, path } => {
                let b = branch.as_deref().map(|b| format!("?ref={}", query_value(b))).unwrap_or_default();
                let c: Content = get(format!("{base}/contents/{}{b}", path_segments(path))).await?.json("File")?;
                Ok(Revision::sha(&c.sha, ""))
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
    fn standardizes_codeberg_urls() {
        let c = Codeberg;
        for raw in [
            "https://codeberg.org/forgejo/forgejo",
            "https://codeberg.org/forgejo/forgejo/releases/tag/v1",
            "https://www.codeberg.org/forgejo/forgejo.git",
        ] {
            assert_eq!(c.standardize_url(&Url::parse(raw).unwrap()).unwrap().as_str(), "https://codeberg.org/forgejo/forgejo", "{raw}");
        }
        assert!(c.standardize_url(&Url::parse("https://codeberg.org/forgejo").unwrap()).is_err());
        assert!(c.matches_host("codeberg.org") && c.matches_host("www.codeberg.org") && !c.matches_host("gitea.com"));
    }

    #[test]
    fn reads_forgejo_releases_like_github_ones() {
        let json = r#"[{"tag_name":"v2.0","name":"","body":"notes","html_url":"https://codeberg.org/a/b/releases/tag/v2.0",
            "prerelease":false,"draft":false,"published_at":"2026-12-01T10:00:00Z",
            "assets":[{"name":"b-2.0-x86_64.AppImage","browser_download_url":"https://codeberg.org/a/b/releases/download/v2.0/b-2.0-x86_64.AppImage","size":1234}]}]"#;
        let releases: Vec<GhRelease> = serde_json::from_str(json).unwrap();
        let r = GitHub::pick(releases, &CommonSettings::default()).unwrap();
        assert_eq!(r.version, "v2.0");
        assert_eq!(r.assets[0].name, "b-2.0-x86_64.AppImage");
        assert_eq!(r.assets[0].size, Some(1234));
    }
}
