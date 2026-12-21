//! Discoverium Desktop: Slint front-end prototype.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::rc::Rc;

use discoverium_core::model::App;
use discoverium_core::service::{has_update, Backend, Store};
use discoverium_core::target::Os;
use slint::{Model, ModelRc, SharedString, VecModel};

slint::slint! {
    #[edition = "1.19"]
    import { Button, LineEdit, ComboBox, ListView, TabWidget, HorizontalBox, VerticalBox, GroupBox, ScrollView, Spinner, Palette } from "std-widgets.slint";

    export struct AppRow {
        key: int,
        name: string,
        author: string,
        platform: string,
        installed: string,
        latest: string,
        update: bool,
        can-download: bool,
    }

    export struct EntryRow {
        key: int,
        name: string,
        author: string,
        description: string,
        categories: string,
        verified: bool,
        tracked: bool,
    }

    export struct Detail {
        visible: bool,
        name: string,
        author: string,
        url: string,
        platform: string,
        installed: string,
        latest: string,
        released: string,
        asset: string,
        changelog: string,
        can-download: bool,
    }

    export component MainWindow inherits Window {
        title: "Discoverium (Slint)";
        preferred-width: 1100px;
        preferred-height: 720px;

        in property <[AppRow]> apps;
        in property <[EntryRow]> results;
        in property <Detail> detail;
        in property <string> status;
        in property <bool> busy;
        in-out property <int> platform-index;
        in-out property <string> query;
        in-out property <string> add-url;

        callback check-all();
        callback check(int);
        callback download(int);
        callback remove(int);
        callback select(int);
        callback close-detail();
        callback add-entry(int);
        callback add-url-clicked();
        callback search-changed();

        VerticalBox {
            HorizontalBox {
                VerticalBox {
                    TabWidget {
                        Tab {
                            title: "Apps (" + apps.length + ")";
                            VerticalBox {
                                HorizontalBox {
                                    Button { text: "Check all"; clicked => { root.check-all(); } }
                                    LineEdit { placeholder-text: "https://github.com/owner/repo"; text <=> root.add-url; }
                                    Button { text: "Add"; clicked => { root.add-url-clicked(); } }
                                }
                                if apps.length == 0: Text { text: "No apps tracked yet. Find some in Search, or add a GitHub URL above."; }
                                ListView {
                                    for app in apps: HorizontalBox {
                                        TouchArea {
                                            min-width: 220px;
                                            clicked => { root.select(app.key); }
                                            VerticalLayout {
                                                Text { text: app.name; font-weight: 600; }
                                                Text { text: app.author; color: #888; }
                                            }
                                        }
                                        Text { text: app.platform; min-width: 80px; vertical-alignment: center; }
                                        Text { text: app.installed == "" ? "—" : app.installed; min-width: 90px; vertical-alignment: center; }
                                        Text {
                                            text: app.update ? app.latest + "  ⬆ update" : (app.latest == "" ? "…" : app.latest);
                                            color: app.update ? #1fa19a : Palette.foreground;
                                            min-width: 140px; vertical-alignment: center;
                                        }
                                        Button { text: "Check"; clicked => { root.check(app.key); } }
                                        if app.can-download: Button { text: "Download"; clicked => { root.download(app.key); } }
                                    }
                                }
                            }
                        }
                        Tab {
                            title: "Search";
                            VerticalBox {
                                HorizontalBox {
                                    Text { text: "Platform:"; vertical-alignment: center; }
                                    ComboBox {
                                        model: ["Windows", "macOS", "Linux", "Android"];
                                        current-index <=> root.platform-index;
                                        selected => { root.search-changed(); }
                                    }
                                    LineEdit {
                                        placeholder-text: "Search apps…";
                                        text <=> root.query;
                                        edited => { root.search-changed(); }
                                    }
                                    Text { text: results.length + " apps"; vertical-alignment: center; }
                                }
                                ListView {
                                    for e in results: GroupBox {
                                        title: e.verified ? e.name + "  ✔" : e.name;
                                        HorizontalBox {
                                            VerticalLayout {
                                                horizontal-stretch: 1;
                                                Text { text: e.author; color: #888; }
                                                Text { text: e.description; wrap: word-wrap; }
                                                Text { text: e.categories; color: #888; font-size: 11px; }
                                            }
                                            Button {
                                                text: e.tracked ? "Added" : "Add";
                                                enabled: !e.tracked;
                                                clicked => { root.add-entry(e.key); }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if detail.visible: VerticalBox {
                    width: 340px;
                    HorizontalBox {
                        Text { text: detail.name; font-size: 20px; font-weight: 700; }
                        Button { text: "✕"; clicked => { root.close-detail(); } }
                    }
                    Text { text: "by " + detail.author; color: #888; }
                    Text { text: detail.url; color: #1fa19a; }
                    Text { text: "Platform: " + detail.platform; }
                    Text { text: "Installed: " + (detail.installed == "" ? "not installed" : detail.installed); }
                    Text { text: "Latest: " + detail.latest; }
                    Text { text: "Released: " + detail.released; }
                    Text { text: "Download: " + detail.asset; wrap: word-wrap; }
                    HorizontalBox {
                        if detail.can-download: Button { text: "Download"; clicked => { root.download(-1); } }
                        Button { text: "Check"; clicked => { root.check(-1); } }
                        Button { text: "Remove"; clicked => { root.remove(-1); } }
                    }
                    Text { text: "Changelog"; font-weight: 600; }
                    ScrollView {
                        Text { text: detail.changelog; wrap: word-wrap; }
                    }
                }
            }
            HorizontalBox {
                height: 32px;
                if busy: Spinner { indeterminate: true; width: 20px; }
                Text { text: status; vertical-alignment: center; }
            }
        }
    }
}

const PLATFORMS: [Os; 4] = [Os::Windows, Os::Macos, Os::Linux, Os::Android];

fn os_label(os: Os) -> &'static str {
    match os {
        Os::Windows => "Windows",
        Os::Macos => "macOS",
        Os::Linux => "Linux",
        Os::Android => "Android",
    }
}

fn app_row(i: usize, a: &App) -> AppRow {
    AppRow {
        key: i as i32,
        name: a.name.clone().into(),
        author: a.author.clone().into(),
        platform: os_label(a.platform).into(),
        installed: a.installed_version.clone().unwrap_or_default().into(),
        latest: a.latest_version.clone().into(),
        update: has_update(a),
        can_download: a.latest_asset.is_some(),
    }
}

fn detail_of(a: Option<&App>) -> Detail {
    let Some(a) = a else { return Detail::default() };
    Detail {
        visible: true,
        name: a.name.clone().into(),
        author: a.author.clone().into(),
        url: a.url.clone().into(),
        platform: os_label(a.platform).into(),
        installed: a.installed_version.clone().unwrap_or_default().into(),
        latest: a.latest_version.clone().into(),
        released: a.release_date.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default().into(),
        asset: match (&a.latest_asset, &a.latest_asset_info) {
            (Some(x), Some(i)) => format!("{} ({:?}, {:?})", x.name, i.kind, i.arch),
            _ => "no file for this platform".into(),
        }
        .into(),
        changelog: a.changelog.clone().unwrap_or_default().into(),
        can_download: a.latest_asset.is_some(),
    }
}

struct State {
    backend: Backend,
    selected: Option<(String, Os)>,
    results: Vec<discoverium_core::catalog::CatalogEntry>,
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let backend = Backend::new(Store::default_path());
    if let Ok(list) = discoverium_platform::installed::list() {
        backend.update_apps(|apps| {
            discoverium_platform::installed::apply_detected(apps, &list);
        });
    }
    let platform = backend.target().os;
    ui.set_platform_index(PLATFORMS.iter().position(|p| *p == platform).unwrap_or(0) as i32);
    let state = Rc::new(std::cell::RefCell::new(State {
        backend: backend.clone(),
        selected: None,
        results: vec![],
    }));

    let apps_model = Rc::new(VecModel::<AppRow>::default());
    let results_model = Rc::new(VecModel::<EntryRow>::default());
    ui.set_apps(ModelRc::from(apps_model.clone()));
    ui.set_results(ModelRc::from(results_model.clone()));

    // Rebuild models from the backend snapshot.
    let refresh = {
        let ui = ui.as_weak();
        let state = state.clone();
        let apps_model = apps_model.clone();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let st = state.borrow();
            let snap = st.backend.snapshot();
            apps_model.set_vec(snap.apps.iter().enumerate().map(|(i, a)| app_row(i, a)).collect::<Vec<_>>());
            let sel = st
                .selected
                .as_ref()
                .and_then(|(u, o)| snap.apps.iter().find(|a| &a.url == u && a.platform == *o));
            ui.set_detail(detail_of(sel));
            ui.set_status(snap.status.into());
            ui.set_busy(snap.busy > 0);
        }
    };
    let refresh = Rc::new(refresh);

    let do_search = {
        let ui = ui.as_weak();
        let state = state.clone();
        let results_model = results_model.clone();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let os = PLATFORMS[ui.get_platform_index().clamp(0, 3) as usize];
            let mut st = state.borrow_mut();
            st.results = st.backend.search(os, &ui.get_query());
            let rows: Vec<EntryRow> = st
                .results
                .iter()
                .enumerate()
                .map(|(i, e)| EntryRow {
                    key: i as i32,
                    name: e.name.clone().into(),
                    author: e.author.clone().unwrap_or_default().into(),
                    description: e.description.clone().into(),
                    categories: e.categories.join(", ").into(),
                    verified: e.verified,
                    tracked: st.backend.is_tracked(e, os),
                })
                .collect();
            results_model.set_vec(rows);
        }
    };
    let do_search = Rc::new(do_search);
    do_search();
    refresh();

    // Backend changes arrive on a worker thread; hop to the UI thread.
    {
        let weak = ui.as_weak();
        backend.set_on_change(move || {
            let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_search_changed_internal());
        });
    }

    let key_of = {
        let state = state.clone();
        move |k: i32| -> Option<(String, Os)> {
            let st = state.borrow();
            if k < 0 {
                return st.selected.clone();
            }
            st.backend.snapshot().apps.get(k as usize).map(|a| (a.url.clone(), a.platform))
        }
    };
    let key_of = Rc::new(key_of);

    {
        let r = refresh.clone();
        let s = do_search.clone();
        ui.on_search_changed(move || {
            s();
            r();
        });
    }
    {
        let b = backend.clone();
        ui.on_check_all(move || b.check(None));
    }
    {
        let b = backend.clone();
        let k = key_of.clone();
        ui.on_check(move |i| {
            if let Some(key) = k(i) {
                b.check(Some(key));
            }
        });
    }
    {
        let b = backend.clone();
        let k = key_of.clone();
        ui.on_download(move |i| {
            if let Some((u, o)) = k(i) {
                b.download(&u, o);
            }
        });
    }
    {
        let b = backend.clone();
        let k = key_of.clone();
        let st = state.clone();
        let r = refresh.clone();
        ui.on_remove(move |i| {
            if let Some((u, o)) = k(i) {
                b.remove(&u, o);
                st.borrow_mut().selected = None;
                r();
            }
        });
    }
    {
        let k = key_of.clone();
        let st = state.clone();
        let r = refresh.clone();
        ui.on_select(move |i| {
            st.borrow_mut().selected = k(i);
            r();
        });
    }
    {
        let st = state.clone();
        let r = refresh.clone();
        ui.on_close_detail(move || {
            st.borrow_mut().selected = None;
            r();
        });
    }
    {
        let st = state.clone();
        let weak = ui.as_weak();
        let s = do_search.clone();
        ui.on_add_entry(move |i| {
            let Some(ui) = weak.upgrade() else { return };
            let os = PLATFORMS[ui.get_platform_index().clamp(0, 3) as usize];
            let entry = st.borrow().results.get(i as usize).cloned();
            if let Some(e) = entry {
                st.borrow().backend.add_entry(&e, os);
            }
            s();
        });
    }
    {
        let b = backend.clone();
        let weak = ui.as_weak();
        ui.on_add_url_clicked(move || {
            let Some(ui) = weak.upgrade() else { return };
            let url = ui.get_add_url().trim().to_string();
            if !url.is_empty() {
                let os = PLATFORMS[ui.get_platform_index().clamp(0, 3) as usize];
                b.add_url(&url, os);
                ui.set_add_url(SharedString::default());
            }
        });
    }

    // Tray (Windows/macOS): poll menu clicks on a UI timer.
    let tray = discoverium_tray::create("Discoverium");
    let _timer = slint::Timer::default();
    if let Some(tray) = tray {
        let b = backend.clone();
        let weak = ui.as_weak();
        _timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(300), move || {
            for action in tray.poll() {
                match action {
                    discoverium_tray::TrayAction::Open => {
                        if let Some(ui) = weak.upgrade() {
                            let _ = ui.show();
                        }
                    }
                    discoverium_tray::TrayAction::Check => b.check(None),
                    discoverium_tray::TrayAction::Quit => {
                        let _ = slint::quit_event_loop();
                    }
                }
            }
        });
    }

    let _ = apps_model.row_count();
    ui.run()
}

/// Lets the worker-thread hop reuse the search-changed path to refresh.
trait InvokeRefresh {
    fn invoke_search_changed_internal(&self);
}

impl InvokeRefresh for MainWindow {
    fn invoke_search_changed_internal(&self) {
        self.invoke_search_changed();
    }
}
