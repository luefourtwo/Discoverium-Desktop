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
pub mod feeds;
pub mod forgejo;
pub mod github;
pub mod gitlab;
pub mod itchio;
pub mod jenkins;
pub mod web;

/// Per-app key naming the source to use instead of the one the URL picks
/// (upstream's `overrideSource`).
pub const OVERRIDE_KEY: &str = "overrideSource";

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
    /// All of the app's settings, for source-specific options (HTML's
    /// link steps, request headers, …).
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

#[async_trait]
pub trait Source: Send + Sync {
    /// Display name, e.g. "GitHub".
    fn name(&self) -> &'static str;

    /// The saved name for Override source (upstream's class name).
    fn id(&self) -> &'static str {
        self.name()
    }

    /// Only used when chosen under Override source (upstream `neverAutoSelect`).
    fn never_auto_select(&self) -> bool {
        false
    }

    /// For sources without hosts: whether this URL is theirs.
    fn accepts(&self, url: &Url) -> bool {
        self.standardize_url(url).is_ok()
    }

    /// The link to fetch a file from, made at download time when the
    /// source's links expire (itch.io).
    async fn download_url(&self, _client: &reqwest::Client, _standard_url: &Url, asset_url: &str) -> anyhow::Result<String> {
        Ok(asset_url.to_string())
    }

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

    /// The current tag, commit or file version (Misc items).
    async fn revision(&self, _client: &reqwest::Client, _standard_url: &Url, _watch: &Watch) -> anyhow::Result<Revision> {
        anyhow::bail!("{} can only watch releases", self.name())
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

/// What a Misc item watches besides releases.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Watch {
    /// The newest tag, in the host's order.
    Tag,
    /// The newest commit on a branch (`None`: the default branch).
    Commit { branch: Option<String> },
    /// One file in the repo, compared by its blob SHA.
    File { branch: Option<String>, path: String },
}

/// A tag, commit or file version.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Revision {
    /// What is compared: tag name, commit SHA or blob SHA.
    pub id: String,
    /// Short form to show (a tag, or 7 characters of a SHA).
    pub label: String,
    /// The commit message's first line, when known.
    #[serde(default)]
    pub note: String,
}

impl Revision {
    pub fn sha(id: &str, note: &str) -> Self {
        Revision { id: id.into(), label: id.chars().take(7).collect(), note: note.lines().next().unwrap_or("").into() }
    }
    pub fn tag(name: &str) -> Self {
        Revision { id: name.into(), label: name.into(), note: String::new() }
    }
}

/// A repo path made safe for a URL, each segment encoded.
/// A repo that has no tags yet: not a failed check, just nothing to watch so far.
#[derive(Debug)]
pub struct NoTagsYet;

impl std::fmt::Display for NoTagsYet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no tags yet")
    }
}

impl std::error::Error for NoTagsYet {}

pub(crate) fn path_segments(path: &str) -> String {
    path.trim_matches('/')
        .split('/')
        .map(|s| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>().replace('+', "%20"))
        .collect::<Vec<_>>()
        .join("/")
}

/// A branch for a query string ("" when none).
pub(crate) fn query_value(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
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
        Box::new(feeds::SourceHut),
        Box::new(itchio::ItchIo),
        Box::new(feeds::SourceForge),
        Box::new(jenkins::Jenkins),
        Box::new(web::DirectLink),
        // HTML stays last: sources without hosts are tried in order and HTML
        // takes any page.
        Box::new(web::Html),
    ]
}

/// The source for `url`: the overriding one when named, else the one for
/// its host, else the first host-less source that takes it (upstream
/// `getSource`).
pub fn select<'a>(sources: &'a [Box<dyn Source>], url: &Url, override_id: Option<&str>) -> Option<&'a dyn Source> {
    if let Some(id) = override_id.map(str::trim).filter(|s| !s.is_empty()) {
        return sources.iter().map(|s| s.as_ref()).find(|s| s.id() == id);
    }
    for_url(sources, url).or_else(|| {
        sources.iter().map(|s| s.as_ref()).filter(|s| s.hosts().is_empty() && !s.never_auto_select()).find(|s| s.accepts(url))
    })
}

/// Whether picking the source by hand can matter for `raw`: an http(s) URL
/// whose host no source claims (a web page, a file, a Jenkins job). The add
/// box shows its Source picker only then.
pub fn needs_choice(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw.trim()) else { return false };
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return false;
    }
    for_url(&all(), &url).is_none()
}

/// Every host a source claims, for front ends that decide on their own.
pub fn hosts() -> Vec<&'static str> {
    all().iter().flat_map(|s| s.hosts().iter().copied()).collect()
}

/// (id, name) of every source, for the Override source picker.
pub fn choices() -> Vec<(&'static str, &'static str)> {
    all().iter().map(|s| (s.id(), s.name())).collect()
}

/// The link to download `asset_url` from, for an app tracked at `page`.
pub async fn download_url(client: &reqwest::Client, page: &str, override_id: Option<&str>, asset_url: &str) -> anyhow::Result<String> {
    let Ok(url) = Url::parse(page) else { return Ok(asset_url.to_string()) };
    let all = all();
    match select(&all, &url, override_id) {
        Some(s) => s.download_url(client, &url, asset_url).await,
        None => Ok(asset_url.to_string()),
    }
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

#[cfg(test)]
mod choice_tests {
    #[test]
    fn source_choice_only_for_unclaimed_hosts() {
        assert!(!super::needs_choice("https://github.com/obsproject/obs-studio"));
        assert!(!super::needs_choice("https://www.gitlab.com/a/b"));
        assert!(!super::needs_choice("https://someone.itch.io/game"));
        assert!(!super::needs_choice("not a url"));
        assert!(!super::needs_choice("ftp://example.com/x"));
        assert!(super::needs_choice("https://example.com/download"));
        assert!(super::needs_choice("https://ci.example.org/job/tool"));
        assert!(super::hosts().contains(&"github.com"));
    }
}
