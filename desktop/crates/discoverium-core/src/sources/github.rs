//! GitHub releases (port of upstream `app_sources/github.dart`, core path).

use anyhow::{anyhow, bail, Context};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use url::Url;

use super::{title_passes, CommonSettings, Source};
use crate::model::{AppNames, Asset, Release};
use crate::version::extract_version;

#[derive(Debug, Clone)]
pub struct GitHub {
    /// API base, overridable for GitHub Enterprise.
    pub api_base: String,
    /// Optional personal access token to raise the rate limit.
    pub token: Option<String>,
}

impl Default for GitHub {
    fn default() -> Self {
        GitHub {
            api_base: "https://api.github.com".into(),
            token: None,
        }
    }
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: Option<String>,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    published_at: Option<DateTime<Utc>>,
    #[serde(default)]
    assets: Vec<GhAsset>,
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

    /// Picks the release to use from a newest-first list.
    fn pick(releases: Vec<GhRelease>, settings: &CommonSettings) -> anyhow::Result<Release> {
        let mut first_considered = true;
        for r in releases {
            if r.draft || (r.prerelease && !settings.include_prereleases) {
                continue;
            }
            if !first_considered && !settings.fallback_to_older_releases {
                break;
            }
            first_considered = false;
            let title = r.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| r.tag_name.clone());
            if !title_passes(&title, settings)? {
                continue;
            }
            let version = match extract_version(
                settings.version_extraction_regex.as_deref(),
                settings.match_group.as_deref(),
                &r.tag_name,
            ) {
                Ok(Some(v)) => v,
                Ok(None) => r.tag_name.clone(),
                Err(_) if settings.fallback_to_older_releases => continue,
                Err(e) => return Err(e.into()),
            };
            return Ok(Release {
                version,
                title: Some(title),
                assets: r
                    .assets
                    .into_iter()
                    .map(|a| Asset {
                        name: a.name,
                        url: a.browser_download_url,
                        size: a.size,
                    })
                    .collect(),
                date: r.published_at,
                changelog: r.body,
                url: r.html_url,
                prerelease: r.prerelease,
            });
        }
        bail!("no matching release found")
    }
}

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
        let (o, r) = Self::owner_repo(standard_url)?;
        let mut req = client
            .get(format!("{}/repos/{o}/{r}/releases?per_page=100", self.api_base))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "discoverium-desktop");
        if let Some(t) = &self.token {
            req = req.bearer_auth(t);
        }
        let res = req.send().await.context("GitHub request failed")?;
        if !res.status().is_success() {
            bail!("GitHub returned HTTP {}", res.status());
        }
        let releases: Vec<GhRelease> = res.json().await?;
        Self::pick(releases, settings)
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
