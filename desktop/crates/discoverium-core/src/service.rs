//! The app layer shared by every front end: tracked apps, the Search
//! catalog, update checks and downloads.
//!
//! Front ends call the async functions directly (Tauri, iced) or through the
//! thread-backed [`Backend`] (egui, Slint), which keeps a snapshot that the UI
//! polls each frame.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Context};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::catalog::{self, CatalogEntry};
use crate::installed::{self as inst, InstalledProgram, RepoSuggestion};
use crate::model::App;
use crate::sources::{self, CommonSettings};
use crate::target::{best_asset, default_preference, Os, Target};

/// Desktop entries shipped with the app (`desktop/catalog/apps.yml`).
pub const DESKTOP_CATALOG: &str = include_str!("../../../catalog/apps.yml");
/// Upstream's curated Android list (`repo/apps.yml`), for Android mode.
pub const ANDROID_CATALOG: &str = include_str!("../../../../repo/apps.yml");

/// The built-in catalog: desktop entries first, then upstream's Android list.
pub fn builtin_catalog() -> Vec<CatalogEntry> {
    catalog::merge(vec![
        catalog::parse_curated(DESKTOP_CATALOG).unwrap_or_default(),
        catalog::parse_curated(ANDROID_CATALOG).unwrap_or_default(),
    ])
}

pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent("discoverium-desktop")
        .build()
        .expect("http client")
}

/// Tracked apps, persisted as JSON.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Store {
    pub apps: Vec<App>,
}

impl Store {
    pub fn default_path() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Discoverium")
            .join("apps.json")
    }

    pub fn load(path: &Path) -> Store {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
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
        fallback_to_older_releases: app.setting_bool("fallbackToOlderReleases"),
        release_title_filter: app.setting_str("filterReleaseTitlesByRegEx").map(String::from),
        invert_release_title_filter: app.setting_bool("invertReleaseTitleFilter"),
        version_extraction_regex: app.setting_str("versionExtractionRegEx").map(String::from),
        match_group: app.setting_str("matchGroupToUse").map(String::from),
    }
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
    let url = Url::parse(raw)?;
    let all = sources::all();
    let source = sources::for_url(&all, &url).ok_or_else(|| anyhow!("no source handles {url}"))?;
    let std_url = source.standardize_url(&url)?;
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
        skipped_version: None,
        release_date: None,
        changelog: None,
        release_url: None,
        last_update_check: None,
        pinned: false,
        disabled: false,
        categories: vec![],
        settings: Default::default(),
    })
}

/// Fetches the latest release of `app` and picks the asset for `target`.
pub async fn check_app(client: &reqwest::Client, app: &mut App, target: Target) -> anyhow::Result<()> {
    let url = Url::parse(&app.url)?;
    let all = sources::all();
    let source = sources::for_url(&all, &url).ok_or_else(|| anyhow!("no source handles {url}"))?;
    let release = source.latest_release(client, &url, &settings_for(app)).await?;
    let pairs: Vec<(String, String)> = release
        .assets
        .iter()
        .map(|a| (a.name.clone(), a.url.clone()))
        .collect();
    let target = Target { os: app.platform, ..target };
    let pick = best_asset(&pairs, target, &default_preference(target.os));
    app.latest_asset = pick.as_ref().and_then(|(p, _)| release.assets.iter().find(|a| a.url == p.1).cloned());
    app.latest_asset_info = pick.map(|(_, i)| i);
    app.latest_version = release.version;
    app.release_date = release.date;
    app.changelog = release.changelog;
    app.release_url = release.url;
    app.last_update_check = Some(Utc::now());
    Ok(())
}

/// Downloads the chosen asset of `app` into `dir`; returns the file path.
pub async fn download(client: &reqwest::Client, app: &App, dir: &Path) -> anyhow::Result<PathBuf> {
    let asset = app
        .latest_asset
        .as_ref()
        .ok_or_else(|| anyhow!("no download for this platform"))?;
    let bytes = client
        .get(&asset.url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await
        .context("download failed")?;
    std::fs::create_dir_all(dir)?;
    let path = dir.join(&asset.name);
    std::fs::write(&path, &bytes)?;
    Ok(path)
}

pub fn downloads_dir() -> PathBuf {
    dirs::download_dir().unwrap_or_else(std::env::temp_dir)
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
}

/// An installed program with its suggested repo and tracking state.
#[derive(Debug, Clone, Serialize)]
pub struct InstalledRow {
    #[serde(flatten)]
    pub program: InstalledProgram,
    pub suggestion: Option<RepoSuggestion>,
    /// URL of the tracked app linked to this program, if any.
    pub tracked_url: Option<String>,
}

type Provider = Arc<dyn Fn() -> Vec<InstalledProgram> + Send + Sync>;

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
}

impl Backend {
    pub fn new(path: PathBuf) -> Backend {
        let store = Store::load(&path);
        Backend {
            rt: Arc::new(tokio::runtime::Runtime::new().expect("tokio runtime")),
            client: http_client(),
            state: Arc::new(Mutex::new(Snapshot {
                apps: store.apps,
                ..Default::default()
            })),
            path,
            target: Target::current(),
            catalog: Arc::new(builtin_catalog()),
            on_change: Arc::new(Mutex::new(None)),
            provider: Arc::new(Mutex::new(None)),
        }
    }

    /// Sets how installed programs are listed (from `discoverium-platform`)
    /// and runs a first scan.
    pub fn set_installed_provider(&self, p: Provider) {
        *self.provider.lock().unwrap() = Some(p);
        self.refresh_installed();
    }

    /// Re-lists installed programs, links tracked apps to them and refreshes
    /// their installed versions.
    pub fn refresh_installed(&self) {
        let Some(p) = self.provider.lock().unwrap().clone() else { return };
        let list = p();
        let os = self.target.os;
        {
            let mut s = self.state.lock().unwrap();
            inst::reconcile(&mut s.apps, &list, os);
            s.installed = list;
        }
        self.persist();
        self.notify();
    }

    /// Installed programs with repo suggestions, optionally filtered.
    pub fn installed_rows(&self, query: &str) -> Vec<InstalledRow> {
        let s = self.snapshot();
        let os = self.target.os;
        let q = query.to_lowercase();
        s.installed
            .iter()
            .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.publisher.as_deref().is_some_and(|x| x.to_lowercase().contains(&q)))
            .map(|p| InstalledRow {
                suggestion: inst::suggest_repo(p, &self.catalog, os),
                tracked_url: s
                    .apps
                    .iter()
                    .find(|a| a.platform == os && a.setting_str(inst::LINK_KEY) == Some(p.key.as_str()))
                    .map(|a| a.url.clone()),
                program: p.clone(),
            })
            .collect()
    }

    /// Tracks an installed program using `repo_url` (the suggestion or one
    /// the user typed). Re-linking replaces an earlier link.
    pub fn link_installed(&self, key: &str, repo_url: &str) {
        let os = self.target.os;
        let Some(program) = self.snapshot().installed.into_iter().find(|p| p.key == key) else {
            return self.set_status("That program is no longer installed".into());
        };
        let mut app = match app_from_url(repo_url, os) {
            Ok(a) => a,
            Err(e) => return self.set_status(format!("Can't use {repo_url}: {e}")),
        };
        let catalog_name = inst::suggest_repo(&program, &self.catalog, os).and_then(|s| s.name);
        app.name = catalog_name.unwrap_or_else(|| {
            let n = inst::display_base(&program.name);
            if n.is_empty() { program.name.clone() } else { n }
        });
        if let Some(p) = &program.publisher {
            app.author = p.clone();
        }
        app.installed_version = program.version.clone();
        app.settings.insert(inst::LINK_KEY.into(), key.into());
        self.update_apps(|apps| {
            apps.retain(|a| !(a.platform == os && a.setting_str(inst::LINK_KEY) == Some(key)));
        });
        self.add_app(app);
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

    pub fn is_tracked(&self, entry: &CatalogEntry, os: Os) -> bool {
        app_from_entry(entry, os)
            .map(|a| self.state.lock().unwrap().apps.iter().any(|t| t.url == a.url && t.platform == os))
            .unwrap_or(false)
    }

    fn notify(&self) {
        if let Some(f) = self.on_change.lock().unwrap().as_ref() {
            f();
        }
    }

    fn persist(&self) {
        let s = self.state.lock().unwrap();
        let store = Store { apps: s.apps.clone() };
        drop(s);
        if let Err(e) = store.save(&self.path) {
            self.set_status(format!("Couldn't save: {e}"));
        }
    }

    fn set_status(&self, msg: String) {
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

    /// Adds a catalog entry for `os` and checks it right away.
    pub fn add_entry(&self, entry: &CatalogEntry, os: Os) {
        match app_from_entry(entry, os) {
            Ok(app) => self.add_app(app),
            Err(e) => self.set_status(e.to_string()),
        }
    }

    pub fn add_url(&self, url: &str, os: Os) {
        match app_from_url(url, os) {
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
            s.apps.push(app);
        }
        self.persist();
        self.refresh_installed();
        self.check(Some(id));
    }

    pub fn remove(&self, url: &str, os: Os) {
        self.state
            .lock()
            .unwrap()
            .apps
            .retain(|a| !(a.url == url && a.platform == os));
        self.persist();
        self.notify();
    }

    /// Checks one app (`Some((url, os))`) or all of them.
    pub fn check(&self, only: Option<(String, Os)>) {
        let me = self.clone();
        self.job(async move {
            let apps: Vec<App> = me
                .snapshot()
                .apps
                .into_iter()
                .filter(|a| only.as_ref().is_none_or(|(u, o)| &a.url == u && a.platform == *o))
                .collect();
            let mut errors = Vec::new();
            for mut app in apps {
                match check_app(&me.client, &mut app, me.target).await {
                    Ok(()) => {
                        let mut s = me.state.lock().unwrap();
                        if let Some(slot) = s
                            .apps
                            .iter_mut()
                            .find(|a| a.url == app.url && a.platform == app.platform)
                        {
                            *slot = app;
                        }
                    }
                    Err(e) => errors.push(format!("{}: {e}", app.name)),
                }
                me.notify();
            }
            me.persist();
            me.refresh_installed();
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
            match download(&me.client, &app, &downloads_dir()).await {
                Ok(path) => {
                    {
                        let mut s = me.state.lock().unwrap();
                        if let Some(a) = s.apps.iter_mut().find(|a| a.url == app.url && a.platform == app.platform) {
                            a.installed_version = Some(app.latest_version.clone());
                        }
                    }
                    me.persist();
                    me.set_status(format!("Saved to {}", path.display()));
                }
                Err(e) => me.set_status(format!("{}: {e}", app.name)),
            }
        });
    }
}

/// Whether `app` shows an update badge.
pub fn has_update(app: &App) -> bool {
    !app.latest_version.is_empty()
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
    fn app_from_entry_uses_source() {
        let c = builtin_catalog();
        let e = c.iter().find(|e| e.name == "KeePassXC").unwrap();
        let a = app_from_entry(e, Os::Windows).unwrap();
        assert_eq!(a.url, "https://github.com/keepassxreboot/keepassxc");
        assert_eq!(a.author, "KeePassXC Team");
    }
}
