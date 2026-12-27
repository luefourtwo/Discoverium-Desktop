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

/// What a source says about a project itself (Update health, moved repos).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RepoInfo {
    /// Archived (read-only) or disabled; `None` when the source can't tell.
    pub archived: Option<bool>,
    /// The project's page as the source now names it. Differs from the
    /// tracked URL when the project was renamed or moved.
    pub web_url: Option<String>,
}

/// Per-app source settings that every source understands.
#[derive(Debug, Clone, Default)]
pub struct CommonSettings {
    pub include_prereleases: bool,
    pub fallback_to_older_releases: bool,
    pub release_title_filter: Option<String>,
    pub invert_release_title_filter: bool,
    pub version_extraction_regex: Option<String>,
    pub match_group: Option<String>,
    /// Upstream `includeDrafts`.
    pub include_drafts: bool,
    /// Upstream `filterReleaseNotesByRegEx` / `invertReleaseNotesFilter`.
    pub release_notes_filter: Option<String>,
    pub invert_release_notes_filter: bool,
    /// Upstream `sortMethodChoice`: "date" (default), "smartname", "name"
    /// or "none" (the source's own order).
    pub sort_method: Option<String>,
    /// Releases younger than this are skipped (upstream minimum update age).
    pub min_age: Option<chrono::Duration>,
    /// Use the release before the newest eligible one (`stayOneVersionBehind`).
    pub stay_one_version_behind: bool,
    /// The release title is the version (upstream `releaseTitleAsVersion`).
    pub release_title_as_version: bool,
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

    /// Whether the project is archived, and its current page URL;
    /// unknown parts stay `None`. Costs a request, so callers ask
    /// sparingly (Update health).
    async fn repo_info(&self, _client: &reqwest::Client, _standard_url: &Url) -> anyhow::Result<RepoInfo> {
        Ok(RepoInfo::default())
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

/// Release notes filter (upstream `filterReleaseNotesByRegEx`).
pub(crate) fn notes_pass(notes: &str, settings: &CommonSettings) -> anyhow::Result<bool> {
    let Some(p) = settings.release_notes_filter.as_deref().filter(|p| !p.is_empty()) else {
        return Ok(true);
    };
    let m = fancy_regex::Regex::new(p)?.is_match(notes.trim())?;
    Ok(m != settings.invert_release_notes_filter)
}
