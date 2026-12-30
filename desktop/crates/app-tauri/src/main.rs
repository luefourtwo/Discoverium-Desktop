//! Discoverium Desktop: Tauri front-end prototype. The Svelte UI in `ui/`
//! calls these commands; the shared core does the work.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use discoverium_core::catalog::CatalogEntry;
use discoverium_core::model::App;
use discoverium_core::service::{entry_tags, has_update, Backend, BulkTrack, DownloadedFile, InstalledRow, ManualProgram, Store, TagTarget, VersionList};
use discoverium_core::tags::{Group, TagSet};
use discoverium_core::target::Os;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Emitter, Manager, State};
use discoverium_core::view;

#[derive(Serialize)]
struct AppView {
    #[serde(flatten)]
    app: App,
    has_update: bool,
    icon_url: Option<String>,
    tags: TagSet,
    /// Update health: reasons, labels, ignored, hidden.
    health_report: discoverium_core::health::Report,
    /// Show chips this app matches (core `view::app_show_keys`).
    show: Vec<&'static str>,
    source_name: String,
    source_author: String,
    /// The app's group when grouping by tag is on, else "".
    group: String,
    /// The id of the source that checks it (for source-specific options).
    source_id: &'static str,
    /// List options as the one line they are edited as.
    option_text: BTreeMap<&'static str, String>,
}

#[derive(Serialize)]
struct InstalledView {
    #[serde(flatten)]
    row: InstalledRow,
    icon_url: Option<String>,
    show: Vec<&'static str>,
}

#[derive(Serialize)]
struct SnapshotView {
    apps: Vec<AppView>,
    busy: usize,
    status: String,
    /// "Find repos for all" progress: [done, total].
    finding: Option<(usize, usize)>,
    groups: Vec<Group>,
    /// [tag, count], most used first.
    tag_counts: Vec<(String, usize)>,
    manual: Vec<ManualProgram>,
    /// Saved look (theme, accent, compact, …).
    ui: BTreeMap<String, serde_json::Value>,
    /// Version lists and last downloads, by "url|Os".
    versions: BTreeMap<String, VersionList>,
    downloads: BTreeMap<String, DownloadedFile>,
    /// Which tokens are set (never the tokens) and the request proxy.
    sources: discoverium_core::sources::config::SourceConfigView,
    misc: Vec<MiscView>,
    /// The newest 200 log lines, oldest first.
    log: Vec<discoverium_core::service::records::LogEntry>,
}

#[derive(Serialize)]
struct MiscView {
    #[serde(flatten)]
    item: discoverium_core::service::misc::MiscItem,
    has_update: bool,
    what_key: &'static str,
    what_label: String,
    status: String,
}

#[derive(Serialize)]
struct EntryView {
    #[serde(flatten)]
    entry: CatalogEntry,
    tracked: bool,
    /// Show chips this result matches (core `view::search_show_keys`).
    show: Vec<&'static str>,
    icon_url: Option<String>,
    tags: BTreeSet<String>,
}

/// Developer check: with DISCOVERIUM_LAYOUT_CHECK set to a file path, the
/// UI measures its elements under each style and writes them there, so a
/// style that moves anything shows up as a number.
#[tauri::command]
fn layout_check_on() -> bool {
    std::env::var_os("DISCOVERIUM_LAYOUT_CHECK").is_some()
}

#[tauri::command]
fn layout_check_write(json: String) {
    if let Some(path) = std::env::var_os("DISCOVERIUM_LAYOUT_CHECK") {
        let _ = std::fs::write(path, json);
    }
}

/// Appends an error from the web UI to `<local data>/Discoverium/logs/ui-errors.log`
/// (on Windows `%LOCALAPPDATA%`), so a UI that silently stops can be diagnosed.
#[tauri::command]
fn log_ui_error(message: String) {
    use std::io::Write;
    let base = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = base.join("Discoverium").join("logs");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("ui-errors.log");
    // Keep it small: start over past 1 MB.
    if std::fs::metadata(&path).map(|m| m.len() > 1 << 20).unwrap_or(false) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let msg: String = message.chars().take(4000).collect();
        let _ = writeln!(f, "[unix {when}] {msg}");
    }
}

#[tauri::command]
fn snapshot(b: State<'_, Backend>) -> SnapshotView {
    snapshot_of(&b)
}

fn snapshot_of(b: &Backend) -> SnapshotView {
    let mut s = b.snapshot();
    let tag_counts = s.tag_counts();
    let heads = s.order_apps();
    let apps = s
        .apps
        .iter()
        .cloned()
        .zip(heads)
        .map(|(mut app, group)| {
            // Custom name and author (upstream `appName` / `appAuthor`) replace
            // the source's for display; the source's stay alongside.
            let source_name = app.name.clone();
            let source_author = app.author.clone();
            if let Some(n) = app.setting_str("appName").map(str::trim).filter(|n| !n.is_empty()) {
                app.name = n.to_string();
            }
            if let Some(n) = app.setting_str("appAuthor").map(str::trim).filter(|n| !n.is_empty()) {
                app.author = n.to_string();
            }
            let has_update = has_update(&app);
            let health_report = discoverium_core::health::report_now(&app, &s.ui);
            let option_text = view::LIST_OPTIONS
                .iter()
                .filter_map(|(k, ..)| Some((*k, view::list_option_text(k, app.settings.get(*k)?)?)))
                .collect();
            AppView {
                source_id: discoverium_core::service::source_id(&app),
                option_text,
                show: view::app_show_keys(&app, has_update, health_report.has_issues()),
                has_update,
                icon_url: b.repo_icon_url(&app.url),
                tags: s.app_tags(&app),
                health_report,
                source_name,
                source_author,
                group,
                app,
            }
        })
        .collect();
    SnapshotView {
        apps,
        busy: s.busy,
        status: s.status,
        finding: s.finding,
        groups: s.groups,
        tag_counts,
        manual: s.manual,
        ui: s.ui,
        versions: s.versions,
        downloads: s.downloads,
        sources: s.sources,
        log: s.log[s.log.len().saturating_sub(200)..].to_vec(),
        misc: s
            .misc
            .into_iter()
            .map(|m| MiscView {
                has_update: m.has_update(),
                what_key: view::misc_what_key(&m.what),
                what_label: m.what.label(),
                status: view::misc_status(&m),
                item: m,
            })
            .collect(),
    }
}

/// Adds a Misc item; the error is shown in the add form.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn misc_add(b: State<'_, Backend>, url: String, what: String, branch: String, path: String, prereleases: bool, on_update: discoverium_core::service::misc::OnUpdate, folder: Option<String>, current: Option<String>) -> Result<(), String> {
    b.add_misc(&url, view::misc_what(&what, &branch, &path, prereleases), on_update, folder.filter(|f| !f.is_empty()).map(Into::into), current)
        .map_err(|e| e.to_string())
}

/// Changes what counts as an update, what to do and the folder.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn misc_edit(b: State<'_, Backend>, index: usize, what: String, branch: String, path: String, prereleases: bool, on_update: discoverium_core::service::misc::OnUpdate, folder: Option<String>) {
    let what = view::misc_what(&what, &branch, &path, prereleases);
    b.edit_misc(index, |m| {
        m.what = what;
        m.on_update = on_update;
        m.folder = folder.filter(|f| !f.is_empty()).map(Into::into);
    });
}

#[tauri::command]
fn misc_action(b: State<'_, Backend>, index: usize, action: discoverium_core::service::misc::MiscAction) {
    b.misc_action(index, action);
}

#[tauri::command]
fn misc_check(b: State<'_, Backend>, urls: Option<Vec<String>>) {
    b.check_misc(urls);
}

/// Picks a folder and writes an export there; returns its path.
#[tauri::command]
async fn export_apps(b: State<'_, Backend>, format: discoverium_core::service::records::ExportFormat) -> Result<Option<String>, String> {
    let b = b.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(dir) = discoverium_platform::files::pick_folder_titled("Pick where to save the export") else { return Ok(None) };
        b.export_to(format, &dir).map(|p| Some(p.display().to_string())).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Picks an export file and adds its apps; returns what happened.
#[tauri::command]
async fn import_apps(b: State<'_, Backend>) -> Result<Option<String>, String> {
    let b = b.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = discoverium_platform::files::pick_json() else { return Ok(None) };
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        b.import(&text).map(|r| Some(r.text())).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Turns the scheduled task on or off (and saves the switch), or re-creates
/// it for a new schedule (`on` = None). Errors leave the switch as it was.
#[tauri::command]
fn set_scheduled_task(b: State<'_, Backend>, on: Option<bool>) -> Result<(), String> {
    use discoverium_core::service::records::{task_hours, SCHEDULED_TASK};
    let ui = b.snapshot().ui;
    let was = ui.get(SCHEDULED_TASK).and_then(|v| v.as_bool()).unwrap_or(false);
    let want = on.unwrap_or(was);
    if on.is_none() && !was {
        return Ok(());
    }
    discoverium_platform::schedule::set_task(want, task_hours(&ui)).map_err(|e| {
        b.log(true, &format!("Scheduled task: {e}"));
        e.to_string()
    })?;
    b.log(false, if want { "Scheduled task set" } else { "Scheduled task removed" });
    if on.is_some() {
        b.set_ui([(SCHEDULED_TASK.to_string(), if want { true.into() } else { serde_json::Value::Null })].into());
    }
    Ok(())
}

#[tauri::command]
fn clear_log(b: State<'_, Backend>) {
    b.clear_log();
}

#[tauri::command]
fn show_log_file(b: State<'_, Backend>) -> Result<(), String> {
    discoverium_platform::files::show_in_folder(&b.log_path()).map_err(|e| e.to_string())
}

/// A folder picker with its own title (on a worker thread).
#[tauri::command]
async fn pick_folder(title: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || discoverium_platform::files::pick_folder_titled(&title).map(|p| p.display().to_string()))
        .await
        .ok()
        .flatten()
}

/// "<short commit>, <commit date>" of this build (plus "with local changes").
#[tauri::command]
fn build_info() -> &'static str {
    discoverium_platform::BUILD
}

/// The lists every front end shares (core `view`): themes, accent presets,
/// Show chips, Settings categories and their icons.
#[derive(Serialize)]
struct ViewInfo {
    themes: &'static [view::ThemeInfo],
    styles: &'static [view::StyleInfo],
    style_heading: &'static str,
    style_note: &'static str,
    colors: &'static [view::StyleInfo],
    color_heading: &'static str,
    color_use_heading: &'static str,
    color_elements: &'static [(&'static str, &'static str, &'static str)],
    preview_heading: &'static str,
    setting_help: &'static [(&'static str, &'static str)],
    app_options: &'static [view::AppOption],
    app_options_heading: &'static str,
    source_choices: &'static [(&'static str, &'static str)],
    source_hosts: Vec<&'static str>,
    about_text: &'static str,
    about_credits: &'static str,
    alert_switches: &'static [(&'static str, &'static str)],
    min_age_hours: Vec<(i64, String)>,
    sorts: Vec<(&'static str, &'static str)>,
    min_age_hours_label: &'static str,
    repo_rename_label: &'static str,
    misc_intro: &'static str,
    misc_what: &'static [(&'static str, &'static str)],
    misc_on_update: Vec<(discoverium_core::service::misc::OnUpdate, &'static str)>,
    misc_current_help: &'static str,
    intervals: &'static [(i64, &'static str)],
    /// Hue per navigation and Settings category (Vibrant).
    category_hues: std::collections::BTreeMap<&'static str, f64>,
    /// Each theme's swatch: background, surface, text, accent.
    swatches: BTreeMap<&'static str, [&'static str; 4]>,
    theme_accents: BTreeMap<&'static str, &'static str>,
    accent_presets: &'static [&'static str],
    show: BTreeMap<&'static str, &'static [view::ShowChip]>,
    settings_sections: &'static [view::SettingsSection],
    icons: BTreeMap<&'static str, &'static [&'static str]>,
    icon_licence: &'static str,
    tag_row_limit: usize,
    settings_narrow_px: f32,
    health_checks: &'static [view::HealthCheck],
    health_intro: &'static str,
    tokens: &'static [view::SourceToken],
    sources_intro: &'static str,
    proxy_note: &'static str,
}

#[tauri::command]
fn view_info() -> ViewInfo {
    let keys = ["dark", "light", "oled", "contrast", "warm"];
    let sw = |k| {
        let p = view::palette(k);
        [p.bg, p.btn, p.text, p.accent]
    };
    let mut icons: BTreeMap<&'static str, &'static [&'static str]> = BTreeMap::new();
    for n in ["update", "health", "source", "palette", "info", "collapse", "expand", "apps", "search", "installed", "misc", "settings", "add", "check", "chevron"] {
        icons.insert(n, view::icon_svg_paths(n));
    }
    ViewInfo {
        themes: &view::THEMES,
        styles: &view::STYLES,
        style_heading: view::STYLE_HEADING,
        style_note: view::STYLE_NOTE,
        colors: &view::COLORS,
        color_heading: view::COLOR_HEADING,
        color_use_heading: view::COLOR_USE_HEADING,
        color_elements: &view::COLOR_ELEMENTS,
        preview_heading: view::PREVIEW_HEADING,
        setting_help: view::SETTING_HELP,
        app_options: view::APP_OPTIONS,
        app_options_heading: view::APP_OPTIONS_HEADING,
        source_choices: view::SOURCE_CHOICES,
        source_hosts: discoverium_core::sources::hosts(),
        about_text: view::ABOUT_TEXT,
        about_credits: view::ABOUT_CREDITS,
        alert_switches: discoverium_core::service::alerts::SWITCHES,
        sorts: discoverium_core::service::order::SORTS.to_vec(),
        min_age_hours: discoverium_core::service::MIN_AGE_HOUR_OPTIONS.iter().map(|h| (*h, view::min_age_hours_label(*h))).collect(),
        min_age_hours_label: view::MIN_AGE_HOURS_LABEL,
        repo_rename_label: view::REPO_RENAME_LABEL,
        misc_intro: view::MISC_INTRO,
        misc_what: &view::MISC_WHAT_CHOICES,
        misc_on_update: discoverium_core::service::misc::ON_UPDATE_CHOICES.to_vec(),
        misc_current_help: view::MISC_CURRENT_HELP,
        intervals: &discoverium_core::service::records::INTERVALS,
        category_hues: ["apps", "search", "installed", "misc", "settings", "updates", "health", "sources", "appearance", "about"]
            .into_iter()
            .filter_map(|c| view::category_hue(c).map(|h| (c, h)))
            .collect(),
        swatches: keys.iter().map(|k| (*k, sw(k))).collect(),
        theme_accents: keys.iter().map(|k| (*k, view::palette(k).accent)).collect(),
        accent_presets: &view::ACCENT_PRESETS,
        show: [("apps", &view::SHOW_APPS[..]), ("installed", &view::SHOW_INSTALLED[..]), ("search", &view::SHOW_SEARCH[..])].into_iter().collect(),
        settings_sections: &view::SETTINGS_SECTIONS,
        icons,
        icon_licence: view::ICON_LICENCE,
        tag_row_limit: view::TAG_ROW_LIMIT,
        settings_narrow_px: view::SETTINGS_NARROW_PX,
        health_checks: &view::HEALTH_CHECKS,
        health_intro: view::HEALTH_INTRO,
        tokens: &view::SOURCE_TOKENS,
        sources_intro: view::SOURCES_INTRO,
        proxy_note: view::PROXY_NOTE,
    }
}

/// Saves look settings (a null value removes one).
#[tauri::command]
fn set_ui(app: tauri::AppHandle, b: State<'_, Backend>, values: BTreeMap<String, serde_json::Value>) {
    let tray = values.contains_key(view::CLOSE_TO_TRAY);
    b.set_ui(values);
    if tray {
        if let Err(e) = sync_tray(&app, &b) {
            eprintln!("tray: {e}");
        }
    }
}

/// The tray icon, only while "Keep running in the tray when closed" is on.
fn sync_tray(app: &tauri::AppHandle, backend: &Backend) -> tauri::Result<()> {
    let want = view::close_to_tray(&backend.snapshot().ui);
    let have = app.tray_by_id("main").is_some();
    if !want && have {
        app.remove_tray_by_id("main");
    } else if want && !have {
        let open = MenuItem::with_id(app, "open", "Open Discoverium", true, None::<&str>)?;
        let check = MenuItem::with_id(app, "check", "Check for updates", true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
        let sep = PredefinedMenuItem::separator(app)?;
        let menu = Menu::with_items(app, &[&open, &check, &sep, &quit])?;
        let b = backend.clone();
        TrayIconBuilder::with_id("main")
            .icon(app.default_window_icon().unwrap().clone())
            .tooltip("Discoverium")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_tray_icon_event(|tray, ev| {
                if let tauri::tray::TrayIconEvent::Click {
                    button: tauri::tray::MouseButton::Left,
                    button_state: tauri::tray::MouseButtonState::Up,
                    ..
                } = ev
                {
                    show_main(tray.app_handle());
                }
            })
            .on_menu_event(move |app, ev| match ev.id.as_ref() {
                "open" => show_main(app),
                "check" => b.check(None),
                "quit" => app.exit(0),
                _ => {}
            })
            .build(app)?;
    }
    Ok(())
}

fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// The look as the core works it out for the saved style (colors, shapes,
/// spacing, translucency); `dark` is what the web view reports for Windows.
#[tauri::command]
/// The look for the look settings the window has right now (passed in, so a
/// style picked a moment ago counts even before the store has saved it).
fn style_look(ui: BTreeMap<String, serde_json::Value>, dark: bool) -> view::Look {
    view::look_env(&ui, dark, discoverium_platform::windows_transparency())
}

/// Windows' material behind the window (Mica, or blur on Windows 10) for
/// Liquid (Mica, else blur) and Redmond (Mica only); returns what was applied.
#[tauri::command]
fn set_glass(window: tauri::WebviewWindow, kind: String, dark: bool) -> &'static str {
    let Ok(hwnd) = window.hwnd() else { return "none" };
    // Clear first, so going from blur to a Mica-only style on Windows 10
    // leaves a solid window rather than the old blur.
    discoverium_platform::clear_glass(hwnd.0 as isize);
    discoverium_platform::apply_backdrop(hwnd.0 as isize, dark, &kind)
}

#[tauri::command]
fn current_platform(b: State<'_, Backend>) -> Os {
    b.target().os
}

#[tauri::command]
fn search(b: State<'_, Backend>, os: Os, query: String) -> Vec<EntryView> {
    b.search(os, &query)
        .into_iter()
        .map(|entry| {
            let tracked = b.is_tracked(&entry, os);
            EntryView { show: view::search_show_keys(tracked), tracked, icon_url: b.entry_icon_url(&entry), tags: entry_tags(&entry), entry }
        })
        .collect()
}

#[tauri::command]
fn add_entry(b: State<'_, Backend>, os: Os, name: String) {
    if let Some(e) = b.search(os, "").into_iter().find(|e| e.name == name) {
        b.add_entry(&e, os);
    }
}

#[tauri::command]
fn add_url(b: State<'_, Backend>, os: Os, url: String, source: Option<String>) {
    b.add_url_as(&url, os, source.as_deref().filter(|s| !s.is_empty()));
}

#[tauri::command]
fn check(b: State<'_, Backend>, url: Option<String>, os: Option<Os>) {
    b.check(url.zip(os));
}

/// Loads an app's releases (`more`: the next page) for choosing a version.
#[tauri::command]
fn load_versions(b: State<'_, Backend>, url: String, os: Os, more: bool) {
    b.load_versions(&url, os, more);
}

/// Downloads exactly `version` (checksum checked). Installs nothing.
#[tauri::command]
fn download_version(b: State<'_, Backend>, url: String, os: Os, version: String) {
    b.download_version(&url, os, &version);
}

/// Runs the downloaded installer, or shows the file in its folder.
#[tauri::command]
fn open_download(b: State<'_, Backend>, url: String, os: Os) -> Result<(), String> {
    b.open_download(&url, os).map_err(|e| e.to_string())
}

/// Holds an app at its version (no update badge) or releases it.
#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    discoverium_platform::files::open_url(&url).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_source_token(b: State<'_, Backend>, key: String, value: Option<String>) -> Result<(), String> {
    b.set_source_token(&key, value.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_github_proxy(b: State<'_, Backend>, value: String) -> Result<(), String> {
    b.set_github_proxy(&value).map_err(|e| e.to_string())
}

/// Remaining GitHub allowance with the typed token (or the saved one).
#[tauri::command]
async fn test_github_token(b: State<'_, Backend>, token: Option<String>) -> Result<discoverium_core::sources::config::RateLimit, String> {
    b.test_github_token(token).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn set_hold(b: State<'_, Backend>, url: String, os: Os, hold: bool) {
    b.set_hold(&url, os, hold);
}

#[tauri::command]
fn download(b: State<'_, Backend>, url: String, os: Os) {
    b.download(&url, os);
}

#[tauri::command]
fn remove(b: State<'_, Backend>, url: String, os: Os) {
    b.remove(&url, os);
}

#[tauri::command]
fn installed(b: State<'_, Backend>, query: String) -> Vec<InstalledView> {
    installed_of(&b, &query)
}

fn installed_of(b: &Backend, query: &str) -> Vec<InstalledView> {
    b.installed_rows(query)
        .into_iter()
        .map(|row| {
            let repo = row.tracked.first().map(|t| t.url.clone()).or_else(|| row.suggestion.as_ref().map(|s| s.url.clone()));
            InstalledView { icon_url: repo.and_then(|u| b.repo_icon_url(&u)), show: view::installed_show_keys(&row), row }
        })
        .collect()
}

#[tauri::command]
fn refresh_installed(b: State<'_, Backend>) {
    b.refresh_installed();
}

#[tauri::command]
fn link_installed(b: State<'_, Backend>, key: String, url: String) {
    b.link_installed(&key, url.trim());
}

#[tauri::command]
fn find_repos(b: State<'_, Backend>, key: String) {
    b.find_repos(&key);
}

#[tauri::command]
fn find_repos_all(b: State<'_, Backend>) {
    b.find_repos_all();
}

#[tauri::command]
fn stop_finding(b: State<'_, Backend>) {
    b.stop_finding();
}

/// One tracked app, as the UI names it in bulk calls.
#[derive(serde::Deserialize)]
struct AppId {
    url: String,
    os: Os,
}

fn ids(apps: Vec<AppId>) -> Vec<(String, Os)> {
    apps.into_iter().map(|a| (a.url, a.os)).collect()
}

/// Sets per-app settings (Update health overrides, …); null or "" removes.
#[tauri::command]
fn set_app_settings(b: State<'_, Backend>, apps: Vec<AppId>, values: BTreeMap<String, serde_json::Value>) {
    b.set_app_settings(&ids(apps), &values);
}

/// Per-app actions: skip_version, mark_updated, disable, pin, accept_rename, …
#[tauri::command]
fn app_action(b: State<'_, Backend>, apps: Vec<AppId>, action: discoverium_core::service::AppAction) {
    b.app_action(&ids(apps), action);
}

/// Uses one of the latest release's files as the app's file.
#[tauri::command]
fn choose_file(b: State<'_, Backend>, url: String, os: Os, name: String) {
    b.choose_file(&url, os, &name);
}

/// Update health: "version", "always" or "watch".
#[tauri::command]
fn set_health_ignore(b: State<'_, Backend>, apps: Vec<AppId>, how: discoverium_core::service::HealthIgnore) {
    b.set_health_ignore(&ids(apps), how);
}

#[tauri::command]
fn check_many(b: State<'_, Backend>, apps: Vec<AppId>) {
    b.check_many(Some(ids(apps)));
}

#[tauri::command]
fn update_many(b: State<'_, Backend>, apps: Vec<AppId>) {
    b.update_many(&ids(apps));
}

#[tauri::command]
fn download_many(b: State<'_, Backend>, apps: Vec<AppId>) {
    b.download_many(&ids(apps));
}

#[tauri::command]
fn remove_many(b: State<'_, Backend>, apps: Vec<AppId>) {
    b.remove_many(&ids(apps));
}

#[tauri::command]
fn add_entries(b: State<'_, Backend>, os: Os, names: Vec<String>) -> usize {
    let entries: Vec<CatalogEntry> = b.search(os, "").into_iter().filter(|e| names.contains(&e.name)).collect();
    b.add_entries(&entries, os)
}

#[tauri::command]
fn find_repos_many(b: State<'_, Backend>, keys: Vec<String>, include_all: Option<bool>) {
    b.find_repos_with(Some(keys), include_all.unwrap_or(false));
}

#[tauri::command]
fn track_official_many(b: State<'_, Backend>, keys: Vec<String>) -> BulkTrack {
    b.track_official_many(&keys)
}

#[tauri::command]
fn add_tag(b: State<'_, Backend>, targets: Vec<TagTarget>, tag: String) -> usize {
    b.add_tag(&targets, &tag)
}

#[tauri::command]
fn remove_tag(b: State<'_, Backend>, targets: Vec<TagTarget>, tag: String) -> usize {
    b.remove_tag(&targets, &tag)
}

#[tauri::command]
fn guess_tags(b: State<'_, Backend>, targets: Vec<TagTarget>) {
    b.guess_tags(&targets);
}

#[tauri::command]
fn save_group(b: State<'_, Backend>, group: Group) {
    b.save_group(group);
}

#[tauri::command]
fn rename_group(b: State<'_, Backend>, old: String, new: String) {
    b.rename_group(&old, &new);
}

#[tauri::command]
fn delete_group(b: State<'_, Backend>, name: String) {
    b.delete_group(&name);
}

#[tauri::command]
fn add_manual(b: State<'_, Backend>, name: String, version: Option<String>, publisher: Option<String>, path: Option<String>) -> Option<String> {
    b.add_manual(&name, version, publisher, path)
}

#[tauri::command]
fn update_manual(b: State<'_, Backend>, program: ManualProgram) {
    b.update_manual(program);
}

#[tauri::command]
fn remove_manual(b: State<'_, Backend>, key: String) {
    b.remove_manual(&key);
}

/// What "Pick .exe…" / "Pick folder…" found.
#[derive(Serialize)]
struct Picked {
    path: String,
    name: Option<String>,
    version: Option<String>,
    publisher: Option<String>,
}

/// Opens a native dialog (on a worker thread, so the window keeps painting).
#[tauri::command]
async fn pick_program(folder: bool) -> Option<Picked> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = if folder { discoverium_platform::files::pick_folder() } else { discoverium_platform::files::pick_exe() }?;
        let info = if folder { Default::default() } else { discoverium_platform::files::exe_info(&path) };
        Some(Picked { path: path.display().to_string(), name: info.name, version: info.version, publisher: info.publisher })
    })
    .await
    .ok()
    .flatten()
}

fn main() {
    discoverium_platform::schedule::check_only_if_asked();
    // One running copy per data folder. A second launch asks this one to
    // show its window (see the listener in setup) and exits.
    let instance = discoverium_platform::instance::single_instance_or_exit(&Store::default_path());
    let backend = Backend::new(Store::default_path());
    backend.set_installed_provider(discoverium_platform::installed::provider());
    backend.set_file_version_reader(discoverium_platform::files::file_version_reader());
    backend.set_launcher(discoverium_platform::files::launcher());
    // Layout tests: write what the page is given at start, as JSON, and exit
    // (no window), so the UI can be drawn in a test browser.
    if let Some(dir) = std::env::args().skip_while(|a| a != "--dump-ui-state").nth(1) {
        let dir = std::path::PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        let w = |name: &str, v: serde_json::Value| std::fs::write(dir.join(name), serde_json::to_string(&v).unwrap_or_default());
        w("view_info.json", serde_json::to_value(view_info()).unwrap_or_default()).ok();
        w("snapshot.json", serde_json::to_value(snapshot_of(&backend)).unwrap_or_default()).ok();
        w("installed.json", serde_json::to_value(installed_of(&backend, "")).unwrap_or_default()).ok();
        w("platform.json", serde_json::to_value(backend.target().os).unwrap_or_default()).ok();
        let looks: BTreeMap<String, serde_json::Value> = ["default", "material", "liquid", "redmond"]
            .iter()
            .flat_map(|st| ["dark", "light"].map(move |th| (st, th)))
            .map(|(st, th)| {
                let ui = BTreeMap::from([("style".to_string(), serde_json::json!(st)), ("theme".to_string(), serde_json::json!(th))]);
                (format!("{st}|{th}"), serde_json::to_value(view::look_env(&ui, th == "dark", false)).unwrap_or_default())
            })
            .collect();
        w("looks.json", serde_json::to_value(looks).unwrap_or_default()).ok();
        std::process::exit(0);
    }
    backend.set_alerter(discoverium_platform::notify::alerter());
    backend.set_alert_forget(std::sync::Arc::new(discoverium_platform::notify::forget));
    backend.set_secret_store(discoverium_platform::secrets::store());
    backend.start_scheduler();
    tauri::Builder::default()
        .manage(backend.clone())
        .setup(move |app| {
            if let Some(lock) = instance {
                let handle = app.handle().clone();
                let _ = lock.listen(move || {
                    let h = handle.clone();
                    let _ = handle.run_on_main_thread(move || {
                        if let Some(w) = h.get_webview_window("main") {
                            let _ = w.unminimize();
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    });
                });
                app.manage(lock);
            }
            let handle = app.handle().clone();
            backend.set_on_change(move || {
                let _ = handle.emit("changed", ());
            });
            sync_tray(app.handle(), &backend)?;
            Ok(())
        })
        // Closing quits, unless the tray setting is on: then it hides.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.app_handle().tray_by_id("main").is_some() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            set_scheduled_task,
            export_apps,
            import_apps,
            clear_log,
            show_log_file,
            misc_add,
            misc_edit,
            misc_action,
            misc_check,
            pick_folder,
            log_ui_error,
            layout_check_on,
            layout_check_write,
            open_link,
            set_source_token,
            set_github_proxy,
            test_github_token,
            set_ui,
            style_look,
            set_glass,
            load_versions,
            download_version,
            open_download,
            set_hold,
            snapshot,
            current_platform,
            search,
            add_entry,
            add_url,
            check,
            download,
            remove,
            installed,
            refresh_installed,
            link_installed,
            find_repos,
            find_repos_all,
            stop_finding,
            check_many,
            set_app_settings,
            app_action,
            choose_file,
            build_info,
            view_info,
            set_health_ignore,
            update_many,
            download_many,
            remove_many,
            add_entries,
            find_repos_many,
            track_official_many,
            add_tag,
            remove_tag,
            guess_tags,
            save_group,
            rename_group,
            delete_group,
            add_manual,
            update_manual,
            remove_manual,
            pick_program
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
