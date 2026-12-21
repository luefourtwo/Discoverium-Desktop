//! Discoverium Desktop: Tauri front-end prototype. The Svelte UI in `ui/`
//! calls these commands; the shared core does the work.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use discoverium_core::catalog::CatalogEntry;
use discoverium_core::model::App;
use discoverium_core::service::{has_update, Backend, InstalledRow, Store};
use discoverium_core::target::Os;
use serde::Serialize;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Emitter, Manager, State};

#[derive(Serialize)]
struct AppView {
    #[serde(flatten)]
    app: App,
    has_update: bool,
    icon_url: Option<String>,
}

#[derive(Serialize)]
struct InstalledView {
    #[serde(flatten)]
    row: InstalledRow,
    icon_url: Option<String>,
}

#[derive(Serialize)]
struct SnapshotView {
    apps: Vec<AppView>,
    busy: usize,
    status: String,
    /// "Find repos for all" progress: [done, total].
    finding: Option<(usize, usize)>,
}

#[derive(Serialize)]
struct EntryView {
    #[serde(flatten)]
    entry: CatalogEntry,
    tracked: bool,
    icon_url: Option<String>,
}

#[tauri::command]
fn snapshot(b: State<'_, Backend>) -> SnapshotView {
    let s = b.snapshot();
    SnapshotView {
        apps: s
            .apps
            .into_iter()
            .map(|app| AppView { has_update: has_update(&app), icon_url: b.repo_icon_url(&app.url), app })
            .collect(),
        busy: s.busy,
        status: s.status,
        finding: s.finding,
    }
}

#[tauri::command]
fn current_platform(b: State<'_, Backend>) -> Os {
    b.target().os
}

#[tauri::command]
fn search(b: State<'_, Backend>, os: Os, query: String) -> Vec<EntryView> {
    b.search(os, &query)
        .into_iter()
        .map(|entry| EntryView { tracked: b.is_tracked(&entry, os), icon_url: b.entry_icon_url(&entry), entry })
        .collect()
}

#[tauri::command]
fn add_entry(b: State<'_, Backend>, os: Os, name: String) {
    if let Some(e) = b.search(os, "").into_iter().find(|e| e.name == name) {
        b.add_entry(&e, os);
    }
}

#[tauri::command]
fn add_url(b: State<'_, Backend>, os: Os, url: String) {
    b.add_url(&url, os);
}

#[tauri::command]
fn check(b: State<'_, Backend>, url: Option<String>, os: Option<Os>) {
    b.check(url.zip(os));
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
    b.installed_rows(&query)
        .into_iter()
        .map(|row| {
            let repo = row.tracked.first().map(|t| t.url.clone()).or_else(|| row.suggestion.as_ref().map(|s| s.url.clone()));
            InstalledView { icon_url: repo.and_then(|u| b.repo_icon_url(&u)), row }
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

fn main() {
    let backend = Backend::new(Store::default_path());
    backend.set_installed_provider(discoverium_platform::installed::provider());
    tauri::Builder::default()
        .manage(backend.clone())
        .setup(move |app| {
            let handle = app.handle().clone();
            backend.set_on_change(move || {
                let _ = handle.emit("changed", ());
            });

            let open = MenuItem::with_id(app, "open", "Open Discoverium", true, None::<&str>)?;
            let check = MenuItem::with_id(app, "check", "Check for updates", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&open, &check, &sep, &quit])?;
            let b = backend.clone();
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Discoverium")
                .menu(&menu)
                .on_menu_event(move |app, ev| match ev.id.as_ref() {
                    "open" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "check" => b.check(None),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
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
            stop_finding
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
