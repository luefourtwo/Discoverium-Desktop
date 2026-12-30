//! The app layer shared by every front end: tracked apps, the Search
//! catalog, update checks and downloads.
//!
//! Front ends call the async functions directly (Tauri) or through the
//! thread-backed [`Backend`] (Slint), which keeps a snapshot that the UI
//! polls each frame.

use std::path::{Path, PathBuf};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::catalog::{self, CatalogEntry};
use crate::icons::{self, Icon, IconCache};
use crate::installed::{self as inst, InstalledProgram, RepoSuggestion};
use crate::model::{App, Asset};
use crate::tags::{Group, TagSet};
use crate::sources::{self, CommonSettings};
use crate::target::{best_asset, default_preference, AssetInfo, Os, Target};

/// Desktop entries shipped with the app (`desktop/catalog/apps.yml`).
pub const DESKTOP_CATALOG: &str = include_str!("../../../catalog/apps.yml");
/// Upstream's curated Android list (`repo/apps.yml`), for Android mode.
pub const ANDROID_CATALOG: &str = include_str!("../../../../repo/apps.yml");
/// WinUtil's app list (MIT), a reviewed copy in the repo; never fetched at run
/// time. See `data/THIRD_PARTY.md`.
pub const WINUTIL_CATALOG: &str = include_str!("../data/winutil-applications.json");

/// The built-in catalog: desktop entries first, then upstream's Android list.
pub fn builtin_catalog() -> Vec<CatalogEntry> {
    catalog::merge(vec![
        catalog::parse_curated(DESKTOP_CATALOG).unwrap_or_default(),
        catalog::parse_curated(ANDROID_CATALOG).unwrap_or_default(),
        catalog::parse_winutil(WINUTIL_CATALOG).unwrap_or_default(),
    ])
}

mod library;
mod source_settings;
mod versions;
mod app_options;
pub mod misc;
pub mod alerts;
pub mod records;
pub mod order;
pub use app_options::AppAction;
/// A saved UI value, for front ends that do not depend on serde_json.
pub use serde_json::Value as UiValue;
pub use library::{entry_tags, tag_key_app, tag_key_program, ManualProgram, TagTarget};
use crate::sources::config::{self, Secrets, SourceConfigView};
use source_settings::proxy_config;
pub use versions::{app_key, choices, kind_of_name, save_verified, verify_digest, DownloadedFile, LaunchKind, Launcher, VersionChoice, VersionList};

pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent("discoverium-desktop")
        .build()
        .expect("http client")
}

/// Current [`Store::schema`].
pub const STORE_SCHEMA: u32 = 3;

/// Tracked apps, persisted as JSON.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Store {
    pub apps: Vec<App>,
    /// Tags of apps and installed programs, by [`tag_key_app`] / [`tag_key_program`].
    #[serde(default)]
    pub tags: BTreeMap<String, TagSet>,
    /// Saved tag filters ("groups").
    #[serde(default)]
    pub groups: Vec<Group>,
    /// Programs the user added because the scan missed them.
    #[serde(default)]
    pub manual: Vec<ManualProgram>,
    /// Front-end preferences (theme, accent, layout), as the front end saves them.
    #[serde(default)]
    pub ui: BTreeMap<String, serde_json::Value>,
    /// What "Find repo" found, by program key (kept so closing the app
    /// doesn't lose a long run).
    #[serde(default)]
    pub found: BTreeMap<String, Vec<RepoSuggestion>>,
    /// Programs whose lookup completed (by key). A failed or stopped one
    /// isn't here, so "Find repos for all" tries it again.
    #[serde(default)]
    pub searched: BTreeSet<String>,
    /// Source-specific settings that aren't secret, by upstream key (e.g.
    /// `GHReqPrefix`). Tokens are never stored here.
    #[serde(default)]
    pub source_settings: BTreeMap<String, serde_json::Value>,
    /// Misc items (scripts, mods, files).
    #[serde(default)]
    pub misc: Vec<misc::MiscItem>,
    /// File format version (see [`STORE_SCHEMA`]); 0 for files from before it.
    #[serde(default)]
    pub schema: u32,
}

impl Store {
    /// `%APPDATA%\Discoverium\apps.json` (or the platform's data folder);
    /// `DISCOVERIUM_DATA` overrides it, e.g. to try a build on a copy.
    pub fn default_path() -> PathBuf {
        if let Some(p) = std::env::var_os("DISCOVERIUM_DATA").filter(|p| !p.is_empty()) {
            return PathBuf::from(p);
        }
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Discoverium")
            .join("apps.json")
    }

    /// Loads the store, upgrading older files. The first time a newer build
    /// reads an older file it copies it to `apps.json.bak-v{old}` first.
    pub fn load(path: &Path) -> Store {
        let Ok(text) = std::fs::read_to_string(path) else { return Store::default() };
        let Ok(mut store) = serde_json::from_str::<Store>(&text) else { return Store::default() };
        if store.schema < STORE_SCHEMA {
            let backup = path.with_extension(format!("json.bak-v{}", store.schema));
            if !backup.exists() {
                let _ = std::fs::write(&backup, &text);
            }
            store.migrate();
        }
        // Style keys renamed in place (no schema change): "macos" is now "liquid".
        crate::view::migrate_style(&mut store.ui);
        // The first builds' "colour" keys are now the "color" keys.
        crate::view::migrate_color(&mut store.ui);
        store
    }

    /// v0/v1 → v2: "Stay on this version" was stored in `pinned`, which
    /// upstream uses for pin-to-top; it moves to `held`.
    fn migrate(&mut self) {
        if self.schema < 2 {
            for app in &mut self.apps {
                if app.pinned {
                    app.held = true;
                    app.pinned = false;
                }
            }
        }
        if self.schema < 3 {
            // v2 (build 1013fd6f) saved a failed search as an empty result,
            // which can't be told from a real miss: search those once more.
            // A non-empty result came from a lookup that worked.
            self.found.retain(|_, f| !f.is_empty());
            self.searched = self.found.keys().cloned().collect();
        }
        self.schema = STORE_SCHEMA;
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    pub fn contains_url(&self, url: &str) -> bool {
        self.apps.iter().any(|a| a.url == url)
    }
}

fn settings_for(app: &App) -> CommonSettings {
    CommonSettings {
        include_prereleases: app.setting_bool("includePrereleases"),
        // Upstream's form defaults this to on.
        fallback_to_older_releases: app.setting_bool_or("fallbackToOlderReleases", true),
        release_title_filter: app.setting_str("filterReleaseTitlesByRegEx").map(String::from),
        invert_release_title_filter: app.setting_bool("invertReleaseTitlesFilter"),
        version_extraction_regex: app.setting_str("versionExtractionRegEx").map(String::from),
        match_group: app.setting_str("matchGroupToUse").map(String::from),
        include_drafts: app.setting_bool("includeDrafts"),
        release_notes_filter: app.setting_str("filterReleaseNotesByRegEx").map(String::from),
        invert_release_notes_filter: app.setting_bool("invertReleaseNotesFilter"),
        sort_method: app.setting_str("sortMethodChoice").map(String::from),
        min_age: min_update_age(app),
        stay_one_version_behind: app.setting_bool("stayOneVersionBehind"),
        release_title_as_version: app.setting_bool("releaseTitleAsVersion"),
        extra: app.settings.clone(),
    }
}

/// The source that checks `app`: its Override source, if set, else the one
/// its URL picks.
pub fn source_of<'a>(all: &'a [Box<dyn sources::Source>], app: &App, url: &Url) -> anyhow::Result<&'a dyn sources::Source> {
    let over = app.setting_str(sources::OVERRIDE_KEY);
    sources::select(all, url, over).ok_or_else(|| match over {
        Some(o) => anyhow!("there is no source called {o}"),
        None => anyhow!("no source handles {url}"),
    })
}

/// The id of the source that checks `app` ("" when none does).
pub fn source_id(app: &App) -> &'static str {
    let all = sources::all();
    Url::parse(&app.url).ok().and_then(|u| source_of(&all, app, &u).ok().map(|s| s.id())).unwrap_or("")
}

/// Global minimum update age in hours (Settings › Updates,
/// `minimumUpdateAgeHours`), kept here so checks can read it.
static GLOBAL_MIN_AGE_HOURS: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Hours offered for the global minimum update age (upstream).
pub const MIN_AGE_HOUR_OPTIONS: [i64; 7] = [0, 4, 8, 12, 24, 48, 96];

/// The value saved when a Settings drop-down (or a switch shown as one)
/// picks choice `index`. Defaults are saved as no value (`null`), so every
/// front end stores the same thing.
pub fn pref_value(key: &str, index: usize) -> UiValue {
    match key {
        records::CHECK_INTERVAL => records::INTERVALS.get(index).filter(|(m, _)| *m != 0).map_or(UiValue::Null, |(m, _)| (*m).into()),
        crate::view::MIN_AGE_HOURS_KEY => MIN_AGE_HOUR_OPTIONS.get(index).filter(|h| **h != 0).map_or(UiValue::Null, |h| (*h).into()),
        order::SORT_KEY => order::SORTS.get(index).filter(|(k, _)| *k != "nameAuthor").map_or(UiValue::Null, |(k, _)| (*k).into()),
        order::ORDER_KEY => if index == 1 { "descending".into() } else { UiValue::Null },
        _ => if index != 0 { true.into() } else { UiValue::Null },
    }
}

fn apply_globals(ui: &BTreeMap<String, serde_json::Value>) {
    let h = ui.get("minimumUpdateAgeHours").and_then(serde_json::Value::as_i64).unwrap_or(0).max(0);
    GLOBAL_MIN_AGE_HOURS.store(h, std::sync::atomic::Ordering::Relaxed);
}

/// The app's own `minimumUpdateAgeDays` ("" or missing: the global hours;
/// "0": none), as upstream.
fn min_update_age(app: &App) -> Option<chrono::Duration> {
    let own = app.settings.get("minimumUpdateAgeDays").and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok()));
    let d = match own {
        Some(days) => chrono::Duration::days(days.max(0)),
        None => chrono::Duration::hours(GLOBAL_MIN_AGE_HOURS.load(std::sync::atomic::Ordering::Relaxed)),
    };
    (d > chrono::Duration::zero()).then_some(d)
}

/// Builds a tracked app from a catalog entry (does not fetch).
pub fn app_from_entry(entry: &CatalogEntry, os: Os) -> anyhow::Result<App> {
    let raw = entry
        .releases_url
        .as_deref()
        .ok_or_else(|| anyhow!("{} has no releases URL", entry.name))?;
    let mut app = app_from_url(raw, os)?;
    app.name = entry.name.clone();
    if let Some(a) = &entry.author {
        app.author = a.clone();
    }
    app.categories = entry.categories.clone();
    if let Some(f) = &entry.release_title_filter {
        app.settings
            .insert("filterReleaseTitlesByRegEx".into(), f.clone().into());
    }
    Ok(app)
}

/// Builds a tracked app from any supported URL (does not fetch).
pub fn app_from_url(raw: &str, os: Os) -> anyhow::Result<App> {
    app_from_url_as(raw, os, None)
}

/// As [`app_from_url`], checked by the named source (Override source).
pub fn app_from_url_as(raw: &str, os: Os, override_id: Option<&str>) -> anyhow::Result<App> {
    let url = Url::parse(raw.trim())?;
    let all = sources::all();
    let override_id = override_id.map(str::trim).filter(|s| !s.is_empty());
    let source = sources::select(&all, &url, override_id).ok_or_else(|| anyhow!("no source handles {url}"))?;
    let std_url = source.standardize_url(&url)?;
    let mut settings = BTreeMap::new();
    if let Some(o) = override_id {
        settings.insert(sources::OVERRIDE_KEY.to_string(), serde_json::Value::String(o.to_string()));
    }
    let names = source.names(&std_url);
    Ok(App {
        id: std_url.to_string(),
        url: std_url.to_string(),
        author: names.author,
        name: names.name,
        platform: os,
        installed_version: None,
        latest_version: String::new(),
        latest_asset: None,
        latest_asset_info: None,
        release_assets: vec![],
        skipped_version: None,
        release_date: None,
        changelog: None,
        release_url: None,
        last_update_check: None,
        pinned: false,
        held: false,
        consecutive_failed_checks: 0,
        last_check_error: None,
        health: Default::default(),
        pending_repo_rename_url: None,
        disabled: false,
        categories: vec![],
        settings,
    })
}

/// Fetches the latest release of `app` and picks the asset for `target`.
pub async fn check_app(client: &reqwest::Client, app: &mut App, target: Target) -> anyhow::Result<()> {
    let url = Url::parse(&app.url)?;
    let all = sources::all();
    let source = source_of(&all, app, &url)?;
    let release = source.latest_release(client, &url, &settings_for(app)).await?;
    let pairs = file_candidates(app, &release.assets)?;
    let target = Target { os: app.platform, ..target };
    let pref = default_preference(target.os);
    let pick = remembered_file(app, &pairs).or_else(|| best_asset(&pairs, target, &pref));
    app.release_assets = release.assets.clone();
    app.health.latest_candidates = crate::target::top_candidates(&pairs, target, &pref) as u32;
    app.health.newer_releases_filtered_out = Some(release.newer_filtered_out);
    let previous = std::mem::take(&mut app.latest_version);
    app.latest_asset = pick.as_ref().and_then(|(p, _)| release.assets.iter().find(|a| a.url == p.1).cloned());
    app.latest_asset_info = pick.map(|(_, i)| i);
    app.latest_version = release.version;
    crate::health::record_version_change(app, &previous, Utc::now());
    // A new version ends "skip this version" (upstream).
    if app.latest_version != previous && app.skipped_version.as_deref() != Some(app.latest_version.as_str()) {
        app.skipped_version = None;
    }
    app.release_date = release.date;
    app.changelog = release.changelog;
    app.release_url = release.url;
    app.last_update_check = Some(Utc::now());
    Ok(())
}

/// The release's files that pass the app's file filter (upstream
/// `apkFilterRegEx` / `invertAPKFilter`), as (name, url) pairs.
fn file_candidates(app: &App, assets: &[Asset]) -> anyhow::Result<Vec<(String, String)>> {
    let re = match app.setting_str("apkFilterRegEx").filter(|p| !p.trim().is_empty()) {
        Some(p) => Some(fancy_regex::Regex::new(p).map_err(|e| anyhow!("file filter: {e}"))?),
        None => None,
    };
    let invert = app.setting_bool("invertAPKFilter");
    let mut out = Vec::new();
    for a in assets {
        let keep = match &re {
            Some(re) => re.is_match(&a.name).unwrap_or(false) != invert,
            None => true,
        };
        if keep {
            out.push((a.name.clone(), a.url.clone()));
        }
    }
    Ok(out)
}

/// A file name with its version numbers blanked, so a file picked once is
/// found again in later releases ("App-1.2-x64.exe" ~ "App-1.3-x64.exe").
pub fn file_name_shape(name: &str) -> String {
    let mut out = String::new();
    let mut in_digits = false;
    for c in name.chars() {
        if c.is_ascii_digit() {
            if !in_digits {
                out.push('#');
            }
            in_digits = true;
        } else {
            in_digits = false;
            out.push(c.to_ascii_lowercase());
        }
    }
    out
}

/// The file the user chose before, if "Remember the chosen file" is on
/// (upstream `rememberChosenApk`, default on) and it is still there.
fn remembered_file<'a>(app: &App, pairs: &'a [(String, String)]) -> Option<(&'a (String, String), AssetInfo)> {
    if !app.setting_bool_or("rememberChosenApk", true) {
        return None;
    }
    let shape = app.setting_str("chosenFileShape")?;
    let p = pairs.iter().find(|(n, _)| file_name_shape(n) == shape)?;
    Some((p, crate::target::classify_asset(&p.0)?))
}

/// Asks the source about the project itself, at most once a day (it costs a
/// request), and only when something needs it: Update health's archived
/// check, or "Check for moved repositories" (upstream `checkRepoRename`,
/// off by default) in Settings › Source-specific.
pub async fn refresh_repo_info(client: &reqwest::Client, app: &mut App, globals: &BTreeMap<String, serde_json::Value>) {
    let want_archived = crate::health::config_for(app, globals).archived;
    let want_rename = globals.get("checkRepoRename").and_then(serde_json::Value::as_bool).unwrap_or(false);
    if !want_archived && !want_rename {
        return;
    }
    let now = Utc::now();
    if app.health.archived_checked_at.is_some_and(|t| now - t < chrono::Duration::hours(20)) {
        return;
    }
    let Ok(url) = Url::parse(&app.url) else { return };
    let all = sources::all();
    let Ok(source) = source_of(&all, app, &url) else { return };
    // A failed lookup leaves the last answer alone.
    let Ok(info) = source.repo_info(client, &url).await else { return };
    if info.archived.is_some() {
        app.health.is_archived = info.archived;
    }
    app.health.archived_checked_at = Some(now);
    if want_rename {
        app.pending_repo_rename_url = moved_to(source, &url, info.web_url.as_deref());
    }
}

/// The project's new standard URL when the source names a different one
/// (case alone doesn't count: GitHub ignores it).
fn moved_to(source: &dyn sources::Source, tracked: &Url, web_url: Option<&str>) -> Option<String> {
    let new = source.standardize_url(&Url::parse(web_url?).ok()?).ok()?;
    (!new.as_str().eq_ignore_ascii_case(tracked.as_str())).then(|| new.to_string())
}


/// Downloads the chosen asset of `app` into `dir`; returns the file path.
pub async fn download(client: &reqwest::Client, app: &App, dir: &Path) -> anyhow::Result<PathBuf> {
    let asset = app
        .latest_asset
        .as_ref()
        .ok_or_else(|| anyhow!("no download for this platform"))?;
    let link = sources::download_url(client, &app.url, app.setting_str(sources::OVERRIDE_KEY), &asset.url).await?;
    let bytes = client.get(&link).send().await?.error_for_status()?.bytes().await.context("download failed")?;
    Ok(save_verified(&bytes, asset, dir)?.0)
}

pub fn downloads_dir() -> PathBuf {
    dirs::download_dir().unwrap_or_else(std::env::temp_dir)
}

/// How [`Backend::set_health_ignore`] treats an app's warnings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HealthIgnore {
    Version,
    Always,
    Watch,
}

/// What the UI shows. Cloned out of [`Backend`] each frame.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub apps: Vec<App>,
    /// Number of background jobs running.
    pub busy: usize,
    /// Last status line (errors included).
    pub status: String,
    /// Programs installed on this machine (last scan).
    pub installed: Vec<InstalledProgram>,
    /// Repo candidates found online ("Find repo"), by program key.
    pub found: BTreeMap<String, Vec<RepoSuggestion>>,
    /// See [`Store::searched`].
    pub searched: BTreeSet<String>,
    /// Progress of "Find repos for all": (done, total).
    pub finding: Option<(usize, usize)>,
    /// Bumped on every change, so UIs can cache what they derive from it.
    pub generation: u64,
    /// Tags by [`tag_key_app`] / [`tag_key_program`].
    pub tags: BTreeMap<String, TagSet>,
    pub groups: Vec<Group>,
    pub manual: Vec<ManualProgram>,
    /// Front-end preferences (see [`Store::ui`]).
    pub ui: BTreeMap<String, serde_json::Value>,
    /// Version lists by [`app_key`] ("Versions").
    pub versions: BTreeMap<String, VersionList>,
    /// The last file downloaded per app, by [`app_key`].
    pub downloads: BTreeMap<String, DownloadedFile>,
    /// Source-specific settings that aren't secret (see [`Store::source_settings`]).
    pub source_settings: BTreeMap<String, serde_json::Value>,
    pub misc: Vec<misc::MiscItem>,
    /// Activity log, oldest first (see [`records::LOG_KEEP`]).
    pub log: Vec<records::LogEntry>,
    /// Which tokens are set (never the tokens).
    pub sources: SourceConfigView,
}

/// A tracked app linked to an installed program.
#[derive(Debug, Clone, Serialize)]
pub struct TrackedLink {
    pub url: String,
    pub name: String,
    /// Picked by the user (saved), as opposed to matched by name.
    pub picked: bool,
}

/// An installed program with its repo suggestions and tracked apps.
#[derive(Debug, Clone, Serialize)]
pub struct InstalledRow {
    #[serde(flatten)]
    pub program: InstalledProgram,
    /// Best suggestion (same as `suggestions[0]`).
    pub suggestion: Option<RepoSuggestion>,
    /// Every candidate, best first: installer links and catalog, plus what
    /// "Find repo" found.
    pub suggestions: Vec<RepoSuggestion>,
    /// Whether "Find repo" has run for this program.
    pub searched: bool,
    /// Tracked apps for this program: picked links and the automatic match.
    pub tracked: Vec<TrackedLink>,
    /// URL of the first tracked app, if any.
    pub tracked_url: Option<String>,
    /// Added by the user ("Add program"), not found by the scan.
    pub manual: bool,
    pub tags: TagSet,
}

/// How a "Find repo" lookup went.
#[derive(Debug, Default)]
struct FindOutcome {
    /// Candidates saved for the program now.
    found: usize,
    errors: Vec<String>,
    /// The lookup finished (it counts as searched).
    complete: bool,
    rate_limited: bool,
    stopped: bool,
}

#[derive(Debug, Default, Clone, Copy)]
struct FindTally {
    done: usize,
    found: usize,
    with: usize,
    failed: usize,
}

/// Searches tried per program when GitHub rate-limits them.
const SEARCH_TRIES: usize = 3;

/// Homepages "Find repo" reads at once.
pub const FIND_PARALLEL: usize = 6;

type Provider = Arc<dyn Fn() -> Vec<InstalledProgram> + Send + Sync>;
type FileVersion = Arc<dyn Fn(&Path) -> Option<String> + Send + Sync>;

/// Thread-backed wrapper for immediate-mode and callback UIs.
#[derive(Clone)]
pub struct Backend {
    rt: Arc<tokio::runtime::Runtime>,
    client: reqwest::Client,
    state: Arc<Mutex<Snapshot>>,
    path: PathBuf,
    target: Target,
    catalog: Arc<Vec<CatalogEntry>>,
    on_change: Arc<Mutex<Option<Box<dyn Fn() + Send>>>>,
    provider: Arc<Mutex<Option<Provider>>>,
    /// When the next GitHub search may start.
    next_search: Arc<Mutex<Instant>>,
    /// No GitHub search starts before this (set after a rate limit).
    search_pause: Arc<Mutex<Instant>>,
    stop_finding: Arc<AtomicBool>,
    icons: IconCache,
    /// Catalog `icon:` URLs by standardized repo URL.
    catalog_icons: Arc<BTreeMap<String, String>>,
    /// Whether adding an app checks it right away (off in tests).
    auto_check: Arc<AtomicBool>,
    /// Reads an exe's version (from `discoverium-platform`).
    file_version: Arc<Mutex<Option<FileVersion>>>,
    /// Opens downloaded files (from `discoverium-platform`).
    launcher: Arc<Mutex<Option<Launcher>>>,
    /// Where tokens are kept (from `discoverium-platform`).
    secrets: Arc<Mutex<Option<Secrets>>>,
    /// Shows notifications (from `discoverium-platform`).
    alerter: Arc<Mutex<Option<alerts::Alerter>>>,
    /// Undoes what showing notifications set up, once all are off.
    alert_forget: Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>,
}

impl Backend {
    pub fn new(path: PathBuf) -> Backend {
        let store = Store::load(&path);
        // Tokens come later, from the credential store (`set_secret_store`).
        let mut cfg = config::current();
        cfg.gh_req_prefix = proxy_config(&store.source_settings).gh_req_prefix;
        config::set(cfg);
        let catalog = builtin_catalog();
        let catalog_icons = catalog
            .iter()
            .filter_map(|e| {
                let icon = e.icon.clone()?;
                let url = e.releases_url.as_deref().and_then(inst::repo_root)?;
                Some((url.to_lowercase(), icon))
            })
            .collect();
        apply_globals(&store.ui);
        Backend {
            icons: IconCache::default(),
            catalog_icons: Arc::new(catalog_icons),
            auto_check: Arc::new(AtomicBool::new(true)),
            rt: Arc::new(tokio::runtime::Runtime::new().expect("tokio runtime")),
            client: http_client(),
            state: Arc::new(Mutex::new(Snapshot {
                apps: store.apps,
                tags: store.tags,
                groups: store.groups,
                manual: store.manual,
                ui: store.ui,
                sources: proxy_config(&store.source_settings).view(),
                source_settings: store.source_settings,
                misc: store.misc,
                log: Vec::new(),
                found: store.found,
                searched: store.searched,
                ..Default::default()
            })),
            path,
            target: Target::current(),
            catalog: Arc::new(catalog),
            on_change: Arc::new(Mutex::new(None)),
            provider: Arc::new(Mutex::new(None)),
            next_search: Arc::new(Mutex::new(Instant::now())),
            search_pause: Arc::new(Mutex::new(Instant::now())),
            stop_finding: Arc::new(AtomicBool::new(false)),
            file_version: Arc::new(Mutex::new(None)),
            launcher: Arc::new(Mutex::new(None)),
            alerter: Arc::new(Mutex::new(None)),
            alert_forget: Arc::new(Mutex::new(None)),
            secrets: Arc::new(Mutex::new(None)),
        }
    }

    /// Sets how installed programs are listed (from `discoverium-platform`)
    /// and runs a first scan.
    pub fn set_installed_provider(&self, p: Provider) {
        *self.provider.lock().unwrap() = Some(p);
        self.refresh_installed();
    }

    /// Re-lists installed programs and refreshes installed versions (picked
    /// links first, else by name). Runs at startup, when an app is added,
    /// after every update check and on "Rescan".
    pub fn refresh_installed(&self) {
        let provider = self.provider.lock().unwrap().clone();
        let mut list = provider.map(|p| p()).unwrap_or_default();
        list.extend(self.manual_programs());
        let os = self.target.os;
        let changed = {
            let mut s = self.state.lock().unwrap();
            let n = inst::reconcile(&mut s.apps, &list, os);
            let tagged = library::guess_new_programs(&mut s.tags, &list);
            s.installed = list;
            n + tagged
        };
        if changed > 0 {
            self.persist();
        }
        self.notify();
    }

    /// Installed programs with repo suggestions, optionally filtered.
    pub fn installed_rows(&self, query: &str) -> Vec<InstalledRow> {
        let s = self.snapshot();
        let os = self.target.os;
        let q = query.to_lowercase();
        let mut tracked: BTreeMap<&str, Vec<TrackedLink>> = BTreeMap::new();
        for a in s.apps.iter().filter(|a| a.platform == os) {
            if let Some(p) = inst::program_for(a, &s.installed) {
                tracked.entry(p.key.as_str()).or_default().push(TrackedLink {
                    url: a.url.clone(),
                    name: a.name.clone(),
                    picked: inst::picked_link(a).is_some(),
                });
            }
        }
        s.installed
            .iter()
            .filter(|p| {
                q.is_empty()
                    || p.name.to_lowercase().contains(&q)
                    || p.publisher.as_deref().is_some_and(|x| x.to_lowercase().contains(&q))
            })
            .map(|p| {
                let mut suggestions = inst::local_suggestions(p, &self.catalog, os);
                let found = s.found.get(&p.key);
                if let Some(f) = found {
                    inst::merge(&mut suggestions, f.clone());
                }
                let tracked = tracked.get(p.key.as_str()).cloned().unwrap_or_default();
                InstalledRow {
                    suggestion: suggestions.first().cloned(),
                    suggestions,
                    searched: s.searched.contains(&p.key),
                    tracked_url: tracked.first().map(|t| t.url.clone()),
                    tracked,
                    manual: library::is_manual(&p.key),
                    tags: s.tags.get(&tag_key_program(&p.key)).cloned().unwrap_or_default(),
                    program: p.clone(),
                }
            })
            .collect()
    }

    /// Tracks `repo_url` (a suggestion or one the user typed) as a source of
    /// an installed program and saves the link. Other repos already linked
    /// to the program stay; an already tracked repo is just linked.
    pub fn link_installed(&self, key: &str, repo_url: &str) {
        let os = self.target.os;
        let Some(program) = self.snapshot().installed.into_iter().find(|p| p.key == key) else {
            return self.set_status("That program is no longer installed".into());
        };
        let mut app = match app_from_url(repo_url, os) {
            Ok(a) => a,
            Err(e) => return self.set_status(format!("Can't use {repo_url}: {e}")),
        };
        let mut done = false;
        {
            let mut s = self.state.lock().unwrap();
            if let Some(a) = s.apps.iter_mut().find(|a| a.url == app.url && a.platform == os) {
                inst::pick_link(a, &program);
                s.status = format!("Linked {} to {}", program.name, app.url);
                done = true;
            }
        }
        if done {
            self.persist();
            return self.notify();
        }
        let catalog_entry = self
            .catalog
            .iter()
            .filter(|e| e.supports(os))
            .find(|e| app_from_entry(e, os).is_ok_and(|c| c.url == app.url));
        let others = self.installed_rows("").into_iter().find(|r| r.program.key == key).map_or(0, |r| r.tracked.len());
        if let Some(e) = catalog_entry {
            if let Ok(a) = app_from_entry(e, os) {
                app = a;
            }
        } else {
            let base = inst::display_base(&program.name);
            app.name = if others == 0 { base } else { format!("{base} ({}/{})", app.author, app.name) };
            if others == 0 {
                if let Some(p) = &program.publisher {
                    app.author = p.clone();
                }
            }
        }
        inst::pick_link(&mut app, &program);
        self.add_app(app);
    }

    /// Looks online for the repo of one installed program.
    pub fn find_repos(&self, key: &str) {
        let Some(program) = self.snapshot().installed.into_iter().find(|p| p.key == key) else { return };
        if self.snapshot().finding.is_none() {
            self.stop_finding.store(false, Ordering::SeqCst);
        }
        let me = self.clone();
        self.job(async move {
            me.set_status(format!("Looking for {}'s repo…", program.name));
            let o = me.find_for(&program, true).await;
            me.set_status(finding_status(&program.name, o.found, &o.errors));
        });
    }

    /// Looks online for repos of every installed program that has no
    /// suggestion and no tracked app yet, one at a time (GitHub searches are
    /// spaced to stay within the rate limit). Stop with
    /// [`Backend::stop_finding`].
    pub fn find_repos_all(&self) {
        self.find_repos_many(None);
    }

    /// Looks online for repos of the given installed programs (by key),
    /// searching again even if they were searched before. `None` means every
    /// program not searched yet. Skips programs that already have a repo
    /// and Windows/driver/runtime components (see [`find_repos_with`]).
    ///
    /// [`find_repos_with`]: Backend::find_repos_with
    pub fn find_repos_many(&self, keys: Option<Vec<String>>) {
        self.find_repos_with(keys, false);
    }

    /// Like [`Backend::find_repos_many`]; `include_all` also searches
    /// programs that have a repo and components. Homepages are read
    /// [`FIND_PARALLEL`] at a time while GitHub searches stay spaced out,
    /// and what is found is saved as it comes in.
    pub fn find_repos_with(&self, keys: Option<Vec<String>>, include_all: bool) {
        if self.snapshot().finding.is_some() {
            return;
        }
        self.stop_finding.store(false, Ordering::SeqCst);
        let (mut has_repo, mut components) = (0, 0);
        let todo: Vec<InstalledProgram> = self
            .installed_rows("")
            .into_iter()
            .filter(|r| match &keys {
                Some(k) => k.contains(&r.program.key),
                None => !r.searched,
            })
            .filter(|r| {
                if include_all {
                    return true;
                }
                if !r.tracked.is_empty() || !r.suggestions.is_empty() {
                    has_repo += 1;
                    false
                } else if inst::is_component(&r.program) {
                    components += 1;
                    false
                } else {
                    true
                }
            })
            .map(|r| r.program)
            .collect();
        let skipped = match (has_repo, components) {
            (0, 0) => String::new(),
            (r, 0) => format!("; skipped {r} that already have a repo"),
            (0, c) => format!("; skipped {c} Windows, driver and runtime components"),
            (r, c) => format!("; skipped {r} that already have a repo and {c} Windows, driver and runtime components"),
        };
        if todo.is_empty() {
            self.set_status(format!("Nothing to look up{skipped}"));
            return;
        }
        let me = self.clone();
        self.job(async move {
            let total = todo.len();
            let sem = Arc::new(tokio::sync::Semaphore::new(FIND_PARALLEL));
            let tally = Arc::new(Mutex::new(FindTally::default()));
            me.state.lock().unwrap().finding = Some((0, total));
            me.notify();
            let mut set = tokio::task::JoinSet::new();
            for p in todo {
                let (me, sem, tally) = (me.clone(), sem.clone(), tally.clone());
                set.spawn(async move {
                    let Ok(_permit) = sem.acquire_owned().await else { return };
                    if me.stop_finding.load(Ordering::SeqCst) {
                        return;
                    }
                    let o = me.find_for(&p, true).await;
                    if o.stopped {
                        return;
                    }
                    let done = {
                        let mut t = tally.lock().unwrap();
                        t.done += 1;
                        t.found += o.found;
                        t.with += usize::from(o.found > 0);
                        t.failed += usize::from(!o.complete);
                        t.done
                    };
                    {
                        let mut s = me.state.lock().unwrap();
                        s.finding = Some((done, total));
                        s.status = format!("Finding repos {done}/{total}: {}", p.name);
                    }
                    me.notify();
                });
            }
            while set.join_next().await.is_some() {}
            let t = *tally.lock().unwrap();
            me.state.lock().unwrap().finding = None;
            let stopped = if t.done < total { format!(" (stopped after {})", t.done) } else { String::new() };
            let failed = if t.failed > 0 {
                format!("; {} couldn't be checked (they'll be tried again next time)", t.failed)
            } else {
                String::new()
            };
            me.set_status(format!("Found {} possible repos for {} of {total} programs{stopped}{failed}{skipped}", t.found, t.with));
        });
    }

    /// Tracks the best suggestion of each given installed program (by key),
    /// but only a trusted one: from the installer's own links, the catalog,
    /// or marked likely official. Programs already tracking it are left
    /// alone; programs with no trusted suggestion are skipped.
    pub fn track_official_many(&self, keys: &[String]) -> BulkTrack {
        let mut result = BulkTrack::default();
        let mut todo = Vec::new();
        for r in self.installed_rows("").into_iter().filter(|r| keys.contains(&r.program.key)) {
            match r.suggestion.filter(trusted) {
                Some(best) if r.tracked.iter().any(|t| same_repo(&t.url, &best.url)) => result.already += 1,
                Some(best) => todo.push((r.program.key, best.url)),
                None => result.skipped += 1,
            }
        }
        for (key, url) in &todo {
            self.link_installed(key, url);
        }
        result.linked = todo.len();
        let mut msg = format!("Tracked the official repo of {} programs", result.linked);
        if result.already > 0 {
            msg.push_str(&format!(", {} already tracked", result.already));
        }
        if result.skipped > 0 {
            msg.push_str(&format!(", skipped {} with no trusted repo", result.skipped));
        }
        self.set_status(msg);
        result
    }

    /// Stops "Find repos for all" after the current program.
    pub fn stop_finding(&self) {
        self.stop_finding.store(true, Ordering::SeqCst);
    }

    /// Sleeps `d`, waking early (false) if "Stop" is pressed.
    async fn sleep_unless_stopped(&self, d: Duration) -> bool {
        let end = Instant::now() + d;
        loop {
            if self.stop_finding.load(Ordering::SeqCst) {
                return false;
            }
            let now = Instant::now();
            if now >= end {
                return true;
            }
            tokio::time::sleep((end - now).min(Duration::from_millis(250))).await;
        }
    }

    /// Waits for this program's turn to search GitHub: searches are spaced
    /// by the rate limit, and a pause set after a rate limit holds back
    /// searches that had already reserved a slot. False if stopped.
    async fn wait_for_search_slot(&self) -> bool {
        loop {
            let wait = {
                let mut next = self.next_search.lock().unwrap();
                let now = Instant::now();
                let start = (*next).max(now);
                *next = start + crate::sources::config::github_search_spacing();
                start - now
            };
            if !self.sleep_unless_stopped(wait).await {
                return false;
            }
            let pause = *self.search_pause.lock().unwrap();
            let now = Instant::now();
            if now >= pause {
                return true;
            }
            // Paused after we reserved: wait it out, then take a new slot.
            if !self.sleep_unless_stopped(pause - now).await {
                return false;
            }
        }
    }

    /// Scrapes the program's homepage for repo links and, unless that found a
    /// likely official repo, searches GitHub (retrying after a rate limit,
    /// up to [`SEARCH_TRIES`] times). Only a lookup that completed marks the
    /// program as searched and replaces what was saved; after a failure the
    /// earlier results stay, with any homepage hits merged in.
    async fn find_for(&self, p: &InstalledProgram, search: bool) -> FindOutcome {
        let mut found = Vec::new();
        let mut out = FindOutcome::default();
        match inst::scrape_homepage(&self.client, p).await {
            Ok(s) => inst::merge(&mut found, s),
            // A homepage that can't be read is common and doesn't make the
            // lookup incomplete: GitHub search still decides.
            Err(e) => out.errors.push(format!("homepage: {e}")),
        }
        let mut complete = true;
        if search && !found.iter().any(|s| s.likely_official) {
            complete = false;
            for _ in 0..SEARCH_TRIES {
                if !self.wait_for_search_slot().await {
                    out.stopped = true;
                    break;
                }
                match inst::search_github(&self.client, p).await {
                    Ok(s) => {
                        inst::merge(&mut found, s);
                        complete = true;
                        break;
                    }
                    Err(e) => match e.downcast_ref::<inst::RateLimited>() {
                        Some(rl) => {
                            let wait = rl.wait.unwrap_or(Duration::from_secs(60));
                            let mut pause = self.search_pause.lock().unwrap();
                            *pause = (*pause).max(Instant::now() + wait);
                            out.rate_limited = true;
                        }
                        None => {
                            out.errors.push(e.to_string());
                            break;
                        }
                    },
                }
            }
            if !complete && out.rate_limited && !out.stopped {
                out.errors.push("GitHub search is rate limited".into());
            }
        }
        out.complete = complete;
        {
            let mut s = self.state.lock().unwrap();
            if complete {
                s.searched.insert(p.key.clone());
                s.found.insert(p.key.clone(), found);
            } else if !found.is_empty() {
                inst::merge(s.found.entry(p.key.clone()).or_default(), found);
            }
            out.found = s.found.get(&p.key).map_or(0, Vec::len);
        }
        self.persist();
        self.notify();
        out
    }

    /// Called from the worker thread after every change (e.g. to request a
    /// repaint).
    pub fn set_on_change(&self, f: impl Fn() + Send + 'static) {
        *self.on_change.lock().unwrap() = Some(Box::new(f));
    }

    pub fn snapshot(&self) -> Snapshot {
        self.state.lock().unwrap().clone()
    }

    pub fn target(&self) -> Target {
        self.target
    }

    pub fn search(&self, os: Os, query: &str) -> Vec<CatalogEntry> {
        catalog::search(&self.catalog, os, query).into_iter().cloned().collect()
    }

    /// Saves front-end preferences (merged into what is stored; a `null`
    /// value removes the key).
    pub fn set_ui(&self, values: BTreeMap<String, serde_json::Value>) {
        let touched_alerts = values.keys().any(|k| alerts::SWITCHES.iter().any(|(s, _)| s == k));
        {
            let mut s = self.state.lock().unwrap();
            for (k, v) in values {
                if v.is_null() {
                    s.ui.remove(&k);
                } else {
                    s.ui.insert(k, v);
                }
            }
            apply_globals(&s.ui);
        }
        if touched_alerts {
            self.alerts_changed();
        }
        self.persist();
        self.notify();
    }

    /// Whether adding an app checks it for updates right away (default on;
    /// tests turn it off to stay offline).
    pub fn set_auto_check(&self, on: bool) {
        self.auto_check.store(on, Ordering::SeqCst);
    }

    /// Icon URL for a catalog entry: its `icon:`, else its repo owner's avatar.
    pub fn entry_icon_url(&self, e: &CatalogEntry) -> Option<String> {
        icons::icon_url(e.icon.as_deref(), e.releases_url.as_deref().unwrap_or(""))
    }

    /// Icon URL for a repo (a tracked app's URL or a suggestion): the
    /// catalog's icon for that repo, else the owner's avatar.
    pub fn repo_icon_url(&self, repo_url: &str) -> Option<String> {
        let explicit = inst::repo_root(repo_url).and_then(|r| self.catalog_icons.get(&r.to_lowercase()).cloned());
        icons::icon_url(explicit.as_deref(), repo_url)
    }

    /// The decoded icon at `url`, for native front ends. Returns `None` while
    /// it downloads (the UI is notified when it's ready) or if it failed.
    pub fn icon(&self, url: &str) -> Option<Icon> {
        let me = self.clone();
        self.icons.get(url, &self.rt, &self.client, Arc::new(move || me.notify()))
    }

    pub fn is_tracked(&self, entry: &CatalogEntry, os: Os) -> bool {
        app_from_entry(entry, os)
            .map(|a| self.state.lock().unwrap().apps.iter().any(|t| t.url == a.url && t.platform == os))
            .unwrap_or(false)
    }

    fn notify(&self) {
        self.state.lock().unwrap().generation += 1;
        if let Some(f) = self.on_change.lock().unwrap().as_ref() {
            f();
        }
    }

    fn persist(&self) {
        let s = self.state.lock().unwrap();
        let store = Store { apps: s.apps.clone(), tags: s.tags.clone(), groups: s.groups.clone(), manual: s.manual.clone(), ui: s.ui.clone(), source_settings: s.source_settings.clone(), misc: s.misc.clone(), found: s.found.clone(), searched: s.searched.clone(), schema: STORE_SCHEMA };
        drop(s);
        if let Err(e) = store.save(&self.path) {
            self.set_status(format!("Couldn't save: {e}"));
        }
    }

    fn set_status(&self, msg: String) {
        if !msg.is_empty() && !msg.ends_with('…') {
            self.log(false, &msg);
        }
        self.state.lock().unwrap().status = msg;
        self.notify();
    }

    fn job<F>(&self, f: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        self.state.lock().unwrap().busy += 1;
        self.notify();
        let me = self.clone();
        self.rt.spawn(async move {
            f.await;
            me.state.lock().unwrap().busy -= 1;
            me.notify();
        });
    }

    /// Applies `f` to the tracked apps, then saves and notifies.
    pub fn update_apps(&self, f: impl FnOnce(&mut Vec<App>)) {
        f(&mut self.state.lock().unwrap().apps);
        self.persist();
        self.notify();
    }

    /// Sets (or, with null, removes) per-app settings, such as Update health
    /// overrides. Keys are upstream's `additionalSettings` names.
    pub fn set_app_settings(&self, ids: &[(String, Os)], values: &BTreeMap<String, serde_json::Value>) {
        self.update_apps(|apps| {
            for a in apps.iter_mut().filter(|a| ids.iter().any(|(u, o)| &a.url == u && a.platform == *o)) {
                for (k, v) in values {
                    // List options arrive as one line of text.
                    let listed = v.as_str().and_then(|t| crate::view::list_option_value(k, t, a.settings.get(k)));
                    let v = listed.as_ref().unwrap_or(v);
                    if v.is_null() || v.as_str() == Some("") {
                        a.settings.remove(k);
                    } else {
                        a.settings.insert(k.clone(), v.clone());
                    }
                }
            }
        });
    }

    /// Update health: ignore the current version's warnings (`Version`),
    /// ignore them for good (`Always`), or watch again (`Watch`).
    pub fn set_health_ignore(&self, ids: &[(String, Os)], how: HealthIgnore) {
        self.update_apps(|apps| {
            for a in apps.iter_mut().filter(|a| ids.iter().any(|(u, o)| &a.url == u && a.platform == *o)) {
                match how {
                    HealthIgnore::Version => a.health.dismissed_version = Some(a.latest_version.clone()),
                    HealthIgnore::Always => a.health.enabled = false,
                    HealthIgnore::Watch => {
                        a.health.enabled = true;
                        a.health.dismissed_version = None;
                    }
                }
            }
        });
    }

    /// Adds a catalog entry for `os` and checks it right away.
    pub fn add_entry(&self, entry: &CatalogEntry, os: Os) {
        match app_from_entry(entry, os) {
            Ok(app) => self.add_app(app),
            Err(e) => self.set_status(e.to_string()),
        }
    }

    /// Adds every given catalog entry not tracked yet. Returns how many.
    pub fn add_entries(&self, entries: &[CatalogEntry], os: Os) -> usize {
        let todo: Vec<&CatalogEntry> = entries.iter().filter(|e| !self.is_tracked(e, os)).collect();
        for e in &todo {
            self.add_entry(e, os);
        }
        if entries.len() > 1 {
            self.set_status(format!("Added {} apps ({} already tracked)", todo.len(), entries.len() - todo.len()));
        }
        todo.len()
    }

    pub fn add_url(&self, url: &str, os: Os) {
        self.add_url_as(url, os, None)
    }

    /// Adds `url`, checked by the named source when one is given.
    pub fn add_url_as(&self, url: &str, os: Os, override_id: Option<&str>) {
        match app_from_url_as(url, os, override_id) {
            Ok(app) => self.add_app(app),
            Err(e) => self.set_status(e.to_string()),
        }
    }

    fn add_app(&self, app: App) {
        let id = (app.url.clone(), app.platform);
        {
            let mut s = self.state.lock().unwrap();
            if s.apps.iter().any(|a| (a.url.clone(), a.platform) == id) {
                s.status = format!("{} is already tracked", app.name);
                return;
            }
            s.status = format!("Added {}", app.name);
            let guessed = library::guess_app_local(&app, &self.catalog);
            let set = s.tags.entry(tag_key_app(&app.url, app.platform)).or_default();
            set.apply_guess(guessed);
            let mut app = app;
            app.categories = set.tags.iter().cloned().collect();
            s.apps.push(app);
        }
        self.persist();
        self.refresh_installed();
        if self.auto_check.load(Ordering::SeqCst) {
            self.check(Some(id));
        }
    }

    pub fn remove(&self, url: &str, os: Os) {
        self.remove_many(&[(url.to_string(), os)]);
    }

    /// Stops tracking every given app (`(url, platform)` pairs).
    pub fn remove_many(&self, ids: &[(String, Os)]) {
        let removed = {
            let mut s = self.state.lock().unwrap();
            let before = s.apps.len();
            s.apps.retain(|a| !ids.iter().any(|(u, o)| &a.url == u && a.platform == *o));
            for (u, o) in ids {
                s.tags.remove(&tag_key_app(u, *o));
            }
            before - s.apps.len()
        };
        self.persist();
        if ids.len() > 1 {
            self.set_status(format!("Removed {removed} apps"));
        } else {
            self.notify();
        }
    }

    /// Checks one app (`Some((url, os))`) or all of them.
    pub fn check(&self, only: Option<(String, Os)>) {
        self.check_many(only.map(|id| vec![id]));
    }

    /// Checks the given apps (`(url, platform)` pairs), or all with `None`.
    pub fn check_many(&self, only: Option<Vec<(String, Os)>>) {
        let me = self.clone();
        self.job(async move {
            let apps: Vec<App> = me
                .snapshot()
                .apps
                .into_iter()
                // "Check all" leaves disabled apps alone; asking for one still checks it.
                .filter(|a| match &only {
                    None => !a.disabled,
                    Some(ids) => ids.iter().any(|(u, o)| &a.url == u && a.platform == *o),
                })
                .collect();
            let mut errors = Vec::new();
            let mut failed = Vec::new();
            let mut found = Vec::new();
            let globals = me.state.lock().unwrap().ui.clone();
            for mut app in apps {
                let before = (has_update(&app), app.latest_version.clone());
                match check_app(&me.client, &mut app, me.target).await {
                    Ok(()) => {
                        refresh_repo_info(&me.client, &mut app, &globals).await;
                        app.consecutive_failed_checks = 0;
                        app.last_check_error = None;
                        // A newly offered version (not one already shown).
                        if has_update(&app) && (!before.0 || before.1 != app.latest_version) {
                            found.push(app.setting_str("appName").unwrap_or(&app.name).to_string());
                        }
                        let mut s = me.state.lock().unwrap();
                        if let Some(slot) = s.apps.iter_mut().find(|a| a.url == app.url && a.platform == app.platform) {
                            *slot = app;
                        }
                    }
                    Err(e) => {
                        let mut s = me.state.lock().unwrap();
                        if let Some(slot) = s.apps.iter_mut().find(|a| a.url == app.url && a.platform == app.platform) {
                            if crate::health::counts_as_failure(&e) {
                                slot.consecutive_failed_checks += 1;
                            }
                            slot.last_check_error = Some(e.to_string());
                        }
                        me.log(true, &format!("{}: {e}", app.name));
                        errors.push(format!("{}: {e}", app.name));
                        failed.push(app.name.clone());
                    }
                }
                me.notify();
            }
            me.persist();
            me.refresh_installed();
            me.alert(alerts::NOTIFY_UPDATES, alerts::updates_alert(&found));
            me.alert(alerts::NOTIFY_ERRORS, alerts::errors_alert(&failed));
            me.set_status(if errors.is_empty() {
                "Up to date".into()
            } else {
                errors.join("; ")
            });
        });
    }

    /// Downloads the app's chosen asset; marks it installed at that version.
    pub fn download(&self, url: &str, os: Os) {
        let Some(app) = self.snapshot().apps.into_iter().find(|a| a.url == url && a.platform == os) else {
            return;
        };
        let me = self.clone();
        self.job(async move {
            me.set_status(format!("Downloading {}…", app.name));
            match me.download_one(&app).await {
                Ok(path) => {
                    me.alert(alerts::NOTIFY_DOWNLOADS, Some((format!("Downloaded {}", app.name), path.display().to_string())));
                    me.set_status(format!("Saved to {}", path.display()))
                }
                Err(e) => me.set_status(format!("{}: {e}", app.name)),
            }
        });
    }

    /// Downloads the newest release of each given app (`(url, platform)`
    /// pairs) that has an update and a file for this platform, one at a time.
    pub fn update_many(&self, ids: &[(String, Os)]) {
        self.download_many_where(ids, true);
    }

    /// Downloads the newest release file of each given app that has one for
    /// its platform, whether or not it is an update, one at a time.
    pub fn download_many(&self, ids: &[(String, Os)]) {
        self.download_many_where(ids, false);
    }

    fn download_many_where(&self, ids: &[(String, Os)], only_updates: bool) {
        let apps: Vec<App> = self
            .snapshot()
            .apps
            .into_iter()
            .filter(|a| ids.iter().any(|(u, o)| &a.url == u && a.platform == *o))
            .collect();
        let (todo, skipped): (Vec<App>, Vec<App>) =
            apps.into_iter().partition(|a| (!only_updates || has_update(a)) && a.latest_asset.is_some());
        let (what, why) = if only_updates { ("updates", "no update") } else { ("files", "no file for its platform") };
        if todo.is_empty() {
            return self.set_status(format!("Nothing to download: none of the {} selected apps has {what}", ids.len()));
        }
        let me = self.clone();
        self.job(async move {
            let total = todo.len();
            let mut errors = Vec::new();
            for (i, app) in todo.iter().enumerate() {
                me.set_status(format!("Downloading {}/{total}: {}…", i + 1, app.name));
                if let Err(e) = me.download_one(app).await {
                    me.log(true, &format!("{}: {e}", app.name));
                    errors.push(format!("{}: {e}", app.name));
                }
            }
            let mut msg = format!("Downloaded {} of {total} {what} to {}", total - errors.len(), downloads_dir().display());
            if !skipped.is_empty() {
                msg.push_str(&format!("; skipped {} with {why}", skipped.len()));
            }
            if !errors.is_empty() {
                msg.push_str(&format!(" ({})", errors.join("; ")));
            }
            me.set_status(msg);
        });
    }

    /// Downloads `app`'s chosen asset; marks it installed at that version if
    /// the OS doesn't report it.
    async fn download_one(&self, app: &App) -> anyhow::Result<PathBuf> {
        let asset = app.latest_asset.as_ref().ok_or_else(|| anyhow!("no download for this platform"))?;
        let (path, verified) = self.fetch_and_save(app, asset).await?;
        // Only a portable file counts as being on this version once downloaded;
        // an installer has to be run first (see `record_download`).
        let kind = LaunchKind::of(app.latest_asset_info.as_ref().map(|i| i.kind));
        self.record_download(app, &app.latest_version, path.clone(), kind, verified);
        Ok(path)
    }
}

/// What [`Backend::track_official_many`] did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BulkTrack {
    /// Newly tracked.
    pub linked: usize,
    /// Already tracking their trusted repo.
    pub already: usize,
    /// No trusted suggestion (nothing, or only a homepage/search result
    /// that isn't marked likely official).
    pub skipped: usize,
}

/// A suggestion safe to track without the user looking at it.
pub fn trusted(s: &RepoSuggestion) -> bool {
    s.likely_official || matches!(s.origin, inst::SuggestionOrigin::Installer | inst::SuggestionOrigin::Catalog)
}

fn same_repo(a: &str, b: &str) -> bool {
    a.trim_end_matches('/').eq_ignore_ascii_case(b.trim_end_matches('/'))
}

fn finding_status(name: &str, n: usize, errors: &[String]) -> String {
    let mut msg = format!("{n} possible repos for {name}");
    if !errors.is_empty() {
        msg = format!("{msg} ({})", errors.join("; "));
    }
    msg
}

/// Whether two version strings name the same release, ignoring a leading
/// "v", packaging words and trailing ".0" parts (Windows often registers
/// "0.102.3290.0" for the release tagged "v0.102.3290").
pub fn same_release(installed: &str, latest: &str) -> bool {
    if crate::version::installed_matches_remote(installed, latest) {
        return true;
    }
    let trim = |v: &str| {
        let mut parts: Vec<String> = crate::version::normalize_version_for_comparison(v)
            .split('.')
            .filter(|p| !p.is_empty())
            .map(String::from)
            .collect();
        while parts.len() > 1 && parts.last().is_some_and(|p| p == "0") {
            parts.pop();
        }
        parts
    };
    let a = trim(installed);
    !a.is_empty() && a == trim(latest)
}

/// Whether `app` shows an update badge.
pub fn has_update(app: &App) -> bool {
    !app.held
        && !app.disabled
        && !app.latest_version.is_empty()
        && !app.installed_version.as_deref().is_some_and(|i| same_release(i, &app.latest_version))
        && crate::version::is_updateable(
            app.installed_version.as_deref(),
            &app.latest_version,
            app.skipped_version.as_deref(),
            true,
            app.track_only(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_catalog_loads() {
        let c = builtin_catalog();
        assert!(catalog::search(&c, Os::Windows, "keepass").len() == 1);
        assert!(catalog::search(&c, Os::Android, "").len() > 50);
    }

    #[test]
    fn windows_versions_match_tags() {
        assert!(same_release("0.102.3290.0", "v0.102.3290"));
        assert!(same_release("32.1.0", "32.1.0"));
        assert!(same_release("2.7.9", "2.7.9.0"));
        assert!(same_release("v1.0", "1"));
        assert!(!same_release("0.102.3290.0", "v0.102.3291"));
        assert!(!same_release("32.1.0", "33.0.3"));
        assert!(!same_release("1.0.1", "1.0.10"));
        let mut a = app_from_url("https://github.com/microsoft/PowerToys", Os::Windows).unwrap();
        a.installed_version = Some("0.102.3290.0".into());
        a.latest_version = "v0.102.3290".into();
        assert!(!has_update(&a));
        a.latest_version = "v0.103.0".into();
        assert!(has_update(&a));
    }

    #[test]
    fn old_hold_moves_out_of_pinned_with_a_backup() {
        let dir = std::env::temp_dir().join(format!("discoverium-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("apps.json");
        let mut a = app_from_url("https://github.com/foo/bar", Os::Windows).unwrap();
        a.pinned = true; // how the first desktop builds stored "Stay on this version"
        let mut old = serde_json::to_value(Store { apps: vec![a], ..Default::default() }).unwrap();
        old.as_object_mut().unwrap().remove("schema");
        old["apps"][0].as_object_mut().unwrap().remove("held");
        let text = serde_json::to_string(&old).unwrap();
        std::fs::write(&path, &text).unwrap();
        let s = Store::load(&path);
        assert_eq!(s.schema, STORE_SCHEMA);
        assert!(s.apps[0].held && !s.apps[0].pinned);
        assert_eq!(std::fs::read_to_string(dir.join("apps.json.bak-v0")).unwrap(), text, "backed up as it was");
        // Once saved as v2, pin-to-top is left alone.
        let mut s2 = s.clone();
        s2.apps[0].pinned = true;
        s2.save(&path).unwrap();
        let s3 = Store::load(&path);
        assert!(s3.apps[0].pinned && s3.apps[0].held);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn upstream_setting_keys_and_defaults() {
        let mut a = app_from_url("https://github.com/foo/bar", Os::Windows).unwrap();
        assert!(settings_for(&a).fallback_to_older_releases, "upstream's form defaults it to on");
        a.settings.insert("fallbackToOlderReleases".into(), false.into());
        a.settings.insert("invertReleaseTitlesFilter".into(), true.into());
        let s = settings_for(&a);
        assert!(!s.fallback_to_older_releases && s.invert_release_title_filter);
    }

    fn backend_with(programs: Vec<InstalledProgram>) -> (Backend, PathBuf) {
        let dir = std::env::temp_dir().join(format!("discoverium-test-{}-{:?}", std::process::id(), std::thread::current().id()));
        let path = dir.join("apps.json");
        let _ = std::fs::remove_file(&path);
        let b = Backend::new(path.clone());
        b.set_auto_check(false);
        b.set_installed_provider(Arc::new(move || programs.clone()));
        (b, dir)
    }

    #[test]
    fn find_repo_skips_components_and_programs_with_a_repo_and_saves_results() {
        let prog = |name: &str, publisher: Option<&str>| InstalledProgram {
            name: name.into(),
            key: name.into(),
            publisher: publisher.map(String::from),
            ..Default::default()
        };
        let (b, dir) = backend_with(vec![
            prog("Microsoft Visual C++ 2015-2022 Redistributable (x64)", Some("Microsoft Corporation")),
            prog("Realtek Audio Console", Some("Realtek Semiconductor Corp.")),
            prog("OBS Studio", None), // the catalog knows its repo
        ]);
        b.find_repos_with(None, false);
        let status = b.snapshot().status;
        assert!(status.contains("Nothing to look up"), "{status}");
        assert!(status.contains("skipped 1 that already have a repo and 2 Windows, driver and runtime components"), "{status}");
        assert!(b.snapshot().finding.is_none());

        // What a lookup finds is saved, so it survives a restart. (No
        // homepage and no search: stays offline.)
        let p = prog("Some Tool", None);
        b.rt.block_on(b.find_for(&p, false));
        let path = dir.join("apps.json");
        assert!(Store::load(&path).found.contains_key("Some Tool"));
        let again = Backend::new(path);
        assert!(again.snapshot().found.contains_key("Some Tool"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A local stand-in for api.github.com that gives the scripted replies
    /// in order (the last one repeats) and counts requests.
    fn scripted_github(replies: Vec<String>) -> (String, Arc<std::sync::atomic::AtomicUsize>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let h = hits.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut s = stream;
                let mut buf = [0u8; 8192];
                let _ = s.read(&mut buf);
                let i = h.fetch_add(1, Ordering::SeqCst);
                let reply = &replies[i.min(replies.len() - 1)];
                let _ = s.write_all(reply.as_bytes());
            }
        });
        (base, hits)
    }

    fn http(status: &str, headers: &str, body: &str) -> String {
        format!("HTTP/1.1 {status}\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
    }

    #[test]
    fn failed_searches_are_not_saved_as_searched_and_rate_limits_are_retried() {
        let _api = crate::sources::config::TEST_API_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tool = InstalledProgram { name: "Sometool".into(), key: "Sometool".into(), ..Default::default() };
        let hit = r#"{"items":[{"html_url":"https://github.com/someone/sometool","name":"sometool","fork":false,"archived":false,"stargazers_count":500,"owner":{"login":"someone"}}]}"#;
        let (b, dir) = backend_with(vec![tool.clone()]);

        // 1. GitHub fails (500): not searched, and the earlier result stays.
        let earlier = inst::RepoSuggestion::new("https://github.com/someone/earlier".into(), inst::SuggestionOrigin::Search, false);
        b.state.lock().unwrap().found.insert("Sometool".into(), vec![earlier.clone()]);
        let (base, _) = scripted_github(vec![http("500 Internal Server Error", "", "{}")]);
        crate::sources::config::set_test_api(Some(base));
        let o = b.rt.block_on(b.find_for(&tool, true));
        assert!(!o.complete && !o.errors.is_empty(), "{o:?}");
        let s = b.snapshot();
        assert!(!s.searched.contains("Sometool"), "a failed search isn't a search");
        assert_eq!(s.found["Sometool"], vec![earlier.clone()], "earlier results survive");
        assert!(!b.installed_rows("")[0].searched);

        // 2. Rate limited once (with Retry-After), then found: retried after
        // the pause, and saved as searched.
        let (base, hits) = scripted_github(vec![
            http("403 Forbidden", "Retry-After: 1\r\nX-RateLimit-Remaining: 0\r\n", r#"{"message":"API rate limit exceeded"}"#),
            http("200 OK", "", hit),
        ]);
        crate::sources::config::set_test_api(Some(base));
        let started = Instant::now();
        let o = b.rt.block_on(b.find_for(&tool, true));
        assert!(o.complete && o.rate_limited, "{o:?}");
        assert_eq!(hits.load(Ordering::SeqCst), 2, "one retry");
        assert!(started.elapsed() >= Duration::from_millis(900), "waited for Retry-After");
        let s = b.snapshot();
        assert!(s.searched.contains("Sometool"));
        assert!(s.found["Sometool"].iter().any(|f| f.url == "https://github.com/someone/sometool"));
        crate::sources::config::set_test_api(None);

        // 3. Saved, so a restart keeps both the result and "searched".
        let again = Backend::new(dir.join("apps.json"));
        assert!(again.snapshot().searched.contains("Sometool"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_results_from_the_v2_build_are_searched_again() {
        let dir = std::env::temp_dir().join(format!("discoverium-v2found-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("apps.json");
        let real = inst::RepoSuggestion::new("https://github.com/a/b".into(), inst::SuggestionOrigin::Search, false);
        let mut v2 = serde_json::to_value(Store::default()).unwrap();
        v2["schema"] = 2.into();
        v2["found"] = serde_json::json!({ "Empty": [], "Real": [real] });
        v2.as_object_mut().unwrap().remove("searched");
        std::fs::write(&path, v2.to_string()).unwrap();
        let s = Store::load(&path);
        assert!(!s.found.contains_key("Empty") && !s.searched.contains("Empty"), "looked up again");
        assert!(s.searched.contains("Real") && s.found.contains_key("Real"));
        assert!(dir.join("apps.json.bak-v2").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn several_repos_per_program() {
        let p = InstalledProgram {
            name: "OBS Studio".into(),
            version: Some("32.1.0".into()),
            key: "OBS Studio".into(),
            ..Default::default()
        };
        let (b, dir) = backend_with(vec![p]);
        let os = Os::current();
        let row = |b: &Backend| b.installed_rows("obs").remove(0);
        assert_eq!(row(&b).suggestion.unwrap().url, "https://github.com/obsproject/obs-studio");
        // Linking state is set synchronously; update checks run in the background.
        b.link_installed("OBS Studio", "https://github.com/obsproject/obs-studio/releases");
        b.link_installed("OBS Studio", "https://github.com/someone/obs-fork");
        let r = row(&b);
        assert_eq!(r.tracked.len(), 2);
        assert!(r.tracked.iter().all(|t| t.picked));
        assert_eq!(r.tracked[0].name, "OBS Studio");
        assert_eq!(r.tracked[1].name, "OBS Studio (someone/obs-fork)");
        let snap = b.snapshot();
        assert!(snap.apps.iter().all(|a| a.installed_version.as_deref() == Some("32.1.0")));
        b.remove("https://github.com/someone/obs-fork", os);
        assert_eq!(row(&b).tracked.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn bulk_track_and_remove() {
        let prog = |name: &str| InstalledProgram { name: name.into(), key: name.into(), version: Some("1.0".into()), ..Default::default() };
        let (b, dir) = backend_with(vec![prog("OBS Studio"), prog("KeePassXC"), prog("Some Local Tool")]);
        let keys: Vec<String> = ["OBS Studio", "KeePassXC", "Some Local Tool"].map(String::from).to_vec();
        // The catalog knows the first two; the third has no trusted repo.
        assert_eq!(b.track_official_many(&keys), BulkTrack { linked: 2, already: 0, skipped: 1 });
        assert_eq!(b.snapshot().apps.len(), 2);
        assert!(b.snapshot().status.contains("skipped 1"));
        // Already tracked: nothing more to link.
        assert_eq!(b.track_official_many(&keys), BulkTrack { linked: 0, already: 2, skipped: 1 });
        let ids: Vec<(String, Os)> = b.snapshot().apps.iter().map(|a| (a.url.clone(), a.platform)).collect();
        // Never checked, so no update and no file: nothing to download, no job started.
        b.update_many(&ids);
        assert!(b.snapshot().status.starts_with("Nothing to download"));
        b.download_many(&ids);
        assert!(b.snapshot().status.starts_with("Nothing to download"));
        assert_eq!(b.snapshot().busy, 0);
        b.remove_many(&ids);
        assert!(b.snapshot().apps.is_empty());
        // Add selected: skips what is tracked already.
        let os = Os::current();
        let found = b.search(os, "keepassxc");
        assert_eq!(b.add_entries(&found, os), found.len());
        assert_eq!(b.add_entries(&found, os), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_trusted_suggestions_are_bulk_tracked() {
        use crate::installed::SuggestionOrigin as O;
        let s = |origin, likely_official| RepoSuggestion { url: "https://github.com/a/b".into(), origin, likely_official, name: None, stars: None, description: None };
        assert!(trusted(&s(O::Installer, false)));
        assert!(trusted(&s(O::Catalog, false)));
        assert!(trusted(&s(O::Homepage, true)));
        assert!(!trusted(&s(O::Homepage, false)));
        assert!(!trusted(&s(O::Search, false)));
        assert!(same_repo("https://github.com/A/b/", "https://github.com/a/B"));
    }

    #[test]
    fn app_from_entry_uses_source() {
        let c = builtin_catalog();
        let e = c.iter().find(|e| e.name == "KeePassXC").unwrap();
        let a = app_from_entry(e, Os::Windows).unwrap();
        assert_eq!(a.url, "https://github.com/keepassxreboot/keepassxc");
        assert_eq!(a.author, "KeePassXC Team");
    }
}
