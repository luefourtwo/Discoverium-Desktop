//! App sources (port of upstream `lib/app_sources/`).
//!
//! Each source knows which hosts it handles, how to standardize a URL, and
//! how to fetch the latest release. Desktop-relevant sources are ported first;
//! Android-only stores are only offered when the platform selector is Android.

use async_trait::async_trait;
use url::Url;

use crate::model::{AppNames, Release};
use crate::target::Os;

pub mod config;
pub mod forgejo;
pub mod github;
pub mod gitlab;

/// Per-app source settings that every source understands.
#[derive(Debug, Clone, Default)]
pub struct CommonSettings {
    pub include_prereleases: bool,
    pub fallback_to_older_releases: bool,
    pub release_title_filter: Option<String>,
    pub invert_release_title_filter: bool,
    pub version_extraction_regex: Option<String>,
    pub match_group: Option<String>,
}

#[async_trait]
pub trait Source: Send + Sync {
    /// Display name, e.g. "GitHub".
    fn name(&self) -> &'static str;

    /// Hosts this source handles.
    fn hosts(&self) -> &'static [&'static str];

    /// Platforms this source is useful for. Android-only stores return
    /// `[Os::Android]` so desktop mode can hide them.
    fn platforms(&self) -> &'static [Os] {
        &[Os::Windows, Os::Macos, Os::Linux, Os::Android]
    }

    fn matches_host(&self, host: &str) -> bool {
        let host = host.strip_prefix("www.").unwrap_or(host);
        self.hosts().iter().any(|h| *h == host)
    }

    /// Canonical app URL, or an error if `url` isn't an app page.
    fn standardize_url(&self, url: &Url) -> anyhow::Result<Url>;

    /// Name and author inferred from the standardized URL.
    fn names(&self, standard_url: &Url) -> AppNames;

    /// Newest release that passes `settings`.
    async fn latest_release(
        &self,
        client: &reqwest::Client,
        standard_url: &Url,
        settings: &CommonSettings,
    ) -> anyhow::Result<Release>;

    /// Whether the source says the project is archived (read-only) or
    /// disabled; `None` when it can't tell. Costs a request, so callers ask
    /// sparingly (Update health).
    async fn archived(&self, _client: &reqwest::Client, _standard_url: &Url) -> anyhow::Result<Option<bool>> {
        Ok(None)
    }

    /// One page (from 1) of releases, newest first, pre-releases included
    /// and marked, for picking a version. Sources that can't list releases
    /// return just the latest one.
    async fn releases(
        &self,
        client: &reqwest::Client,
        standard_url: &Url,
        settings: &CommonSettings,
        page: u32,
    ) -> anyhow::Result<ReleasePage> {
        if page > 1 {
            return Ok(ReleasePage::default());
        }
        let latest = self.latest_release(client, standard_url, settings).await?;
        Ok(ReleasePage { releases: vec![latest], more: false })
    }
}

/// A page of [`Source::releases`].
#[derive(Debug, Clone, Default)]
pub struct ReleasePage {
    pub releases: Vec<Release>,
    /// Whether another page may follow.
    pub more: bool,
}

/// All built-in sources, in matching order.
pub fn all() -> Vec<Box<dyn Source>> {
    vec![
        Box::new(github::GitHub),
        Box::new(gitlab::GitLab),
        Box::new(forgejo::Codeberg),
    ]
}

/// The source that handles `url`, if any.
pub fn for_url<'a>(sources: &'a [Box<dyn Source>], url: &Url) -> Option<&'a dyn Source> {
    let host = url.host_str()?;
    sources.iter().map(|s| s.as_ref()).find(|s| s.matches_host(host))
}

/// Whether a release title passes the configured filter.
pub(crate) fn title_passes(title: &str, settings: &CommonSettings) -> anyhow::Result<bool> {
    let Some(p) = settings.release_title_filter.as_deref().filter(|p| !p.is_empty()) else {
        return Ok(true);
    };
    let m = fancy_regex::Regex::new(p)?.is_match(title)?;
    Ok(m != settings.invert_release_title_filter)
}
