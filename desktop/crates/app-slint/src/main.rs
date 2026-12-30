//! Discoverium Desktop's Slint front end.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use discoverium_core::catalog::CatalogEntry;
use discoverium_core::model::App;
use discoverium_core::service::{
    entry_tags, has_update, Backend, InstalledRow, ManualProgram, Snapshot, Store, TagTarget,
};
use discoverium_core::tags::{normalize, Group, TagFilter, TagSet};
use discoverium_core::target::Os;
use discoverium_platform::files;
use slint::{
    ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};

mod detail;
mod misc;
mod filters;
mod settings;
mod shots;
mod ui;

use discoverium_core::{health, view};
use ui::*;

const PLATFORMS: [Os; 4] = [Os::Windows, Os::Macos, Os::Linux, Os::Android];

fn search_platform(ui: &MainWindow) -> Os {
    PLATFORMS[ui.get_platform_index().clamp(0, 3) as usize]
}

type AppId = (String, Os);
type IconCache = Rc<RefCell<HashMap<String, Image>>>;

fn app_id(app: &App) -> AppId {
    (app.url.clone(), app.platform)
}

fn set_selected<K: Eq + std::hash::Hash>(selection: &mut HashSet<K>, key: K, selected: bool) {
    if selected {
        selection.insert(key);
    } else {
        selection.remove(&key);
    }
}

fn update_rows<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    if model.row_count() != rows.len() {
        model.set_vec(rows);
        return;
    }
    for (i, row) in rows.into_iter().enumerate() {
        if model.row_data(i).as_ref() != Some(&row) {
            model.set_row_data(i, row);
        }
    }
}

fn load_icon(backend: &Backend, cache: &IconCache, url: &str) -> Option<Image> {
    if let Some(image) = cache.borrow().get(url) {
        return Some(image.clone());
    }
    let icon = backend.icon(url)?;
    let image = Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &icon.rgba,
        icon.width,
        icon.height,
    ));
    cache.borrow_mut().insert(url.to_owned(), image.clone());
    Some(image)
}

fn initial(name: &str) -> SharedString {
    name.trim_start()
        .chars()
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .collect::<String>()
        .into()
}

fn tag_chips(tags: &TagSet) -> ModelRc<TagChip> {
    ModelRc::new(VecModel::from(
        tags.tags
            .iter()
            .map(|tag| TagChip {
                name: tag.as_str().into(),
                guessed: tags.is_auto(tag),
            })
            .collect::<Vec<_>>(),
    ))
}

fn apply_tag_action(backend: &Backend, targets: &[TagTarget], action: TagAction, tag: &str) {
    if targets.is_empty() || (action != TagAction::Guess && normalize(tag).is_none()) {
        return;
    }
    match action {
        TagAction::Add => {
            backend.add_tag(targets, tag);
        }
        TagAction::Remove => {
            backend.remove_tag(targets, tag);
        }
        TagAction::Guess => backend.guess_tags(targets),
    }
}

fn app_target((url, os): AppId) -> TagTarget {
    TagTarget::App { url, os }
}

fn app_row(
    i: usize,
    a: &App,
    selected: bool,
    tags: ModelRc<TagChip>,
    icon: Option<Image>,
) -> AppRow {
    AppRow {
        key: i as i32,
        identity: format!("{}:{}", view::os_label(a.platform), a.url).into(),
        tags,
        selected,
        // A custom name or author (appName / appAuthor) is shown instead.
        name: a.setting_str("appName").map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&a.name).into(),
        author: a.setting_str("appAuthor").map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&a.author).into(),
        group: SharedString::default(),
        platform: view::os_label(a.platform).into(),
        installed: a.installed_version.clone().unwrap_or_default().into(),
        latest: a.latest_version.clone().into(),
        update: has_update(a),
        held: a.held,
        health_tip: SharedString::default(),
        check_failure: a
            .last_check_error
            .as_deref()
            .unwrap_or(if a.consecutive_failed_checks > 0 {
                "Update check failed"
            } else {
                ""
            })
            .into(),
        current: !a.latest_version.is_empty()
            && a.installed_version.as_deref().is_some_and(|installed| {
                discoverium_core::service::same_release(installed, &a.latest_version)
            }),
        focused: false,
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
        // The same custom name and author as the list row.
        name: a.setting_str("appName").map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&a.name).into(),
        author: a.setting_str("appAuthor").map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&a.author).into(),
        url: a.url.clone().into(),
        platform: view::os_label(a.platform).into(),
        installed: a.installed_version.clone().unwrap_or_default().into(),
        latest: a.latest_version.clone().into(),
        released: a
            .release_date
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default()
            .into(),
        asset: view::asset_text(a).into(),
        changelog: a.changelog.clone().unwrap_or_default().into(),
        can_download: a.latest_asset.is_some(),
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
        initial: initial(&a.name),
    }
}

fn program_row(row: InstalledRow, selected: bool, icon: Option<Image>) -> ProgramRow {
    let is_tracked = |url: &str| row.tracked.iter().any(|t| view::same_repo(&t.url, url));
    let candidates = row
        .suggestions
        .into_iter()
        .map(|s| {
            let origin = view::origin_text(s.origin);
            let metadata = s.stars.map_or_else(
                || origin.to_owned(),
                |stars| format!("{origin} · ★ {stars}"),
            );
            CandidateRepo {
                tracked: is_tracked(&s.url),
                url: s.url.into(),
                metadata: metadata.into(),
                description: s.description.unwrap_or_default().into(),
                likely_official: s.likely_official,
            }
        })
        .collect::<Vec<_>>();
    let can_track_official = row
        .suggestion
        .as_ref()
        .is_some_and(|s| s.likely_official && !is_tracked(&s.url));
    let (best_url, best_origin) = row.suggestion.map_or_else(
        || (SharedString::default(), SharedString::default()),
        |s| (s.url.into(), view::origin_text(s.origin).into()),
    );
    let tracked = row
        .tracked
        .into_iter()
        .map(|t| LinkedRepo {
            url: t.url.into(),
            picked: t.picked,
        })
        .collect::<Vec<_>>();
    ProgramRow {
        key: row.program.key.into(),
        tags: tag_chips(&row.tags),
        manual: row.manual,
        selected,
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
    selected: HashSet<String>,
    source: Option<Snapshot>,
    base: Vec<InstalledRow>,
    query: SharedString,
    picked: Vec<String>,
    filter: TagFilter,
    missing_icons: Vec<(usize, String)>,
}

impl InstalledList {
    fn refresh(
        &mut self,
        ui: &MainWindow,
        backend: &Backend,
        icons: &IconCache,
        snap: &Snapshot,
        filter: &TagFilter,
        expanded: bool,
    ) {
        let query = ui.get_installed_query();
        // Reuse repo matches across icon, progress and status notifications.
        let same_source = self.query == query
            && self.source.as_ref().is_some_and(|prev| {
                prev.installed == snap.installed
                    && prev.found == snap.found
                    && prev.apps == snap.apps
                    && prev.tags == snap.tags
                    && prev.manual == snap.manual
                    && prev.searched == snap.searched
            });
        if !same_source {
            self.base = backend.installed_rows(&query);
            self.source = Some(snap.clone());
            self.query = query.clone();
        }
        let keys = self
            .base
            .iter()
            .map(view::installed_show_keys)
            .collect::<Vec<_>>();
        let info = view::tag_counts(self.base.iter().map(|p| &p.tags.tags));
        ui.set_installed_tags(settings::model(filters::chips(&info, filter, expanded)));
        let picked = filters::show_bar(
            ui,
            snap,
            "installed",
            &view::SHOW_INSTALLED,
            self.base
                .iter()
                .zip(&keys)
                .filter(|(row, _)| filter.matches(&row.tags.tags))
                .map(|(_, k)| k.as_slice()),
            view::tag_filter_active(filter) || !query.trim().is_empty(),
        );
        if same_source && self.picked == picked && self.filter == *filter {
            self.missing_icons.retain(|(i, url)| {
                let Some(icon) = load_icon(backend, icons, url) else {
                    return true;
                };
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
        let program_keys: HashSet<&str> = snap.installed.iter().map(|p| p.key.as_str()).collect();
        self.selected
            .retain(|key| program_keys.contains(key.as_str()));
        let rows = self
            .base
            .iter()
            .zip(keys)
            .filter(|(p, keys)| filter.matches(&p.tags.tags) && view::show_passes(&picked, keys))
            .map(|(p, _)| p.clone())
            .enumerate()
            .map(|(i, row)| {
                let repo = row
                    .tracked_url
                    .as_deref()
                    .or_else(|| row.suggestion.as_ref().map(|s| s.url.as_str()));
                let url = repo.and_then(|url| backend.repo_icon_url(url));
                let icon = url
                    .as_deref()
                    .and_then(|url| load_icon(backend, icons, url));
                if let Some(url) = url.filter(|_| icon.is_none()) {
                    self.missing_icons.push((i, url));
                }
                let selected = self.selected.contains(&row.program.key);
                program_row(row, selected, icon)
            })
            .collect::<Vec<_>>();
        self.update_rows(rows);
        self.update_selection(ui);
        self.picked = picked;
        self.filter = filter.clone();
    }

    fn update_selection(&self, ui: &MainWindow) {
        for (i, mut row) in self.model.iter().enumerate() {
            let selected = self.selected.contains(row.key.as_str());
            if row.selected != selected {
                row.selected = selected;
                self.model.set_row_data(i, row);
            }
        }
        let shown = self.model.iter().filter(|r| r.selected).count();
        ui.set_programs_selected(shown as i32);
        ui.set_installed_selection(view::selection_text(shown, self.selected.len() - shown).into());
    }

    fn update_rows(&self, rows: Vec<ProgramRow>) {
        if self.model.row_count() != rows.len()
            || self
                .model
                .iter()
                .zip(&rows)
                .any(|(old, row)| old.key != row.key)
        {
            self.model.set_vec(rows);
            return;
        }

        // Keep the active row and its editor in place when discovery updates a repo.
        for (i, mut row) in rows.into_iter().enumerate() {
            let Some(old) = self.model.row_data(i) else {
                continue;
            };
            if old.tracked.iter().eq(row.tracked.iter()) {
                row.tracked = old.tracked.clone();
            }
            if old.candidates.iter().eq(row.candidates.iter()) {
                row.candidates = old.candidates.clone();
            }
            if old.tags.iter().eq(row.tags.iter()) {
                row.tags = old.tags.clone();
            }
            if old != row {
                self.model.set_row_data(i, row);
            }
        }
    }
}

struct State {
    backend: Backend,
    selected: Option<AppId>,
    app_ids: Vec<AppId>,
    selected_apps: HashSet<AppId>,
    results: Vec<CatalogEntry>,
    selected_results: HashSet<String>,
    result_platform: Os,
    library_filter: TagFilter,
    search_filter: TagFilter,
    apps_expanded: bool,
    installed_expanded: bool,
    search_expanded: bool,
}

fn main() -> Result<(), slint::PlatformError> {
    discoverium_platform::schedule::check_only_if_asked();
    // One running copy per data folder; held until the app exits.
    let headless = shots::wanted();
    let instance = if headless.is_some() { None } else { discoverium_platform::instance::single_instance_or_exit(&Store::default_path()) };
    let ui = MainWindow::new()?;
    ui.set_add_sources(settings::model(view::SOURCE_CHOICES.iter().map(|(_, l)| SharedString::from(*l)).collect()));
    ui.on_needs_source(|url| discoverium_core::sources::needs_choice(&url));
    let backend = Backend::new(Store::default_path());
    backend.set_installed_provider(discoverium_platform::installed::provider());
    backend.set_file_version_reader(files::file_version_reader());
    backend.set_launcher(files::launcher());
    backend.set_alerter(discoverium_platform::notify::alerter());
    backend.set_alert_forget(std::sync::Arc::new(discoverium_platform::notify::forget));
    backend.set_secret_store(discoverium_platform::secrets::store());
    if headless.is_none() {
        backend.start_scheduler();
    }
    if let Some(lock) = &instance {
        let weak = ui.as_weak();
        let _ = lock.listen(move || {
            let _ = weak.upgrade_in_event_loop(|ui| bring_forward(&ui));
        });
    }
    let windows_appearance = || {
        (discoverium_platform::windows_dark(), discoverium_platform::windows_transparency())
    };
    let appearance = Rc::new(std::cell::Cell::new(windows_appearance()));
    let backdrop = Rc::new(settings::Backdrop::default());
    let platform = backend.target().os;
    ui.set_platform_index(PLATFORMS.iter().position(|p| *p == platform).unwrap_or(0) as i32);
    let state = Rc::new(RefCell::new(State {
        backend: backend.clone(),
        selected: None,
        app_ids: vec![],
        selected_apps: HashSet::new(),
        results: vec![],
        selected_results: HashSet::new(),
        result_platform: platform,
        library_filter: TagFilter::default(),
        search_filter: TagFilter::default(),
        apps_expanded: false,
        installed_expanded: false,
        search_expanded: false,
    }));

    let apps_model = Rc::new(VecModel::<AppRow>::default());
    let results_model = Rc::new(VecModel::<EntryRow>::default());
    let library_tags = Rc::new(VecModel::<FilterChip>::default());
    let search_tags = Rc::new(VecModel::<FilterChip>::default());
    let groups = Rc::new(VecModel::<GroupChip>::default());
    let installed = Rc::new(RefCell::new(InstalledList::default()));
    let icons = IconCache::default();
    ui.set_apps(ModelRc::from(apps_model.clone()));
    ui.set_results(ModelRc::from(results_model.clone()));
    ui.set_programs(ModelRc::from(installed.borrow().model.clone()));
    ui.set_library_tags(ModelRc::from(library_tags.clone()));
    ui.set_search_tags(ModelRc::from(search_tags.clone()));
    ui.set_groups(ModelRc::from(groups.clone()));

    // Rebuild models from the backend snapshot.
    // Tray: only while "Keep running in the tray when closed" is on. Clicks
    // are handled right away on the UI thread, so no polling timer.
    let tray: Rc<RefCell<Option<discoverium_tray::Tray>>> = Rc::default();
    let sync_tray = {
        let tray = tray.clone();
        let weak = ui.as_weak();
        let b = backend.clone();
        move |want: bool| {
            let mut t = tray.borrow_mut();
            if want && t.is_none() {
                let (weak, b) = (weak.clone(), b.clone());
                *t = discoverium_tray::create("Discoverium", move || {
                    let (weak, b) = (weak.clone(), b.clone());
                    let _ = slint::invoke_from_event_loop(move || {
                        for action in discoverium_tray::pending() {
                            match action {
                                discoverium_tray::TrayAction::Open => {
                                    if let Some(ui) = weak.upgrade() {
                                        bring_forward(&ui);
                                    }
                                }
                                discoverium_tray::TrayAction::Check => b.check(None),
                                discoverium_tray::TrayAction::Quit => {
                                    let _ = slint::quit_event_loop();
                                }
                            }
                        }
                    });
                });
            } else if !want && t.is_some() {
                *t = None;
            }
        }
    };
    {
        // Closing quits, unless the tray setting is on: then it hides.
        let tray = tray.clone();
        ui.window().on_close_requested(move || {
            if tray.borrow().is_none() {
                let _ = slint::quit_event_loop();
            }
            slint::CloseRequestResponse::HideWindow
        });
    }
    let refresh = {
        let ui = ui.as_weak();
        let state = state.clone();
        let apps_model = apps_model.clone();
        let installed = installed.clone();
        let icons = icons.clone();
        let appearance = appearance.clone();
        let backdrop = backdrop.clone();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let mut st = state.borrow_mut();
            let mut snap = st.backend.snapshot();
            sync_tray(view::close_to_tray(&snap.ui));
            let app_groups = snap.order_apps();
            st.app_ids = snap.apps.iter().map(app_id).collect();
            let ids: HashSet<_> = st.app_ids.iter().cloned().collect();
            st.selected_apps.retain(|id| ids.contains(id));
            let repo_icon = |url: &str| {
                st.backend
                    .repo_icon_url(url)
                    .and_then(|url| load_icon(&st.backend, &icons, &url))
            };
            settings::appearance(&ui, &snap, appearance.get(), &backdrop);
            settings::refresh(&ui, &snap, &st.backend, &icons);
            misc::refresh(&ui, &snap);
            let filter = &st.library_filter;
            let reports = snap
                .apps
                .iter()
                .map(|a| health::report_now(a, &snap.ui))
                .collect::<Vec<_>>();
            let keys = snap
                .apps
                .iter()
                .zip(&reports)
                .map(|(a, r)| view::app_show_keys(a, has_update(a), r.has_issues()))
                .collect::<Vec<_>>();
            let all_tags = snap
                .apps
                .iter()
                .map(|a| snap.app_tags(a))
                .collect::<Vec<_>>();
            let picked = filters::show_bar(
                &ui,
                &snap,
                "apps",
                &view::SHOW_APPS,
                all_tags
                    .iter()
                    .zip(&keys)
                    .filter(|(t, _)| filter.matches(&t.tags))
                    .map(|(_, k)| k.as_slice()),
                view::tag_filter_active(filter),
            );
            let info = view::tag_counts(all_tags.iter().map(|t| &t.tags));
            ui.set_app_count(snap.apps.len() as i32);
            let rows = snap
                .apps
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let tags = &all_tags[i];
                    (filter.matches(&tags.tags) && view::show_passes(&picked, &keys[i]))
                        .then_some((i, a, tags))
                })
                .enumerate()
                .scan(String::new(), |last_group, (visible_index, (i, a, tags))| {
                    let selected = st.selected_apps.contains(&st.app_ids[i]);
                    let mut tags = tag_chips(tags);
                    if let Some(old) = apps_model.row_data(visible_index) {
                        if old.tags.iter().eq(tags.iter()) {
                            tags = old.tags;
                        }
                    }
                    let mut row = app_row(i, a, selected, tags, repo_icon(&a.url));
                    if *last_group != app_groups[i] {
                        row.group = app_groups[i].as_str().into();
                        *last_group = app_groups[i].clone();
                    }
                    row.focused = st.selected.as_ref() == Some(&st.app_ids[i]);
                    if reports[i].has_issues()
                        && health::global_bool(&snap.ui, health::SHOW_INDICATOR)
                    {
                        row.health_tip = format!(
                            "{}\n(click for Settings › Update health)",
                            reports[i].labels.join("\n")
                        )
                        .into();
                    }
                    Some(row)
                })
                .collect::<Vec<_>>();
            let shown = rows.iter().filter(|r| r.selected).count();
            ui.set_apps_selected(shown as i32);
            ui.set_apps_selection(
                view::selection_text(shown, st.selected_apps.len() - shown).into(),
            );
            ui.set_updates_selected(rows.iter().filter(|r| r.selected && r.update).count() as i32);
            update_rows(&apps_model, rows);
            update_rows(
                &library_tags,
                filters::chips(&info, filter, st.apps_expanded),
            );
            ui.set_library_has_tags(view::tag_filter_active(filter));
            let active_group = filters::matching_group(&snap.groups, filter);
            ui.set_group_active(active_group.is_some());
            update_rows(
                &groups,
                snap.groups
                    .iter()
                    .map(|g| GroupChip {
                        name: g.name.as_str().into(),
                        active: active_group == Some(g.name.as_str()),
                        tip: format!(
                            "{} of: {}",
                            if g.match_all { "All" } else { "Any" },
                            g.tags.iter().cloned().collect::<Vec<_>>().join(", ")
                        )
                        .into(),
                    })
                    .collect(),
            );
            let sel = st
                .selected
                .as_ref()
                .and_then(|(u, o)| snap.apps.iter().find(|a| &a.url == u && a.platform == *o));
            ui.set_detail(detail_of(sel, sel.and_then(|a| repo_icon(&a.url))));
            detail::refresh(&ui, &snap, sel);
            ui.set_status(snap.status.as_str().into());
            ui.set_busy(snap.busy > 0);
            ui.set_finding(snap.finding.is_some());
            ui.set_find_all_label(snap.finding.map_or_else(
                || "Find repos for all".into(),
                |(done, total)| format!("Stop finding ({done}/{total})").into(),
            ));
            installed.borrow_mut().refresh(
                &ui,
                &st.backend,
                &icons,
                &snap,
                filter,
                st.installed_expanded,
            );
        }
    };
    let refresh = Rc::new(refresh);

    let refresh_results = {
        let ui = ui.as_weak();
        let state = state.clone();
        let results_model = results_model.clone();
        let icons = icons.clone();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let os = search_platform(&ui);
            let mut st = state.borrow_mut();
            let snap = st.backend.snapshot();
            ui.set_result_count(st.results.len() as i32);
            let tags = st.results.iter().map(entry_tags).collect::<Vec<_>>();
            let tracked = st
                .results
                .iter()
                .map(|e| st.backend.is_tracked(e, os))
                .collect::<Vec<_>>();
            let State {
                results,
                selected_results,
                ..
            } = &mut *st;
            for (entry, _) in results
                .iter()
                .zip(&tracked)
                .filter(|(_, tracked)| **tracked)
            {
                selected_results.remove(&entry.name);
            }
            let keys = tracked
                .iter()
                .map(|&t| view::search_show_keys(t))
                .collect::<Vec<_>>();
            let info = view::tag_counts(tags.iter());
            let picked = filters::show_bar(
                &ui,
                &snap,
                "search",
                &view::SHOW_SEARCH,
                tags.iter()
                    .zip(&keys)
                    .filter(|(t, _)| st.search_filter.matches(t))
                    .map(|(_, k)| k.as_slice()),
                view::tag_filter_active(&st.search_filter),
            );
            let rows: Vec<EntryRow> = st
                .results
                .iter()
                .enumerate()
                .filter_map(|(i, e)| {
                    let tracked = tracked[i];
                    let selected = !tracked && st.selected_results.contains(&e.name);
                    if !st.search_filter.matches(&tags[i]) || !view::show_passes(&picked, &keys[i])
                    {
                        return None;
                    }
                    let icon = st
                        .backend
                        .entry_icon_url(e)
                        .and_then(|url| load_icon(&st.backend, &icons, &url));
                    Some(EntryRow {
                        key: i as i32,
                        selected,
                        name: e.name.clone().into(),
                        author: e.author.clone().unwrap_or_default().into(),
                        description: e.description.clone().into(),
                        categories: e.categories.join(", ").into(),
                        verified: e.verified,
                        tracked,
                        has_icon: icon.is_some(),
                        icon: icon.unwrap_or_default(),
                        initial: initial(&e.name),
                    })
                })
                .collect();
            let shown = rows.iter().filter(|r| r.selected).count();
            ui.set_results_selected(shown as i32);
            ui.set_search_selection(
                view::selection_text(shown, st.selected_results.len().saturating_sub(shown)).into(),
            );
            update_rows(
                &search_tags,
                filters::chips(&info, &st.search_filter, st.search_expanded),
            );
            update_rows(&results_model, rows);
        }
    };
    let refresh_results = Rc::new(refresh_results);
    let do_search = {
        let ui = ui.as_weak();
        let state = state.clone();
        let refresh_results = refresh_results.clone();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            {
                let mut st = state.borrow_mut();
                let platform = search_platform(&ui);
                if st.result_platform != platform {
                    st.result_platform = platform;
                    st.selected_results.clear();
                }
                st.results = st.backend.search(platform, &ui.get_query());
            }
            refresh_results();
        }
    };
    // Backend changes arrive on a worker thread; hop to the UI thread.
    {
        let weak = ui.as_weak();
        backend.set_on_change(move || {
            let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_backend_changed());
        });
    }
    settings::wire(&ui, &backend, &state, refresh.clone());
    misc::wire(&ui, &backend);
    do_search();
    refresh();

    let key_of = {
        let state = state.clone();
        move |k: i32| -> Option<AppId> {
            let st = state.borrow();
            if k < 0 {
                return st.selected.clone();
            }
            st.app_ids.get(k as usize).cloned()
        }
    };
    let key_of = Rc::new(key_of);

    ui.on_search_changed(do_search.clone());
    {
        let r = refresh.clone();
        let s = refresh_results.clone();
        ui.on_backend_changed(move || {
            r();
            s();
        });
    }
    ui.on_installed_filter_changed({
        let refresh = refresh.clone();
        move || refresh()
    });
    {
        let st = state.clone();
        let r = refresh.clone();
        let s = refresh_results.clone();
        let weak = ui.as_weak();
        ui.on_filter_tags(move |tab, action, tag| {
            let Some(ui) = weak.upgrade() else { return };
            let mut state = st.borrow_mut();
            let st = &mut *state;
            let snap = st.backend.snapshot();
            let info = match tab.as_str() {
                "search" => {
                    view::tag_counts(st.results.iter().map(entry_tags).collect::<Vec<_>>().iter())
                }
                "installed" => view::tag_counts(
                    st.backend
                        .installed_rows(&ui.get_installed_query())
                        .iter()
                        .map(|p| &p.tags.tags),
                ),
                _ => view::tag_counts(
                    snap.apps
                        .iter()
                        .map(|a| snap.app_tags(a))
                        .collect::<Vec<_>>()
                        .iter()
                        .map(|t| &t.tags),
                ),
            };
            if tab == "search" {
                filters::change(
                    &mut st.search_filter,
                    &info,
                    &mut st.search_expanded,
                    action,
                    &tag,
                );
            } else {
                let expanded = if tab == "installed" {
                    &mut st.installed_expanded
                } else {
                    &mut st.apps_expanded
                };
                filters::change(&mut st.library_filter, &info, expanded, action, &tag);
            }
            drop(state);
            if tab == "search" {
                s();
            } else {
                r();
            }
        });
    }
    {
        let b = backend.clone();
        ui.on_pick_show(move |tab, key| {
            let picked = view::show_picked(&b.snapshot().ui, &tab);
            let value = view::show_toggle(&picked, &key);
            let saved = if key.is_empty() || value.is_empty() {
                Default::default()
            } else {
                value.into()
            };
            b.set_ui([(format!("show_{tab}"), saved)].into());
        });
    }
    {
        let b = backend.clone();
        let st = state.clone();
        let weak = ui.as_weak();
        ui.on_clear_filters(move |tab| {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            if tab == "search" {
                st.search_filter = TagFilter::default();
            } else {
                st.library_filter = TagFilter::default();
                if tab == "installed" {
                    ui.set_installed_query("".into());
                }
            }
            drop(st);
            b.set_ui([(format!("show_{tab}"), Default::default())].into());
        });
    }
    {
        let st = state.clone();
        let r = refresh.clone();
        ui.on_activate_group(move |name| {
            let mut st = st.borrow_mut();
            let groups = st.backend.snapshot().groups;
            if filters::matching_group(&groups, &st.library_filter) == Some(name.as_str()) {
                st.library_filter = TagFilter::default();
            } else if let Some(g) = groups.into_iter().find(|g| g.name == name.as_str()) {
                st.library_filter = TagFilter {
                    tags: g.tags,
                    match_all: g.match_all,
                    untagged: g.untagged,
                };
            }
            drop(st);
            r();
        });
    }
    {
        let st = state.clone();
        ui.on_save_group(move |name| {
            let name = name.trim();
            let st = st.borrow();
            if name.is_empty() || !view::tag_filter_active(&st.library_filter) {
                return false;
            }
            st.backend.save_group(Group {
                name: name.to_owned(),
                tags: st.library_filter.tags.clone(),
                match_all: st.library_filter.match_all,
                untagged: st.library_filter.untagged,
            });
            true
        });
    }
    {
        let b = backend.clone();
        ui.on_rename_group(move |old, name| {
            let name = name.trim();
            if name.is_empty() {
                return false;
            }
            b.rename_group(&old, name);
            let groups = b.snapshot().groups;
            groups.iter().any(|g| g.name == name)
                && (name == old.as_str() || !groups.iter().any(|g| g.name == old.as_str()))
        });
    }
    {
        let b = backend.clone();
        ui.on_delete_group(move |name| b.delete_group(&name));
    }
    {
        let b = backend.clone();
        let k = key_of.clone();
        ui.on_tag_app(move |i, action, tag| {
            if let Some(id) = k(i) {
                apply_tag_action(&b, &[app_target(id)], action, &tag);
            }
        });
    }
    {
        let b = backend.clone();
        ui.on_tag_program(move |key, action, tag| {
            apply_tag_action(
                &b,
                &[TagTarget::Program {
                    key: key.to_string(),
                }],
                action,
                &tag,
            );
        });
    }
    {
        let b = backend.clone();
        let st = state.clone();
        let list = installed.clone();
        let model = apps_model.clone();
        ui.on_tag_selected(move |programs, action, tag| {
            let targets: Vec<_> = if programs {
                list.borrow()
                    .model
                    .iter()
                    .filter(|r| r.selected)
                    .map(|r| TagTarget::Program {
                        key: r.key.to_string(),
                    })
                    .collect()
            } else {
                let st = st.borrow();
                model
                    .iter()
                    .filter(|r| r.selected)
                    .filter_map(|r| st.app_ids.get(r.key as usize).cloned())
                    .map(app_target)
                    .collect()
            };
            apply_tag_action(&b, &targets, action, &tag);
        });
    }
    {
        let b = backend.clone();
        let weak = ui.as_weak();
        ui.on_open_manual(move |key| {
            let Some(ui) = weak.upgrade() else { return };
            let program = if key.is_empty() {
                None
            } else {
                let Some(program) = b
                    .snapshot()
                    .manual
                    .into_iter()
                    .find(|m| m.key == key.as_str())
                else {
                    return;
                };
                Some(program)
            };
            ui.set_manual_key(key);
            let (name, version, publisher, path) = program
                .map(|m| {
                    (
                        m.name,
                        m.version.unwrap_or_default(),
                        m.publisher.unwrap_or_default(),
                        m.path.unwrap_or_default(),
                    )
                })
                .unwrap_or_default();
            ui.set_manual_name(name.into());
            ui.set_manual_version(version.into());
            ui.set_manual_publisher(publisher.into());
            ui.set_manual_path(path.into());
            ui.set_manual_open(true);
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_pick_manual_path(move |exe| {
            let Some(ui) = weak.upgrade() else { return };
            let path = if exe {
                files::pick_exe()
            } else {
                files::pick_folder()
            };
            let Some(path) = path else { return };
            ui.set_manual_path(path.to_string_lossy().as_ref().into());
            if exe {
                let info = files::exe_info(&path);
                if ui.get_manual_name().trim().is_empty() {
                    ui.set_manual_name(info.name.unwrap_or_default().into());
                }
                if ui.get_manual_version().trim().is_empty() {
                    ui.set_manual_version(info.version.unwrap_or_default().into());
                }
                if ui.get_manual_publisher().trim().is_empty() {
                    ui.set_manual_publisher(info.publisher.unwrap_or_default().into());
                }
            }
        });
    }
    {
        let b = backend.clone();
        let weak = ui.as_weak();
        ui.on_save_manual(move || {
            let Some(ui) = weak.upgrade() else { return };
            let key = ui.get_manual_key();
            let name = ui.get_manual_name().trim().to_owned();
            let optional = |value: SharedString| {
                let value = value.trim();
                (!value.is_empty()).then(|| value.to_owned())
            };
            let version = optional(ui.get_manual_version());
            let publisher = optional(ui.get_manual_publisher());
            let path = optional(ui.get_manual_path());
            if key.is_empty() {
                if b.add_manual(&name, version, publisher, path).is_none() {
                    return;
                }
            } else {
                if name.is_empty() {
                    ui.set_status("Give the program a name".into());
                    return;
                }
                b.update_manual(ManualProgram {
                    key: key.to_string(),
                    name,
                    version,
                    publisher,
                    path,
                });
            }
            ui.set_manual_open(false);
        });
    }
    {
        let b = backend.clone();
        let weak = ui.as_weak();
        ui.on_remove_manual(move |key| {
            if let Some(ui) = weak.upgrade() {
                if ui.get_manual_key() == key {
                    ui.set_manual_open(false);
                }
            }
            b.remove_manual(&key);
        });
    }
    {
        let st = state.clone();
        let k = key_of.clone();
        let r = refresh.clone();
        ui.on_set_app_selected(move |i, selected| {
            if let Some(id) = k(i) {
                set_selected(&mut st.borrow_mut().selected_apps, id, selected);
                r();
            }
        });
    }
    {
        let st = state.clone();
        let r = refresh.clone();
        let model = apps_model.clone();
        ui.on_select_apps(move |preset| {
            let mut st = st.borrow_mut();
            for row in model.iter() {
                if let Some(id) = st.app_ids.get(row.key as usize).cloned() {
                    set_selected(
                        &mut st.selected_apps,
                        id,
                        preset == AppSelection::All
                            || (preset == AppSelection::WithUpdates && row.update),
                    );
                }
            }
            drop(st);
            r();
        });
    }
    {
        let b = backend.clone();
        let st = state.clone();
        let r = refresh.clone();
        let model = apps_model.clone();
        ui.on_act_on_apps(move |action| {
            let ids: Vec<AppId> = {
                let st = st.borrow();
                model
                    .iter()
                    .filter(|r| r.selected)
                    .filter_map(|r| st.app_ids.get(r.key as usize).cloned())
                    .collect()
            };
            if ids.is_empty() {
                return;
            }
            match action {
                AppAction::Check => b.check_many(Some(ids)),
                AppAction::Update => b.update_many(&ids),
                AppAction::Download => b.download_many(&ids),
                AppAction::Pin => b.app_action(&ids, discoverium_core::service::AppAction::Pin),
                AppAction::Unpin => b.app_action(&ids, discoverium_core::service::AppAction::Unpin),
                AppAction::MarkUpdated => b.app_action(&ids, discoverium_core::service::AppAction::MarkUpdated),
                AppAction::Enable => b.app_action(&ids, discoverium_core::service::AppAction::Enable),
                AppAction::Disable => b.app_action(&ids, discoverium_core::service::AppAction::Disable),
                AppAction::Remove => {
                    b.remove_many(&ids);
                    let mut st = st.borrow_mut();
                    st.selected_apps.retain(|id| !ids.contains(id));
                    if st.selected.as_ref().is_some_and(|id| ids.contains(id)) {
                        st.selected = None;
                    }
                    drop(st);
                    r();
                }
            }
        });
    }
    {
        let st = state.clone();
        let r = refresh_results.clone();
        ui.on_set_result_selected(move |i, selected| {
            let mut st = st.borrow_mut();
            if let Some(name) = st.results.get(i as usize).map(|e| e.name.clone()) {
                set_selected(&mut st.selected_results, name, selected);
            }
            drop(st);
            r();
        });
    }
    {
        let st = state.clone();
        let r = refresh_results.clone();
        let model = results_model.clone();
        ui.on_select_results(move |all| {
            let mut st = st.borrow_mut();
            for row in model.iter().filter(|row| !row.tracked) {
                set_selected(&mut st.selected_results, row.name.to_string(), all);
            }
            drop(st);
            r();
        });
    }
    {
        let b = backend.clone();
        let st = state.clone();
        let r = refresh_results.clone();
        let weak = ui.as_weak();
        let model = results_model.clone();
        ui.on_add_selected(move || {
            let Some(ui) = weak.upgrade() else { return };
            let entries: Vec<CatalogEntry> = {
                let mut st = st.borrow_mut();
                let entries: Vec<_> = model
                    .iter()
                    .filter(|r| r.selected && !r.tracked)
                    .filter_map(|r| st.results.get(r.key as usize).cloned())
                    .collect();
                for entry in &entries {
                    st.selected_results.remove(&entry.name);
                }
                entries
            };
            if !entries.is_empty() {
                b.add_entries(&entries, search_platform(&ui));
            }
            r();
        });
    }
    {
        let list = installed.clone();
        let weak = ui.as_weak();
        ui.on_set_program_selected(move |key, selected| {
            let Some(ui) = weak.upgrade() else { return };
            let mut list = list.borrow_mut();
            set_selected(&mut list.selected, key.to_string(), selected);
            list.update_selection(&ui);
        });
    }
    {
        let list = installed.clone();
        let weak = ui.as_weak();
        ui.on_select_programs(move |preset| {
            let Some(ui) = weak.upgrade() else { return };
            let list = &mut *list.borrow_mut();
            // Apply the preset only to the currently visible rows.
            for row in list.model.iter() {
                let selected = match preset {
                    ProgramSelection::All => true,
                    ProgramSelection::None => false,
                    ProgramSelection::WithRepo => {
                        row.candidates.row_count() > 0 || row.tracked.row_count() > 0
                    }
                    ProgramSelection::Untracked => row.tracked.row_count() == 0,
                };
                set_selected(&mut list.selected, row.key.to_string(), selected);
            }
            list.update_selection(&ui);
        });
    }
    {
        let b = backend.clone();
        let weak = ui.as_weak();
        ui.on_act_on_programs(move |action| {
            let Some(ui) = weak.upgrade() else { return };
            let keys: Vec<String> = installed
                .borrow()
                .model
                .iter()
                .filter(|r| r.selected)
                .map(|r| r.key.to_string())
                .collect();
            if keys.is_empty() {
                return;
            }
            match action {
                ProgramAction::Find => b.find_repos_with(Some(keys), ui.get_include_all()),
                ProgramAction::Track => {
                    b.track_official_many(&keys);
                }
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
        ui.on_remove_repo(move |url| b.remove(&url, b.target().os));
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
        let s = refresh_results.clone();
        ui.on_add_entry(move |i| {
            let Some(ui) = weak.upgrade() else { return };
            let os = search_platform(&ui);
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
                let src = view::SOURCE_CHOICES.get(ui.get_add_source().max(0) as usize).map(|(id, _)| *id).filter(|id| !id.is_empty());
                b.add_url_as(&url, search_platform(&ui), src);
                ui.set_add_url(SharedString::default());
                ui.set_add_source(0);
            }
        });
    }

    detail::wire(&ui, &backend, &state, key_of.clone(), refresh.clone());
    let theme_timer = slint::Timer::default();
    let weak = ui.as_weak();
    let b = backend.clone();
    let initial_backdrop = backdrop.clone();
    theme_timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(2),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let current = windows_appearance();
            if appearance.replace(current) != current {
                settings::appearance(&ui, &b.snapshot(), current, &backdrop);
            } else {
                backdrop.sync(&ui);
            }
        },
    );

    if let Some((dir, name, window)) = headless {
        shots::run(&ui, dir, name, window);
    }
    ui.show()?;
    let weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
        if let Some(ui) = weak.upgrade() {
            initial_backdrop.sync(&ui);
        }
    });
    // Hiding the window (to the tray) must not end the event loop.
    slint::run_event_loop_until_quit()?;
    ui.hide()
}

fn bring_forward(ui: &MainWindow) {
    use slint::winit_030::WinitWindowAccessor;
    let _ = ui.show();
    ui.window().with_winit_window(|window| {
        window.set_minimized(false);
        window.focus_window();
    });
}
