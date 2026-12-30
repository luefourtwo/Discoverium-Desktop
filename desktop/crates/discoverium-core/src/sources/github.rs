//! GitHub releases (port of upstream `app_sources/github.dart`, core path).

use anyhow::{anyhow, bail};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use url::Url;

use super::{config, notes_pass, title_passes, CommonSettings, ReleasePage, RepoInfo, Source};
use crate::model::{AppNames, Asset, Release};
use crate::version::extract_version;

/// GitHub releases. Requests go through [`config::github_get`], which adds
/// the token from Settings › Source-specific (or the request proxy).
#[derive(Debug, Clone, Default)]
pub struct GitHub;

#[derive(Debug, Deserialize)]
pub(crate) struct GhAsset {
    pub(crate) name: String,
    pub(crate) browser_download_url: String,
    pub(crate) size: Option<u64>,
    /// "sha256:…", when GitHub has computed it.
    #[serde(default)]
    pub(crate) digest: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GhRelease {
    pub(crate) tag_name: String,
    pub(crate) name: Option<String>,
    pub(crate) body: Option<String>,
    pub(crate) html_url: Option<String>,
    #[serde(default)]
    pub(crate) prerelease: bool,
    #[serde(default)]
    pub(crate) draft: bool,
    pub(crate) published_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub(crate) assets: Vec<GhAsset>,
}

impl GitHub {
    fn owner_repo(url: &Url) -> anyhow::Result<(String, String)> {
        let mut seg = url.path_segments().ok_or_else(|| anyhow!("no path"))?;
        let owner = seg.next().filter(|s| !s.is_empty());
        let repo = seg.next().filter(|s| !s.is_empty());
        match (owner, repo) {
            (Some(o), Some(r)) => Ok((o.to_string(), r.trim_end_matches(".git").to_string())),
            _ => bail!("not a GitHub repository URL: {url}"),
        }
    }

    /// Sorts a release list as upstream's `sortMethodChoice` says.
    pub(crate) fn sort(releases: &mut [GhRelease], method: Option<&str>) {
        use std::cmp::Ordering;
        match method.unwrap_or("date") {
            "none" => {}
            "name" => releases.sort_by(|a, b| b.tag_name.cmp(&a.tag_name)),
            "smartname" => releases.sort_by(|a, b| {
                crate::version::compare_versions_numerically(&b.tag_name, &a.tag_name).unwrap_or_else(|| b.tag_name.cmp(&a.tag_name))
            }),
            // Newest first; releases without a date keep their place at the end.
            _ => releases.sort_by(|a, b| match (a.published_at, b.published_at) {
                (Some(x), Some(y)) => y.cmp(&x),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            }),
        }
    }

    /// Picks the release to use (port of upstream's release filter loop).
    /// Excluded releases (drafts, pre-releases, too young, the one skipped
    /// to stay a version behind) never stop the search; a release the user's
    /// filters reject stops it unless "fall back to older releases" is on.
    pub(crate) fn pick(mut releases: Vec<GhRelease>, settings: &CommonSettings) -> anyhow::Result<Release> {
        Self::sort(&mut releases, settings.sort_method.as_deref());
        let now = Utc::now();
        let mut skipped = 0usize;
        // Newer releases the title or notes filter rejected (Update health).
        let mut filtered_out = 0u32;
        let mut behind_skipped = false;
        for (i, r) in releases.into_iter().enumerate() {
            if !settings.fallback_to_older_releases && i > skipped {
                break;
            }
            if (r.draft && !settings.include_drafts) || (r.prerelease && !settings.include_prereleases) {
                skipped += 1;
                continue;
            }
            let title = r.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| r.tag_name.clone());
            if !title_passes(title.trim(), settings)? || !notes_pass(r.body.as_deref().unwrap_or(""), settings)? {
                filtered_out += 1;
                continue;
            }
            if let (Some(min), Some(d)) = (settings.min_age, r.published_at) {
                if now - d < min {
                    skipped += 1;
                    continue;
                }
            }
            let source = if settings.release_title_as_version { title.clone() } else { r.tag_name.clone() };
            let version = match extract_version(settings.version_extraction_regex.as_deref(), settings.match_group.as_deref(), &source) {
                Ok(Some(v)) => v,
                Ok(None) => source,
                Err(_) if settings.fallback_to_older_releases => continue,
                Err(e) => return Err(e.into()),
            };
            if settings.stay_one_version_behind && !behind_skipped {
                behind_skipped = true;
                skipped += 1;
                continue;
            }
            let mut release = Self::to_release(r, version, title);
            release.newer_filtered_out = filtered_out;
            return Ok(release);
        }
        bail!("no matching release found")
    }

    fn to_release(r: GhRelease, version: String, title: String) -> Release {
        Release {
            version,
            title: Some(title),
            assets: r
                .assets
                .into_iter()
                .map(|a| Asset {
                    name: a.name,
                    url: a.browser_download_url,
                    size: a.size,
                    digest: a.digest.filter(|d| !d.is_empty()),
                })
                .collect(),
            date: r.published_at,
            changelog: r.body,
            url: r.html_url,
            newer_filtered_out: 0,
            prerelease: r.prerelease,
        }
    }

    /// Every published release of a page, for choosing a version: drafts
    /// are left out; pre-releases stay (marked). A tag the version pattern
    /// doesn't match keeps the tag as its version.
    pub(crate) fn list(releases: Vec<GhRelease>, settings: &CommonSettings) -> Vec<Release> {
        releases
            .into_iter()
            .filter(|r| !r.draft)
            .map(|r| {
                let title = r.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| r.tag_name.clone());
                let version = extract_version(
                    settings.version_extraction_regex.as_deref(),
                    settings.match_group.as_deref(),
                    &r.tag_name,
                )
                .ok()
                .flatten()
                .unwrap_or_else(|| r.tag_name.clone());
                Self::to_release(r, version, title)
            })
            .collect()
    }

    async fn fetch(&self, client: &reqwest::Client, standard_url: &Url, per_page: u32, page: u32) -> anyhow::Result<Vec<GhRelease>> {
        let (o, r) = Self::owner_repo(standard_url)?;
        let url = format!("https://api.github.com/repos/{o}/{r}/releases?per_page={per_page}&page={page}");
        config::github_get(client, &url).await?.json("Releases")
    }
}

/// Releases per page when listing versions (one GitHub request each).
const VERSIONS_PER_PAGE: u32 = 30;

#[async_trait]
impl Source for GitHub {
    fn name(&self) -> &'static str {
        "GitHub"
    }

    fn hosts(&self) -> &'static [&'static str] {
        &["github.com"]
    }

    fn standardize_url(&self, url: &Url) -> anyhow::Result<Url> {
        let (o, r) = Self::owner_repo(url)?;
        Ok(Url::parse(&format!("https://github.com/{o}/{r}"))?)
    }

    fn names(&self, standard_url: &Url) -> AppNames {
        let (author, name) = Self::owner_repo(standard_url).unwrap_or_default();
        AppNames { author, name }
    }

    async fn latest_release(
        &self,
        client: &reqwest::Client,
        standard_url: &Url,
        settings: &CommonSettings,
    ) -> anyhow::Result<Release> {
        let releases = self.fetch(client, standard_url, 100, 1).await?;
        Self::pick(releases, settings)
    }

    async fn repo_info(&self, client: &reqwest::Client, standard_url: &Url) -> anyhow::Result<RepoInfo> {
        #[derive(Deserialize)]
        struct Repo {
            #[serde(default)]
            archived: bool,
            #[serde(default)]
            disabled: bool,
            html_url: Option<String>,
        }
        let (o, r) = Self::owner_repo(standard_url)?;
        let repo: Repo = config::github_get(client, &format!("https://api.github.com/repos/{o}/{r}")).await?.json("Repo")?;
        // A renamed repo redirects; the answer names the new one.
        Ok(RepoInfo { archived: Some(repo.archived || repo.disabled), web_url: repo.html_url })
    }

    async fn revision(&self, client: &reqwest::Client, standard_url: &Url, watch: &super::Watch) -> anyhow::Result<super::Revision> {
        use super::{path_segments, query_value, Revision, Watch};
        #[derive(Deserialize)]
        struct Tag {
            name: String,
        }
        #[derive(Deserialize)]
        struct CommitInner {
            message: String,
        }
        #[derive(Deserialize)]
        struct Commit {
            sha: String,
            commit: CommitInner,
        }
        #[derive(Deserialize)]
        struct Content {
            sha: String,
        }
        let (o, r) = Self::owner_repo(standard_url)?;
        let base = format!("https://api.github.com/repos/{o}/{r}");
        match watch {
            Watch::Tag => {
                let tags: Vec<Tag> = config::github_get(client, &format!("{base}/tags?per_page=1")).await?.json("Tags")?;
                tags.first().map(|t| Revision::tag(&t.name)).ok_or_else(|| anyhow::Error::new(super::NoTagsYet))
            }
            Watch::Commit { branch } => {
                let b = branch.as_deref().map(|b| format!("&sha={}", query_value(b))).unwrap_or_default();
                let c: Vec<Commit> = config::github_get(client, &format!("{base}/commits?per_page=1{b}")).await?.json("Commits")?;
                c.first().map(|c| Revision::sha(&c.sha, &c.commit.message)).ok_or_else(|| anyhow::anyhow!("no commits"))
            }
            Watch::File { branch, path } => {
                let b = branch.as_deref().map(|b| format!("?ref={}", query_value(b))).unwrap_or_default();
                let c: Content = config::github_get(client, &format!("{base}/contents/{}{b}", path_segments(path))).await?.json("File")?;
                Ok(Revision::sha(&c.sha, ""))
            }
        }
    }

    async fn releases(
        &self,
        client: &reqwest::Client,
        standard_url: &Url,
        settings: &CommonSettings,
        page: u32,
    ) -> anyhow::Result<ReleasePage> {
        let raw = self.fetch(client, standard_url, VERSIONS_PER_PAGE, page.max(1)).await?;
        let more = raw.len() as u32 == VERSIONS_PER_PAGE;
        Ok(ReleasePage { releases: Self::list(raw, settings), more })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(tag: &str, pre: bool) -> GhRelease {
        GhRelease {
            tag_name: tag.into(),
            name: None,
            body: None,
            html_url: None,
            prerelease: pre,
            draft: false,
            published_at: None,
            assets: vec![],
        }
    }

    fn dated(tag: &str, days_ago: i64) -> GhRelease {
        GhRelease { published_at: Some(Utc::now() - chrono::Duration::days(days_ago)), ..rel(tag, false) }
    }

    #[test]
    fn per_app_release_options() {
        let base = CommonSettings { fallback_to_older_releases: true, ..Default::default() };
        // Drafts only when asked.
        let draft = GhRelease { draft: true, ..rel("v3", false) };
        assert_eq!(GitHub::pick(vec![GhRelease { draft: true, ..rel("v3", false) }, rel("v2", false)], &base).unwrap().version, "v2");
        let s = CommonSettings { include_drafts: true, ..base.clone() };
        assert_eq!(GitHub::pick(vec![draft, rel("v2", false)], &s).unwrap().version, "v3");
        // Release notes filter, and inverted.
        let noted = |t: &str, b: &str| GhRelease { body: Some(b.into()), ..rel(t, false) };
        let s = CommonSettings { release_notes_filter: Some("stable".into()), ..base.clone() };
        assert_eq!(GitHub::pick(vec![noted("v2", "nightly build"), noted("v1", "stable release")], &s).unwrap().version, "v1");
        let s = CommonSettings { invert_release_notes_filter: true, ..s };
        let r = GitHub::pick(vec![noted("v2", "nightly build"), noted("v1", "stable release")], &s).unwrap();
        assert_eq!(r.version, "v2");
        // Sorting: by date (default) puts the newest first whatever the order.
        assert_eq!(GitHub::pick(vec![dated("v1", 10), dated("v2", 1)], &base).unwrap().version, "v2");
        let s = CommonSettings { sort_method: Some("none".into()), ..base.clone() };
        assert_eq!(GitHub::pick(vec![dated("v1", 10), dated("v2", 1)], &s).unwrap().version, "v1");
        let s = CommonSettings { sort_method: Some("smartname".into()), ..base.clone() };
        assert_eq!(GitHub::pick(vec![rel("v1.9", false), rel("v1.10", false)], &s).unwrap().version, "v1.10");
        // Minimum update age skips a release that's too new, even without fallback.
        let s = CommonSettings { min_age: Some(chrono::Duration::days(3)), ..Default::default() };
        assert_eq!(GitHub::pick(vec![dated("v2", 1), dated("v1", 10)], &s).unwrap().version, "v1");
        // Stay one version behind.
        let s = CommonSettings { stay_one_version_behind: true, ..Default::default() };
        assert_eq!(GitHub::pick(vec![dated("v3", 1), dated("v2", 5)], &s).unwrap().version, "v2");
        // Title as version.
        let s = CommonSettings { release_title_as_version: true, ..Default::default() };
        let titled = GhRelease { name: Some("2026.1 Winter".into()), ..rel("build-881", false) };
        assert_eq!(GitHub::pick(vec![titled], &s).unwrap().version, "2026.1 Winter");
    }

    #[test]
    fn lists_versions_without_drafts() {
        let mut beta = rel("v2.0.0-beta.1", true);
        beta.assets.push(GhAsset {
            name: "app-2.0.0-beta.1-x64.exe".into(),
            browser_download_url: "https://example.com/a.exe".into(),
            size: Some(5),
            digest: Some("sha256:abc".into()),
        });
        let mut draft = rel("v2.0.0", false);
        draft.draft = true;
        let list = GitHub::list(vec![draft, beta, rel("v1.9.0", false), rel("nightly", false)], &CommonSettings::default());
        let versions: Vec<&str> = list.iter().map(|r| r.version.as_str()).collect();
        assert_eq!(versions, ["v2.0.0-beta.1", "v1.9.0", "nightly"], "drafts dropped; the tag is the version, as in the update check");
        assert!(list[0].prerelease && !list[1].prerelease);
        assert_eq!(list[0].assets[0].digest.as_deref(), Some("sha256:abc"));
    }

    #[test]
    fn standardizes() {
        let g = GitHub::default();
        let u = Url::parse("https://www.github.com/foo/bar.git/releases/tag/v1").unwrap();
        assert_eq!(g.standardize_url(&u).unwrap().as_str(), "https://github.com/foo/bar");
        assert!(g.standardize_url(&Url::parse("https://github.com/foo").unwrap()).is_err());
    }

    #[test]
    fn picks_release() {
        let s = CommonSettings::default();
        let r = GitHub::pick(vec![rel("v2-beta", true), rel("v1.9", false)], &s).unwrap();
        assert_eq!(r.version, "v1.9");
        let s = CommonSettings {
            include_prereleases: true,
            ..Default::default()
        };
        assert_eq!(GitHub::pick(vec![rel("v2-beta", true)], &s).unwrap().version, "v2-beta");
        let s = CommonSettings {
            release_title_filter: Some("^v1".into()),
            ..Default::default()
        };
        // Without fallback only the newest eligible release is considered.
        assert!(GitHub::pick(vec![rel("v2", false), rel("v1.9", false)], &s).is_err());
        let s = CommonSettings {
            fallback_to_older_releases: true,
            ..s
        };
        assert_eq!(GitHub::pick(vec![rel("v2", false), rel("v1.9", false)], &s).unwrap().version, "v1.9");
    }
}
