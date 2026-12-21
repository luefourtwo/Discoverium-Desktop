//! Discoverium Desktop: Slint front-end prototype.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use discoverium_core::installed::SuggestionOrigin;
use discoverium_core::model::App;
use discoverium_core::service::{has_update, Backend, InstalledRow, Snapshot, Store};
use discoverium_core::target::Os;
use slint::{Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};

slint::slint! {
    #[edition = "1.19"]
    import { Button, CheckBox, LineEdit, ComboBox, ListView, TabWidget, HorizontalBox, VerticalBox, GroupBox, ScrollView, Spinner, Palette } from "std-widgets.slint";

    export struct AppRow {
        key: int,
        name: string,
        author: string,
        platform: string,
        installed: string,
        latest: string,
        update: bool,
        can-download: bool,
        icon: image,
        has-icon: bool,
        initial: string,
    }

    export struct EntryRow {
        key: int,
        name: string,
        author: string,
        description: string,
        categories: string,
        verified: bool,
        tracked: bool,
        icon: image,
        has-icon: bool,
        initial: string,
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
        icon: image,
        has-icon: bool,
        initial: string,
    }

    struct LinkedRepo {
        url: string,
        picked: bool,
    }

    struct CandidateRepo {
        url: string,
        metadata: string,
        description: string,
        likely-official: bool,
        tracked: bool,
    }

    export struct ProgramRow {
        key: string,
        name: string,
        publisher: string,
        version: string,
        searched: bool,
        tracked: [LinkedRepo],
        candidates: [CandidateRepo],
        best-url: string,
        best-origin: string,
        can-track-official: bool,
        icon: image,
        has-icon: bool,
        initial: string,
    }

    component ProgramIcon inherits Rectangle {
        in property <length> size: 32px;
        in property <image> icon;
        in property <bool> has-icon;
        in property <string> initial;
        width: size;
        height: size;
        border-radius: size / 5;
        background: has-icon ? transparent : #202a2b;
        clip: true;

        if has-icon: Image { source: root.icon; width: root.width; height: root.height; image-fit: contain; }
        if !has-icon: Text {
            text: root.initial;
            color: #1fa19a;
            font-size: root.size / 2;
            font-weight: 700;
            horizontal-alignment: center;
            vertical-alignment: center;
            width: root.width;
            height: root.height;
        }
    }

    export component MainWindow inherits Window {
        title: "Discoverium (Slint)";
        preferred-width: 1100px;
        preferred-height: 720px;

        in property <[AppRow]> apps;
        in property <[EntryRow]> results;
        in property <[ProgramRow]> programs;
        in property <Detail> detail;
        in property <string> status;
        in property <bool> busy;
        in-out property <int> platform-index;
        in-out property <string> query;
        in-out property <string> add-url;
        in-out property <string> installed-query;
        in-out property <bool> only-with-repo;
        in property <string> find-all-label: "Find repos for all";
        private property <string> candidates-for;
        private property <string> other-repo-for;
        private property <string> other-repo-url;
        private property <length> program-width: 190px;
        private property <length> version-width: 90px;
        private property <length> actions-width: 146px;

        callback check-all();
        callback check(int);
        callback download(int);
        callback remove(int);
        callback select(int);
        callback close-detail();
        callback add-entry(int);
        callback add-url-clicked();
        callback search-changed();
        callback installed-filter-changed();
        callback rescan();
        callback find-all();
        callback find-repo(string);
        callback link-repo(string, string) -> bool;
        callback remove-repo(string);

        function track-repo(key: string, url: string) {
            if root.link-repo(key, url) {
                root.other-repo-for = "";
                root.other-repo-url = "";
            }
        }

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
                                            HorizontalLayout {
                                                spacing: 8px;
                                                ProgramIcon { icon: app.icon; has-icon: app.has-icon; initial: app.initial; }
                                                VerticalLayout {
                                                    Text { text: app.name; font-weight: 600; overflow: elide; }
                                                    Text { text: app.author; color: #888; overflow: elide; }
                                                }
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
                                            ProgramIcon { size: 48px; icon: e.icon; has-icon: e.has-icon; initial: e.initial; }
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
                        Tab {
                            title: "Installed";
                            VerticalBox {
                                HorizontalBox {
                                    Button { text: "Rescan"; clicked => { root.rescan(); } }
                                    Button { text: root.find-all-label; clicked => { root.find-all(); } }
                                    LineEdit {
                                        placeholder-text: "Filter installed programs…";
                                        text <=> root.installed-query;
                                        edited => { root.installed-filter-changed(); }
                                    }
                                    CheckBox {
                                        text: "With a repo";
                                        checked <=> root.only-with-repo;
                                        toggled => { root.installed-filter-changed(); }
                                    }
                                    Text { text: programs.length + " programs"; vertical-alignment: center; }
                                }
                                if programs.length == 0: Text { text: "No installed programs found."; color: #888; }
                                HorizontalLayout {
                                    padding: 8px;
                                    spacing: 12px;
                                    Text { text: "Program"; width: root.program-width; font-weight: 600; }
                                    Text { text: "Version"; width: root.version-width; font-weight: 600; }
                                    Text { text: "Repos"; horizontal-stretch: 1; font-weight: 600; }
                                    Rectangle { width: root.actions-width; }
                                }
                                ListView {
                                    for p in programs: VerticalLayout {
                                        HorizontalLayout {
                                            padding: 8px;
                                            spacing: 12px;
                                            HorizontalLayout {
                                                width: root.program-width;
                                                spacing: 8px;
                                                ProgramIcon {
                                                    icon: p.icon;
                                                    has-icon: p.has-icon;
                                                    initial: p.initial;
                                                    cross-axis-self-alignment: start;
                                                }
                                                VerticalLayout {
                                                    alignment: start;
                                                    Text { text: p.name; font-weight: 600; wrap: word-wrap; }
                                                    if p.publisher != "": Text { text: p.publisher; color: #888; font-size: 12px; wrap: word-wrap; }
                                                }
                                            }
                                            Text { text: p.version; width: root.version-width; wrap: char-wrap; }
                                            VerticalLayout {
                                                horizontal-stretch: 1;
                                                alignment: start;
                                                spacing: 6px;

                                                for t in p.tracked: HorizontalLayout {
                                                    spacing: 6px;
                                                    VerticalLayout {
                                                        Text { text: t.picked ? "Linked" : "Matched by name"; color: #1fa19a; font-size: 12px; }
                                                        Text { text: t.url; font-size: 12px; wrap: char-wrap; }
                                                    }
                                                    Button { text: "Remove"; clicked => { root.remove-repo(t.url); } }
                                                }
                                                if p.tracked.length == 0: VerticalLayout {
                                                    if p.best-url != "": Text { text: p.best-url; font-size: 12px; wrap: char-wrap; }
                                                    Text {
                                                        text: p.best-url != "" ? p.best-origin : (p.searched ? "No repo found online" : "No repo found");
                                                        color: #888;
                                                        font-size: 12px;
                                                        wrap: word-wrap;
                                                    }
                                                }
                                                if root.candidates-for == p.key: VerticalLayout {
                                                    spacing: 6px;
                                                    if p.candidates.length == 0: Text { text: "No candidates"; color: #888; font-size: 12px; }
                                                    for c in p.candidates: HorizontalLayout {
                                                        spacing: 6px;
                                                        VerticalLayout {
                                                            spacing: 2px;
                                                            Text { text: c.url; font-size: 12px; wrap: char-wrap; }
                                                            if c.likely-official: HorizontalLayout {
                                                                alignment: start;
                                                                Rectangle {
                                                                    background: #202a2b;
                                                                    border-radius: 4px;
                                                                    width: official.preferred-width + 10px;
                                                                    height: official.preferred-height + 4px;
                                                                    official := Text { text: "likely official"; color: #1fa19a; font-size: 11px; }
                                                                }
                                                            }
                                                            Text { text: c.metadata; color: #888; font-size: 12px; wrap: word-wrap; }
                                                            if c.description != "": Text { text: c.description; color: #888; font-size: 12px; wrap: word-wrap; }
                                                        }
                                                        if !c.tracked: Button { text: "Track"; clicked => { root.track-repo(p.key, c.url); } }
                                                    }
                                                }
                                                if root.other-repo-for == p.key: HorizontalLayout {
                                                    spacing: 6px;
                                                    LineEdit {
                                                        min-width: 80px;
                                                        placeholder-text: "https://github.com/owner/repo";
                                                        text <=> root.other-repo-url;
                                                        accepted => { root.track-repo(p.key, root.other-repo-url); }
                                                    }
                                                    Button {
                                                        text: "Link";
                                                        primary: true;
                                                        enabled: root.other-repo-url != "";
                                                        clicked => { root.track-repo(p.key, root.other-repo-url); }
                                                    }
                                                    Button { text: "Cancel"; clicked => { root.other-repo-for = ""; root.other-repo-url = ""; } }
                                                }
                                            }
                                            VerticalLayout {
                                                width: root.actions-width;
                                                alignment: start;
                                                spacing: 4px;
                                                if p.can-track-official: Button {
                                                    text: "Track official repo";
                                                    primary: true;
                                                    clicked => { root.track-repo(p.key, p.best-url); }
                                                }
                                                Button {
                                                    text: p.searched ? "Find again" : "Find repo";
                                                    clicked => { root.candidates-for = p.key; root.find-repo(p.key); }
                                                }
                                                if p.candidates.length > 0 || root.candidates-for == p.key: Button {
                                                    text: root.candidates-for == p.key ? "Hide" : "Candidates (" + p.candidates.length + ")";
                                                    clicked => { root.candidates-for = root.candidates-for == p.key ? "" : p.key; }
                                                }
                                                Button {
                                                    text: p.tracked.length > 0 ? "Add another repo" : "Use another repo";
                                                    clicked => { root.other-repo-url = ""; root.other-repo-for = p.key; }
                                                }
                                            }
                                        }
                                        Rectangle { height: 1px; background: #8884; }
                                    }
                                }
                            }
                        }
                    }
                }
                if detail.visible: VerticalBox {
                    width: 340px;
                    HorizontalBox {
                        ProgramIcon { size: 64px; icon: detail.icon; has-icon: detail.has-icon; initial: detail.initial; }
                        Text { text: detail.name; font-size: 20px; font-weight: 700; wrap: word-wrap; vertical-alignment: center; }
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

type IconCache = Rc<RefCell<HashMap<String, Image>>>;

fn load_icon(backend: &Backend, cache: &IconCache, url: &str) -> Option<Image> {
    if let Some(image) = cache.borrow().get(url) {
        return Some(image.clone());
    }
    let icon = backend.icon(url)?;
    let image = Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &icon.rgba, icon.width, icon.height,
    ));
    cache.borrow_mut().insert(url.to_owned(), image.clone());
    Some(image)
}

fn initial(name: &str) -> SharedString {
    name.trim_start().chars().next().into_iter().flat_map(char::to_uppercase).collect::<String>().into()
}

fn app_row(i: usize, a: &App, icon: Option<Image>) -> AppRow {
    AppRow {
        key: i as i32,
        name: a.name.clone().into(),
        author: a.author.clone().into(),
        platform: os_label(a.platform).into(),
        installed: a.installed_version.clone().unwrap_or_default().into(),
        latest: a.latest_version.clone().into(),
        update: has_update(a),
        can_download: a.latest_asset.is_some(),
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
        initial: initial(&a.name),
    }
}

fn detail_of(a: Option<&App>, icon: Option<Image>) -> Detail {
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
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
        initial: initial(&a.name),
    }
}

fn origin_label(origin: SuggestionOrigin) -> &'static str {
    match origin {
        SuggestionOrigin::Installer => "from the installer's links",
        SuggestionOrigin::Catalog => "from the catalog",
        SuggestionOrigin::Homepage => "linked from its homepage",
        SuggestionOrigin::Search => "GitHub search",
    }
}

fn program_row(row: InstalledRow, icon: Option<Image>) -> ProgramRow {
    let is_tracked = |url: &str| {
        let url = url.trim_end_matches('/');
        row.tracked.iter().any(|t| t.url.trim_end_matches('/').eq_ignore_ascii_case(url))
    };
    let candidates = row
        .suggestions
        .into_iter()
        .map(|s| {
            let origin = origin_label(s.origin);
            let metadata = s.stars.map_or_else(|| origin.to_owned(), |stars| format!("{origin} · ★ {stars}"));
            CandidateRepo {
                tracked: is_tracked(&s.url),
                url: s.url.into(),
                metadata: metadata.into(),
                description: s.description.unwrap_or_default().into(),
                likely_official: s.likely_official,
            }
        })
        .collect::<Vec<_>>();
    let can_track_official = row.suggestion.as_ref().is_some_and(|s| s.likely_official && !is_tracked(&s.url));
    let (best_url, best_origin) = row.suggestion.map_or_else(
        || (SharedString::default(), SharedString::default()),
        |s| (s.url.into(), origin_label(s.origin).into()),
    );
    let tracked = row
        .tracked
        .into_iter()
        .map(|t| LinkedRepo { url: t.url.into(), picked: t.picked })
        .collect::<Vec<_>>();
    ProgramRow {
        key: row.program.key.into(),
        initial: initial(&row.program.name),
        name: row.program.name.into(),
        publisher: row.program.publisher.unwrap_or_default().into(),
        version: row.program.version.unwrap_or_else(|| "—".into()).into(),
        searched: row.searched,
        tracked: ModelRc::new(VecModel::from(tracked)),
        candidates: ModelRc::new(VecModel::from(candidates)),
        best_url,
        best_origin,
        can_track_official,
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
    }
}

#[derive(Default)]
struct InstalledList {
    model: Rc<VecModel<ProgramRow>>,
    source: Option<Snapshot>,
    query: SharedString,
    only_with_repo: bool,
    missing_icons: Vec<(usize, String)>,
}

impl InstalledList {
    fn refresh(&mut self, ui: &MainWindow, backend: &Backend, icons: &IconCache, snap: &Snapshot) {
        let query = ui.get_installed_query();
        let only_with_repo = ui.get_only_with_repo();
        // Reuse repo matches across icon, progress, and status notifications.
        if self.query == query
            && self.only_with_repo == only_with_repo
            && self.source.as_ref().is_some_and(|prev| {
                prev.installed == snap.installed && prev.found == snap.found && prev.apps == snap.apps
            })
        {
            self.missing_icons.retain(|(i, url)| {
                let Some(icon) = load_icon(backend, icons, url) else { return true };
                if let Some(mut row) = self.model.row_data(*i) {
                    row.icon = icon;
                    row.has_icon = true;
                    self.model.set_row_data(*i, row);
                }
                false
            });
            return;
        }

        self.missing_icons.clear();
        let rows = backend
            .installed_rows(&query)
            .into_iter()
            .filter(|p| !only_with_repo || !p.suggestions.is_empty() || !p.tracked.is_empty())
            .enumerate()
            .map(|(i, row)| {
                let repo = row.tracked_url.as_deref().or_else(|| row.suggestion.as_ref().map(|s| s.url.as_str()));
                let url = repo.and_then(|url| backend.repo_icon_url(url));
                let icon = url.as_deref().and_then(|url| load_icon(backend, icons, url));
                if let Some(url) = url.filter(|_| icon.is_none()) {
                    self.missing_icons.push((i, url));
                }
                program_row(row, icon)
            })
            .collect::<Vec<_>>();
        self.update_rows(rows);
        self.source = Some(snap.clone());
        self.query = query;
        self.only_with_repo = only_with_repo;
    }

    fn update_rows(&self, rows: Vec<ProgramRow>) {
        if self.model.row_count() != rows.len() || self.model.iter().zip(&rows).any(|(old, row)| old.key != row.key) {
            self.model.set_vec(rows);
            return;
        }

        // Keep the active row and its editor in place when discovery updates a repo.
        for (i, mut row) in rows.into_iter().enumerate() {
            let Some(old) = self.model.row_data(i) else { continue };
            if old.tracked.iter().eq(row.tracked.iter()) {
                row.tracked = old.tracked.clone();
            }
            if old.candidates.iter().eq(row.candidates.iter()) {
                row.candidates = old.candidates.clone();
            }
            if old != row {
                self.model.set_row_data(i, row);
            }
        }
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
    backend.set_installed_provider(discoverium_platform::installed::provider());
    let platform = backend.target().os;
    ui.set_platform_index(PLATFORMS.iter().position(|p| *p == platform).unwrap_or(0) as i32);
    let state = Rc::new(RefCell::new(State {
        backend: backend.clone(),
        selected: None,
        results: vec![],
    }));

    let apps_model = Rc::new(VecModel::<AppRow>::default());
    let results_model = Rc::new(VecModel::<EntryRow>::default());
    let installed = Rc::new(RefCell::new(InstalledList::default()));
    let icons = IconCache::default();
    ui.set_apps(ModelRc::from(apps_model.clone()));
    ui.set_results(ModelRc::from(results_model.clone()));
    ui.set_programs(ModelRc::from(installed.borrow().model.clone()));

    // Rebuild models from the backend snapshot.
    let refresh = {
        let ui = ui.as_weak();
        let state = state.clone();
        let apps_model = apps_model.clone();
        let installed = installed.clone();
        let icons = icons.clone();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let st = state.borrow();
            let snap = st.backend.snapshot();
            let repo_icon = |url: &str| {
                st.backend.repo_icon_url(url).and_then(|url| load_icon(&st.backend, &icons, &url))
            };
            let rows = snap.apps.iter().enumerate().map(|(i, a)| app_row(i, a, repo_icon(&a.url))).collect::<Vec<_>>();
            apps_model.set_vec(rows);
            let sel = st
                .selected
                .as_ref()
                .and_then(|(u, o)| snap.apps.iter().find(|a| &a.url == u && a.platform == *o));
            ui.set_detail(detail_of(sel, sel.and_then(|a| repo_icon(&a.url))));
            ui.set_status(snap.status.as_str().into());
            ui.set_busy(snap.busy > 0);
            ui.set_find_all_label(snap.finding.map_or_else(
                || "Find repos for all".into(),
                |(done, total)| format!("Stop finding ({done}/{total})").into(),
            ));
            installed.borrow_mut().refresh(&ui, &st.backend, &icons, &snap);
        }
    };
    let refresh = Rc::new(refresh);

    let do_search = {
        let ui = ui.as_weak();
        let state = state.clone();
        let results_model = results_model.clone();
        let icons = icons.clone();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let os = PLATFORMS[ui.get_platform_index().clamp(0, 3) as usize];
            let mut st = state.borrow_mut();
            st.results = st.backend.search(os, &ui.get_query());
            let rows: Vec<EntryRow> = st
                .results
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    let icon = st.backend.entry_icon_url(e).and_then(|url| load_icon(&st.backend, &icons, &url));
                    EntryRow {
                        key: i as i32,
                        name: e.name.clone().into(),
                        author: e.author.clone().unwrap_or_default().into(),
                        description: e.description.clone().into(),
                        categories: e.categories.join(", ").into(),
                        verified: e.verified,
                        tracked: st.backend.is_tracked(e, os),
                        has_icon: icon.is_some(),
                        icon: icon.unwrap_or_default(),
                        initial: initial(&e.name),
                    }
                })
                .collect();
            results_model.set_vec(rows);
        }
    };
    let do_search = Rc::new(do_search);
    // Backend changes arrive on a worker thread; hop to the UI thread.
    {
        let weak = ui.as_weak();
        backend.set_on_change(move || {
            let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_search_changed_internal());
        });
    }
    do_search();
    refresh();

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
        let weak = ui.as_weak();
        let b = backend.clone();
        ui.on_installed_filter_changed(move || {
            if let Some(ui) = weak.upgrade() {
                installed.borrow_mut().refresh(&ui, &b, &icons, &b.snapshot());
            }
        });
    }
    {
        let b = backend.clone();
        ui.on_rescan(move || b.refresh_installed());
    }
    {
        let b = backend.clone();
        ui.on_find_all(move || {
            if b.snapshot().finding.is_some() {
                b.stop_finding();
            } else {
                b.find_repos_all();
            }
        });
    }
    {
        let b = backend.clone();
        ui.on_find_repo(move |key| b.find_repos(&key));
    }
    {
        let b = backend.clone();
        ui.on_link_repo(move |key, url| {
            let url = url.trim();
            if url.is_empty() {
                return false;
            }
            b.link_installed(&key, url);
            true
        });
    }
    {
        let b = backend.clone();
        ui.on_remove_repo(move |url| b.remove(&url, Os::current()));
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
