//! Discoverium Desktop's iced front end.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::hash::Hash;
mod controls;
mod detail;
mod filters;
mod lists;
mod look;
mod settings;

use discoverium_core::service::HealthIgnore;
use discoverium_core::{health, view as shared};
use filters::*;
use lists::{apps_tab, installed_tab, search_tab};
use look::{
    badge, bold, box_skin, button, button_skin, card_skin, checkbox, chip_skin, chrome_skin, color,
    control_padding, divider, flat_button_skin, linked_text, mini, muted, panel, pick_list,
    selection_box, setting_toggle, spinner, text, text_input, tint, tip, ButtonKind,
};
use serde_json::Value;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

use discoverium_core::catalog::CatalogEntry;
use discoverium_core::installed::RepoSuggestion;
use discoverium_core::model::App;
use discoverium_core::service::{
    entry_tags, has_update, Backend, InstalledRow, ManualProgram, Snapshot, Store, TagTarget,
};
use discoverium_core::tags::{normalize, Group, TagFilter, TagSet};
use discoverium_core::target::Os;
use discoverium_platform::files;
use discoverium_tray::{Tray, TrayAction};
use iced::widget::text as text_widget;
use iced::widget::{
    button as button_style, column, container, image, row, rule, scrollable, space,
};
use iced::{border, Color, Element, Fill, Length, Subscription, Task, Theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Platform(Os);

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(shared::os_label(self.0))
    }
}

const PLATFORMS: [Platform; 4] = [
    Platform(Os::Windows),
    Platform(Os::Macos),
    Platform(Os::Linux),
    Platform(Os::Android),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Tab {
    Apps,
    Search,
    Installed,
    Settings,
}

type AppId = (String, Os);

#[derive(Debug, Clone, Copy)]
enum InstalledSelection {
    All(bool),
    None,
    WithRepo,
    Untracked,
}

#[derive(Debug, Clone, Copy)]
enum BulkTagAction {
    Add,
    Remove,
    Guess,
}

#[derive(Debug, Clone, Copy)]
enum ManualField {
    Name,
    Version,
    Publisher,
    Path,
}

#[derive(Clone)]
enum Message {
    FocusNext(bool),
    FocusAdd,
    SettingsQuery(String),
    Tick,
    /// The window's X: quits, or hides to the tray when that setting is on.
    Opened(iced::window::Id),
    CloseRequested(iced::window::Id),
    TabSelected(Tab),
    PlatformSelected(Platform),
    QueryChanged(String),
    AddUrlChanged(String),
    AddUrl,
    AddEntry(usize),
    CheckAll,
    Check(String, Os),
    Download(String, Os),
    Remove(String, Os),
    Select(Option<AppId>),
    AppToggled(AppId, bool),
    SelectApps {
        updates_only: bool,
        checked: bool,
    },
    ClearApps,
    CheckSelected,
    UpdateSelected,
    DownloadSelected,
    ConfirmRemoveSelected,
    CancelRemoveSelected,
    RemoveSelected,
    SearchResultToggled(String, bool),
    SelectSearchResults(bool),
    ClearSearchResults,
    AddSelected,
    Rescan,
    FindRepos(String),
    FindReposAll,
    StopFinding,
    InstalledQueryChanged(String),
    IncludeAll(bool),
    ProgramToggled(String, bool),
    SelectPrograms(InstalledSelection),
    FindSelected,
    TrackSelected,
    ToggleCandidates(String),
    EditRepo(String),
    RepoUrlChanged(String),
    CancelRepo,
    LinkInstalled(String, String),
    Filter(bool, TagFilter),
    Show(Tab, Option<&'static str>),
    ClearFilters(Tab),
    ExpandTags(Tab),
    Resize(f32),
    Settings(&'static str),
    NavigateSettings(iced::keyboard::key::Named),
    SetUi(&'static str, Value),
    ColorPreset(&'static str),
    ColorElement(&'static str, bool),
    Preview,
    OpenUrl(String),
    Versions(AppId, bool),
    ToggleVersions(AppId),
    ToggleNotes(String),
    Rollback(Option<String>),
    DownloadVersion(AppId, String),
    OpenDownload(AppId),
    Hold(AppId, bool),
    HealthIgnore(Vec<AppId>, HealthIgnore),
    HealthMenu(AppId),
    HealthOverrides,
    HealthOverride(AppId, &'static str, String),
    Source(settings::SourceMessage),
    SelectGroup(String),
    OpenGroupEditor(Option<String>),
    GroupNameChanged(String),
    SaveGroup,
    CancelGroup,
    DeleteGroup(String),
    OpenTagEditor(TagTarget),
    TagChanged(String),
    AddTag,
    CancelTag,
    RemoveTag(TagTarget, String),
    GuessTags(TagTarget),
    BulkTagChanged(bool, String),
    BulkTags(bool, BulkTagAction),
    OpenManual(Option<String>),
    ManualChanged(ManualField, String),
    PickManualPath(bool),
    SaveManual,
    CancelManual,
    RemoveManual(String),
}

struct GroupEditor {
    original: Option<String>,
    name: String,
}

struct TagEditor {
    target: TagTarget,
    value: String,
}

#[derive(Default)]
struct ManualEditor {
    key: Option<String>,
    name: String,
    version: String,
    publisher: String,
    path: String,
}

#[derive(Default)]
struct InstalledView {
    rows: Vec<InstalledRow>,
    selection: HashSet<String>,
    query: String,
    include_all: bool,
    candidates_for: Option<String>,
    edit_repo_for: Option<String>,
    repo_url: String,
    bulk_tag: String,
    manual: Option<ManualEditor>,
}

struct State {
    settings_query: String,
    backend: Backend,
    snap: Snapshot,
    tab: Tab,
    platform: Platform,
    query: String,
    add_url: String,
    results: Vec<CatalogEntry>,
    search_selection: HashSet<String>,
    installed: InstalledView,
    icon_handles: RefCell<HashMap<String, image::Handle>>,
    selected: Option<AppId>,
    app_selection: HashSet<AppId>,
    confirming_removal: bool,
    library_filter: TagFilter,
    search_filter: TagFilter,
    active_group: Option<String>,
    group_editor: Option<GroupEditor>,
    tag_editor: Option<TagEditor>,
    app_bulk_tag: String,
    tray: Option<Tray>,
    activate: Arc<AtomicBool>,
    width: f32,
    windows_dark: bool,
    windows_transparency: bool,
    window: Option<iced::window::Id>,
    font: iced::Font,
    last_theme_poll: Instant,
    look: shared::Look,
    theme: Theme,
    frame: usize,
    tags_expanded: HashSet<Tab>,
    detail: detail::DetailState,
    settings: settings::SettingsState,
}

fn boot(activate: Arc<AtomicBool>) -> State {
    let backend = Backend::new(Store::default_path());
    backend.set_installed_provider(discoverium_platform::installed::provider());
    backend.set_file_version_reader(files::file_version_reader());
    backend.set_launcher(files::launcher());
    backend.set_secret_store(discoverium_platform::secrets::store());
    let platform = Platform(backend.target().os);
    let snap = backend.snapshot();
    let windows_dark = discoverium_platform::windows_dark();
    let windows_transparency = discoverium_platform::windows_transparency();
    let look = shared::look_env(&snap.ui, windows_dark, windows_transparency);
    let font = look::style_font();
    let theme = look::theme(&look);
    let results = backend.search(platform.0, "");
    State {
        snap,
        backend,
        // Developer screenshots (no accessibility tree to drive iced with):
        // DISCOVERIUM_START_TAB opens on that page instead of Apps.
        tab: match std::env::var("DISCOVERIUM_START_TAB").as_deref() {
            Ok("search") => Tab::Search,
            Ok("installed") => Tab::Installed,
            Ok("settings") => Tab::Settings,
            _ => Tab::Apps,
        },
        settings_query: String::new(),
        platform,
        query: String::new(),
        add_url: String::new(),
        results,
        search_selection: HashSet::new(),
        installed: InstalledView::default(),
        icon_handles: RefCell::default(),
        selected: None,
        app_selection: HashSet::new(),
        confirming_removal: false,
        library_filter: TagFilter::default(),
        search_filter: TagFilter::default(),
        active_group: None,
        group_editor: None,
        tag_editor: None,
        app_bulk_tag: String::new(),
        tray: None,
        activate,
        width: 1100.0,
        windows_dark,
        windows_transparency,
        window: None,
        font,
        last_theme_poll: Instant::now(),
        look,
        theme,
        frame: 0,
        tags_expanded: HashSet::new(),
        detail: detail::DetailState::default(),
        settings: settings::SettingsState::default(),
    }
}

fn app_id(app: &App) -> AppId {
    (app.url.clone(), app.platform)
}

fn has_repo(p: &InstalledRow) -> bool {
    !p.suggestions.is_empty() || !p.tracked.is_empty()
}

fn optional_field(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}

fn set_selected<K: Eq + Hash>(selection: &mut HashSet<K>, key: K, checked: bool) {
    if checked {
        selection.insert(key);
    } else {
        selection.remove(&key);
    }
}

fn update(s: &mut State, msg: Message) -> Task<Message> {
    let mut reload_installed = false;
    let mut foreground = false;
    let mut environment_changed = false;
    match msg {
        Message::Tick => {
            settings::tick(s);
            s.frame = s.frame.wrapping_add(1);
            foreground = s.activate.swap(false, Ordering::Relaxed);
            if s.last_theme_poll.elapsed() >= Duration::from_secs(2) {
                s.windows_dark = discoverium_platform::windows_dark();
                let transparency = discoverium_platform::windows_transparency();
                environment_changed = transparency != s.windows_transparency;
                s.windows_transparency = transparency;
                s.last_theme_poll = Instant::now();
            }
            let want = shared::close_to_tray(&s.snap.ui);
            if want && s.tray.is_none() {
                s.tray = discoverium_tray::create("Discoverium", || {});
            } else if !want && s.tray.is_some() {
                s.tray = None;
            }
            if let Some(tray) = &s.tray {
                for a in tray.poll() {
                    match a {
                        TrayAction::Open => foreground = true,
                        TrayAction::Check => s.backend.check(None),
                        TrayAction::Quit => return iced::exit(),
                    }
                }
            }
        }
        Message::Opened(id) => {
            s.window = Some(id);
            return sync_backdrop(id, backdrop(s));
        }
        Message::CloseRequested(id) => {
            return if s.tray.is_some() {
                iced::window::set_mode(id, iced::window::Mode::Hidden)
            } else {
                iced::exit()
            };
        }
        Message::TabSelected(t) => {
            // Settings always opens at the top (Updates).
            if t == Tab::Settings && s.tab != t {
                set_ui(s, "settings_section", Value::Null);
                s.settings_query.clear();
            }
            reload_installed = t == Tab::Installed && s.tab != t;
            s.tab = t;
        }
        Message::SettingsQuery(query) => s.settings_query = query,
        Message::FocusNext(reverse) => return controls::traverse_focus(reverse),
        Message::FocusAdd => {
            return iced::widget::operation::scroll_to(
                iced::widget::Id::new("apps-scroll"),
                scrollable::AbsoluteOffset { x: 0.0, y: 0.0 },
            )
            .chain(iced::widget::operation::focus(iced::widget::Id::new(
                "add-url",
            )));
        }
        Message::PlatformSelected(p) => {
            s.platform = p;
            s.results = s.backend.search(p.0, &s.query);
            s.search_selection.clear();
        }
        Message::QueryChanged(q) => {
            s.query = q;
            s.results = s.backend.search(s.platform.0, &s.query);
        }
        Message::AddUrlChanged(u) => s.add_url = u,
        Message::AddUrl => {
            let url = s.add_url.trim().to_string();
            if !url.is_empty() {
                s.backend.add_url(&url, s.platform.0);
                s.add_url.clear();
            }
        }
        Message::AddEntry(i) => {
            if let Some(e) = s.results.get(i) {
                s.backend.add_entry(e, s.platform.0);
            }
        }
        Message::CheckAll => s.backend.check(None),
        Message::Check(u, o) => s.backend.check(Some((u, o))),
        Message::Download(u, o) => s.backend.download(&u, o),
        Message::Remove(u, o) => {
            s.backend.remove(&u, o);
            if s.selected
                .as_ref()
                .is_some_and(|(url, os)| url == &u && *os == o)
            {
                select_detail(s, None);
            }
        }
        Message::Select(k) => select_detail(s, k),
        Message::Resize(width) => s.width = width,
        Message::OpenUrl(url) => {
            let _ = files::open_url(&url);
        }
        Message::Settings(section) => {
            s.tab = Tab::Settings;
            set_ui(
                s,
                "settings_section",
                if section == "updates" {
                    Value::Null
                } else {
                    section.into()
                },
            );
        }
        Message::NavigateSettings(key) if s.tab == Tab::Settings => settings::navigate(s, key),
        Message::NavigateSettings(_) => {}
        Message::SetUi(key, value) => set_ui(s, key, value),
        Message::ColorPreset(mode) => s.backend.set_ui(shared::color_choose(&s.snap.ui, mode)),
        Message::ColorElement(key, on) => {
            s.backend.set_ui([(key.into(), if on { Value::Bool(true) } else { Value::Null })].into_iter().collect());
        }
        Message::Preview => {}

        Message::Source(msg) => settings::update(s, msg),
        Message::Versions(id, more) => {
            if !more {
                select_detail(s, Some(id.clone()));
                s.detail.versions = true;
                s.detail.rollback = None;
                s.detail.open_error.clear();
            }
            s.backend.load_versions(&id.0, id.1, more);
        }
        Message::ToggleVersions(id) => {
            if s.detail.versions {
                s.detail.versions = false;
            } else {
                return update(s, Message::Versions(id, false));
            }
        }
        Message::ToggleNotes(version) => {
            s.detail.notes = (s.detail.notes.as_ref() != Some(&version)).then_some(version);
        }
        Message::Rollback(version) => s.detail.rollback = version,
        Message::DownloadVersion((url, os), version) => {
            s.detail.rollback = None;
            s.backend.download_version(&url, os, &version);
        }
        Message::OpenDownload((url, os)) => {
            s.detail.open_error = s
                .backend
                .open_download(&url, os)
                .err()
                .map(|e| e.to_string())
                .unwrap_or_default();
        }
        Message::Hold((url, os), hold) => s.backend.set_hold(&url, os, hold),
        Message::HealthIgnore(ids, how) => {
            s.backend.set_health_ignore(&ids, how);
            s.settings.ignore_menu = None;
        }
        Message::HealthMenu(id) => {
            s.settings.ignore_menu = (s.settings.ignore_menu.as_ref() != Some(&id)).then_some(id);
        }
        Message::HealthOverrides => s.detail.overrides = !s.detail.overrides,
        Message::HealthOverride(id, key, value) => {
            let value = if value.is_empty() {
                Value::Null
            } else {
                value.into()
            };
            s.backend
                .set_app_settings(&[id], &[(key.into(), value)].into_iter().collect());
        }
        Message::AppToggled(key, checked) => set_selected(&mut s.app_selection, key, checked),
        Message::SelectApps {
            updates_only,
            checked,
        } => {
            let changes: Vec<_> = shown_apps(s)
                .map(|a| (app_id(a), checked && (!updates_only || has_update(a))))
                .collect();
            for (id, checked) in changes {
                set_selected(&mut s.app_selection, id, checked);
            }
        }
        Message::ClearApps => s.app_selection.clear(),
        Message::CheckSelected => {
            s.backend.check_many(Some(selected_apps(s)));
        }
        Message::UpdateSelected => {
            let ids: Vec<AppId> = selected_apps(s);
            s.backend.update_many(&ids);
        }
        Message::DownloadSelected => {
            let ids: Vec<AppId> = selected_apps(s);
            s.backend.download_many(&ids);
        }
        Message::ConfirmRemoveSelected => s.confirming_removal = true,
        Message::CancelRemoveSelected => s.confirming_removal = false,
        Message::RemoveSelected => {
            if s.confirming_removal && !s.app_selection.is_empty() {
                let ids = selected_apps(s);
                for id in &ids {
                    s.app_selection.remove(id);
                }
                s.backend.remove_many(&ids);
            }
            s.confirming_removal = false;
        }
        Message::SearchResultToggled(name, checked) => {
            set_selected(&mut s.search_selection, name, checked);
        }
        Message::SelectSearchResults(checked) => {
            let names: Vec<_> = shown_results(s)
                .map(|(_, e)| e)
                .filter(|e| !s.backend.is_tracked(e, s.platform.0))
                .map(|e| e.name.clone())
                .collect();
            for name in names {
                set_selected(&mut s.search_selection, name, checked);
            }
        }
        Message::ClearSearchResults => s.search_selection.clear(),
        Message::AddSelected => {
            let entries: Vec<_> = selected_results(s).cloned().collect();
            for entry in &entries {
                s.search_selection.remove(&entry.name);
            }
            s.backend.add_entries(&entries, s.platform.0);
        }
        Message::Rescan => s.backend.refresh_installed(),
        Message::FindRepos(key) => {
            s.backend.find_repos(&key);
            s.installed.candidates_for = Some(key);
        }
        Message::FindReposAll => s.backend.find_repos_all(),
        Message::StopFinding => s.backend.stop_finding(),
        Message::InstalledQueryChanged(q) => {
            s.installed.query = q;
            reload_installed = true;
        }
        Message::IncludeAll(checked) => s.installed.include_all = checked,
        Message::ProgramToggled(key, checked) => {
            set_selected(&mut s.installed.selection, key, checked);
        }
        Message::SelectPrograms(InstalledSelection::None) => s.installed.selection.clear(),
        Message::SelectPrograms(which) => {
            let changes: Vec<_> = shown_programs(s)
                .map(|p| {
                    let checked = match which {
                        InstalledSelection::All(checked) => checked,
                        InstalledSelection::None => false,
                        InstalledSelection::WithRepo => has_repo(p),
                        InstalledSelection::Untracked => p.tracked.is_empty(),
                    };
                    (p.program.key.clone(), checked)
                })
                .collect();
            for (key, checked) in changes {
                set_selected(&mut s.installed.selection, key, checked);
            }
        }
        Message::FindSelected => {
            s.backend
                .find_repos_with(Some(selected_programs(s)), s.installed.include_all);
        }
        Message::TrackSelected => {
            let keys: Vec<String> = selected_programs(s);
            s.backend.track_official_many(&keys);
        }
        Message::ToggleCandidates(key) => {
            s.installed.candidates_for =
                (s.installed.candidates_for.as_ref() != Some(&key)).then_some(key);
        }
        Message::EditRepo(key) => {
            s.installed.edit_repo_for = Some(key);
            s.installed.repo_url.clear();
        }
        Message::RepoUrlChanged(url) => s.installed.repo_url = url,
        Message::CancelRepo => s.installed.edit_repo_for = None,
        Message::LinkInstalled(key, url) => {
            s.backend.link_installed(&key, &url);
            s.installed.edit_repo_for = None;
        }
        Message::Filter(search, filter) => {
            if search {
                s.search_filter = filter;
            } else {
                s.active_group = None;
                s.library_filter = filter;
            }
        }
        Message::ExpandTags(tab) => {
            if !s.tags_expanded.remove(&tab) {
                s.tags_expanded.insert(tab);
            }
        }
        Message::Show(tab, key) => {
            let picked = key
                .map(|key| shared::show_toggle(&shared::show_picked(&s.snap.ui, tab.key()), key))
                .unwrap_or_default();
            save_show(s, tab, picked);
        }
        Message::ClearFilters(tab) => {
            save_show(s, tab, Vec::new());
            if tab == Tab::Search {
                s.search_filter = shared::tags_select_none(&s.search_filter);
                s.query.clear();
                s.results = s.backend.search(s.platform.0, "");
            } else {
                s.library_filter = shared::tags_select_none(&s.library_filter);
                s.active_group = None;
                if tab == Tab::Installed {
                    s.installed.query.clear();
                    reload_installed = true;
                }
            }
        }
        Message::SelectGroup(name) => {
            if s.active_group.as_ref() == Some(&name) {
                s.active_group = None;
                s.library_filter = TagFilter::default();
            } else if let Some(g) = s.snap.groups.iter().find(|g| g.name == name) {
                s.library_filter = TagFilter {
                    tags: g.tags.clone(),
                    match_all: g.match_all,
                    untagged: g.untagged,
                };
                s.active_group = Some(name);
            }
        }
        Message::OpenGroupEditor(original) => {
            let name = original.clone().unwrap_or_default();
            s.group_editor = Some(GroupEditor { original, name });
        }
        Message::GroupNameChanged(name) => {
            if let Some(editor) = &mut s.group_editor {
                editor.name = name;
            }
        }
        Message::SaveGroup => {
            if let Some(editor) = &s.group_editor {
                let name = editor.name.trim();
                if !name.is_empty() {
                    if let Some(old) = &editor.original {
                        s.backend.rename_group(old, name);
                        if s.snap
                            .groups
                            .iter()
                            .any(|g| g.name != *old && g.name.eq_ignore_ascii_case(name))
                        {
                            return refresh(s, reload_installed, false);
                        }
                        if s.active_group.as_ref() == Some(old) {
                            s.active_group = Some(name.to_string());
                        }
                    } else if shared::tag_filter_active(&s.library_filter) {
                        s.backend.save_group(Group {
                            name: name.to_string(),
                            tags: s.library_filter.tags.clone(),
                            match_all: s.library_filter.match_all,
                            untagged: s.library_filter.untagged,
                        });
                        s.active_group = Some(name.to_string());
                    }
                    s.group_editor = None;
                }
            }
        }
        Message::CancelGroup => s.group_editor = None,
        Message::DeleteGroup(name) => {
            s.backend.delete_group(&name);
            if s.active_group.as_ref() == Some(&name) {
                s.active_group = None;
                s.library_filter = TagFilter::default();
            }
            if s.group_editor.as_ref().and_then(|e| e.original.as_ref()) == Some(&name) {
                s.group_editor = None;
            }
        }
        Message::OpenTagEditor(target) => {
            s.tag_editor = Some(TagEditor {
                target,
                value: String::new(),
            });
        }
        Message::TagChanged(value) => {
            if let Some(editor) = &mut s.tag_editor {
                editor.value = value;
            }
        }
        Message::AddTag => {
            if let Some(editor) = &s.tag_editor {
                if let Some(tag) = normalize(&editor.value) {
                    s.backend
                        .add_tag(std::slice::from_ref(&editor.target), &tag);
                    s.tag_editor = None;
                }
            }
        }
        Message::CancelTag => s.tag_editor = None,
        Message::RemoveTag(target, tag) => {
            s.backend.remove_tag(&[target], &tag);
        }
        Message::GuessTags(target) => s.backend.guess_tags(&[target]),
        Message::BulkTagChanged(installed, value) => {
            if installed {
                s.installed.bulk_tag = value;
            } else {
                s.app_bulk_tag = value;
            }
        }
        Message::BulkTags(installed, action) => {
            let (targets, value): (Vec<_>, _) = if installed {
                (
                    selected_programs(s)
                        .into_iter()
                        .map(|key| TagTarget::Program { key })
                        .collect(),
                    &s.installed.bulk_tag,
                )
            } else {
                (
                    selected_apps(s)
                        .into_iter()
                        .map(|(url, os)| TagTarget::App { url, os })
                        .collect(),
                    &s.app_bulk_tag,
                )
            };
            if !targets.is_empty() {
                match action {
                    BulkTagAction::Add => {
                        s.backend.add_tag(&targets, value);
                    }
                    BulkTagAction::Remove => {
                        s.backend.remove_tag(&targets, value);
                    }
                    BulkTagAction::Guess => s.backend.guess_tags(&targets),
                }
            }
        }
        Message::OpenManual(key) => {
            if let Some(key) = key {
                if let Some(m) = s.snap.manual.iter().find(|m| m.key == key) {
                    s.installed.manual = Some(ManualEditor {
                        key: Some(key),
                        name: m.name.clone(),
                        version: m.version.clone().unwrap_or_default(),
                        publisher: m.publisher.clone().unwrap_or_default(),
                        path: m.path.clone().unwrap_or_default(),
                    });
                }
            } else {
                s.installed.manual = Some(ManualEditor::default());
            }
        }
        Message::ManualChanged(field, value) => {
            if let Some(editor) = &mut s.installed.manual {
                match field {
                    ManualField::Name => editor.name = value,
                    ManualField::Version => editor.version = value,
                    ManualField::Publisher => editor.publisher = value,
                    ManualField::Path => editor.path = value,
                }
            }
        }
        Message::PickManualPath(exe) => {
            if let Some(editor) = &mut s.installed.manual {
                let path = if exe {
                    files::pick_exe()
                } else {
                    files::pick_folder()
                };
                if let Some(path) = path {
                    editor.path = path.to_string_lossy().into_owned();
                    if exe {
                        let info = files::exe_info(&path);
                        for (field, value) in [
                            (&mut editor.name, info.name),
                            (&mut editor.version, info.version),
                            (&mut editor.publisher, info.publisher),
                        ] {
                            if field.trim().is_empty() {
                                *field = value.unwrap_or_default();
                            }
                        }
                    }
                    if editor.name.trim().is_empty() {
                        let name = if exe {
                            path.file_stem()
                        } else {
                            path.file_name()
                        };
                        editor.name = name
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_default();
                    }
                }
            }
        }
        Message::SaveManual => {
            if let Some(editor) = &s.installed.manual {
                let name = editor.name.trim();
                let version = optional_field(&editor.version);
                let publisher = optional_field(&editor.publisher);
                let path = optional_field(&editor.path);
                let saved = if let Some(key) = &editor.key {
                    if name.is_empty() {
                        false
                    } else {
                        s.backend.update_manual(ManualProgram {
                            key: key.clone(),
                            name: name.into(),
                            version,
                            publisher,
                            path,
                        });
                        true
                    }
                } else {
                    s.backend
                        .add_manual(name, version, publisher, path)
                        .is_some()
                };
                if saved {
                    s.installed.manual = None;
                }
            }
        }
        Message::CancelManual => s.installed.manual = None,
        Message::RemoveManual(key) => {
            s.backend.remove_manual(&key);
            s.installed.selection.remove(&key);
            if s.installed.manual.as_ref().and_then(|e| e.key.as_ref()) == Some(&key) {
                s.installed.manual = None;
            }
        }
    }
    let task = refresh(s, reload_installed, environment_changed);
    if foreground {
        return task.chain(iced::window::latest().then(|id| {
            id.map_or_else(Task::none, |id| {
                iced::window::set_mode(id, iced::window::Mode::Windowed)
                    .chain(iced::window::minimize(id, false))
                    .chain(iced::window::gain_focus(id))
            })
        }));
    }
    task
}

fn set_ui(s: &State, key: &str, value: Value) {
    s.backend
        .set_ui([(key.into(), value)].into_iter().collect());
}

fn ui_bool(s: &State, key: &str) -> bool {
    s.snap
        .ui
        .get(key)
        .and_then(Value::as_bool)
        .unwrap_or_default()
}

fn save_show(s: &State, tab: Tab, picked: Vec<String>) {
    let value = if picked.is_empty() {
        Value::Null
    } else {
        picked.into()
    };
    set_ui(s, &format!("show_{}", tab.key()), value);
}

fn select_detail(s: &mut State, id: Option<AppId>) {
    if s.selected != id {
        s.detail = detail::DetailState::default();
    }
    s.selected = id;
}

fn refresh(s: &mut State, reload_installed: bool, environment_changed: bool) -> Task<Message> {
    let snap = s.backend.snapshot();
    if snap.apps != s.snap.apps {
        let ids: HashSet<AppId> = snap.apps.iter().map(app_id).collect();
        s.app_selection.retain(|key| ids.contains(key));
        if s.selected.as_ref().is_some_and(|key| !ids.contains(key)) {
            select_detail(s, None);
        }
        if !s.search_selection.is_empty()
            && (ids.len() != s.snap.apps.len()
                || s.snap.apps.iter().any(|a| !ids.contains(&app_id(a))))
        {
            // A text query can hide selected catalog entries. Prune against the
            // whole platform catalog when the tracked set changes.
            for entry in s.backend.search(s.platform.0, "") {
                if s.search_selection.contains(&entry.name)
                    && s.backend.is_tracked(&entry, s.platform.0)
                {
                    s.search_selection.remove(&entry.name);
                }
            }
        }
    }
    if s.app_selection.is_empty() {
        s.confirming_removal = false;
    }
    if snap.installed != s.snap.installed || snap.manual != s.snap.manual {
        let keys: HashSet<&str> = snap.installed.iter().map(|p| p.key.as_str()).collect();
        s.installed
            .selection
            .retain(|key| keys.contains(key.as_str()));
    }
    // Status, progress, and icon downloads can change without affecting any row.
    if s.tab == Tab::Installed
        && (reload_installed
            || snap.installed != s.snap.installed
            || snap.found != s.snap.found
            || snap.searched != s.snap.searched
            || snap.apps != s.snap.apps
            || snap.tags != s.snap.tags
            || snap.manual != s.snap.manual)
    {
        s.installed.rows = s.backend.installed_rows(&s.installed.query);
    }
    let previous_backdrop = backdrop(s);
    if environment_changed
        || snap.ui != s.snap.ui
        || s.look.theme
            != shared::resolve_theme(snap.ui.get("theme").and_then(Value::as_str), s.windows_dark)
    {
        let look = shared::look_env(&snap.ui, s.windows_dark, s.windows_transparency);
        s.look = look;
        s.theme = look::theme(&s.look);
    }
    s.snap = snap;
    let desired = backdrop(s);
    if desired != previous_backdrop {
        if let Some(id) = s.window {
            return sync_backdrop(id, desired);
        }
    }
    Task::none()
}

fn backdrop(s: &State) -> (&'static str, bool) {
    (s.look.style.backdrop, s.look.palette.dark)
}

fn sync_backdrop(id: iced::window::Id, (kind, dark): (&'static str, bool)) -> Task<Message> {
    use raw_window_handle::RawWindowHandle;

    // Windows wgpu uses an opaque HWND swapchain. Keep a solid base for the chrome.
    iced::window::run(id, move |window| {
        if let Ok(handle) = window.window_handle() {
            if let RawWindowHandle::Win32(handle) = handle.as_raw() {
                let hwnd = handle.hwnd.get();
                discoverium_platform::clear_glass(hwnd);
                if kind != "none" {
                    discoverium_platform::apply_backdrop(hwnd, dark, kind);
                }
            }
        }
    })
    .discard()
}

fn app_icon(s: &State, url: Option<String>, name: &str, size: u32) -> Element<'static, Message> {
    if let Some(url) = url {
        let mut handles = s.icon_handles.borrow_mut();
        if !handles.contains_key(&url) {
            if let Some(icon) = s.backend.icon(&url) {
                let handle =
                    image::Handle::from_rgba(icon.width, icon.height, (*icon.rgba).clone());
                handles.insert(url.clone(), handle);
            }
        }
        if let Some(handle) = handles.get(&url) {
            return image(handle.clone()).width(size).height(size).into();
        }
    }
    let initial: String = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .unwrap_or('?')
        .to_uppercase()
        .collect();
    let bg = color(s.look.palette.raised);
    let skin = card_skin(s, 8.0);
    container(
        text(s, initial)
            .size(size / 2)
            .color(color(&s.look.accent_text)),
    )
    .center(size)
    .style(move |_| skin.background(bg))
    .into()
}

fn chip<'a>(s: &State, label: String, selected: bool, message: Message) -> controls::Button<'a> {
    button(
        s,
        container(
            row![
                look::chip_check(s, selected),
                text(s, label).size(s.look.scale.font_small)
            ]
            .align_y(iced::Center),
        )
        .center_y(s.look.scale.control_small),
    )
    .height(s.look.scale.control_small)
    .padding([0.0, s.look.scale.gap])
    .style(chip_skin(
        s,
        if selected {
            ButtonKind::Primary
        } else {
            ButtonKind::Normal
        },
    ))
    .on_press(message)
}

fn detail_width(s: &State) -> f32 {
    (s.width * 0.4).clamp(250.0, 400.0)
}

fn main_width(s: &State) -> f32 {
    let detail = if s.selected.is_some() {
        detail_width(s)
    } else {
        0.0
    };
    s.width - detail - s.look.scale.rail - 2.0 * s.look.scale.pad
}

fn navigation_rail(s: &State) -> Element<'_, Message> {
    let scale = s.look.scale;
    let tab = |page, name, icon| {
        let active = s.tab == page;
        let (fill, ink, radius) = look::nav_indicator(s, active);
        let icon_ink = look::category_ink(s, icon);
        let glyph = settings::glyph(s, icon, &icon_ink, scale.icon as u32);
        let indicator = container(look::nav_marker(s, glyph, active))
            .width(scale.rail_indicator_w)
            .height(scale.rail_indicator_h)
            .style(move |_| {
                container::Style::default()
                    .background(fill)
                    .border(border::rounded(radius))
            });
        let label = look::semibold(s, name)
            .size(scale.font_small)
            .color(color(if active {
                s.look.palette.text
            } else {
                s.look.palette.muted
            }));
        button(
            s,
            column![indicator, label]
                .spacing(scale.gap / 2.0)
                .align_x(iced::Center),
        )
        .width(scale.rail)
        .height(Length::Shrink)
        .padding(0)
        .style(look::paint(Color::TRANSPARENT, color(ink), radius, None))
        .on_press(Message::TabSelected(page))
    };
    let skin = chrome_skin(s);
    container(
        column![
            tab(Tab::Apps, "Apps", "apps"),
            tab(Tab::Search, "Search", "search"),
            tab(Tab::Installed, "Installed", "installed"),
            space::vertical().height(Fill),
            tab(Tab::Settings, "Settings", "settings"),
        ]
        .spacing(scale.gap * 2.0)
        .align_x(iced::Center)
        .padding([scale.pad, 0.0]),
    )
    .width(scale.rail)
    .height(Fill)
    .style(move |_| skin)
    .into()
}

fn view(s: &State) -> Element<'_, Message> {
    let scale = s.look.scale;
    let header_skin = look::header_skin(s);
    let header = container(look::semibold(s, "Discoverium").size(scale.font_page))
        .width(Fill)
        .center_y(scale.bar)
        .padding([0.0, scale.pad])
        .style(move |_| header_skin);
    let main = match s.tab {
        Tab::Apps => apps_tab(s),
        Tab::Search => search_tab(s),
        Tab::Installed => installed_tab(s),
        Tab::Settings => settings::view(s),
    };
    let main: Element<_> = if look::material(s) && s.tab == Tab::Apps {
        let r = &s.look.roles;
        let skin = look::paint(
            color(&r.primary_container),
            color(&r.on_primary_container),
            16.0,
            None,
        );
        let fab = button(
            s,
            row![
                settings::glyph(s, "add", &r.on_primary_container, scale.icon as u32),
                text(s, "Add app"),
            ]
            .spacing(scale.gap)
            .align_y(iced::Center),
        )
        .height(scale.row)
        .padding([(scale.row - scale.icon) / 2.0, scale.pad])
        .style(move |theme, status| button_style::Style {
            shadow: iced::Shadow {
                color: Color::BLACK.scale_alpha(0.30),
                offset: iced::Vector::new(0.0, 3.0),
                blur_radius: 6.0,
            },
            ..skin(theme, status)
        })
        .on_press(Message::FocusAdd);
        iced::widget::stack![
            main,
            container(fab)
                .align_x(iced::Right)
                .align_y(iced::Bottom)
                .width(Fill)
                .height(Fill)
                .padding(scale.gap),
        ]
        .into()
    } else {
        main
    };
    let padding = if s.tab == Tab::Settings {
        iced::Padding::default()
    } else {
        iced::Padding {
            top: 0.0,
            bottom: scale.pad,
            left: scale.pad,
            right: scale.pad,
        }
    };
    let mut body = row![container(main).width(Fill).height(Fill).padding(padding)].height(Fill);
    if let Some(app) = s.selected.as_ref().and_then(|id| {
        s.snap
            .apps
            .iter()
            .find(|a| a.url == id.0 && a.platform == id.1)
    }) {
        body = body.push(detail::view(s, app));
    }
    let mut status = row![].spacing(scale.gap).align_y(iced::Center);
    if s.snap.busy > 0 {
        status = status.push(spinner(s));
    }
    status = status.push(muted(s, &s.snap.status));
    let skin = chrome_skin(s);
    column![
        row![navigation_rail(s), column![header, body].width(Fill)].height(Fill),
        container(status)
            .width(Fill)
            .center_y(scale.control_small)
            .padding([0.0, scale.pad])
            .style(move |_| skin),
    ]
    .height(Fill)
    .into()
}

fn subscription(_: &State) -> Subscription<Message> {
    use iced::{event, keyboard, window, Event};
    Subscription::batch([
        iced::time::every(Duration::from_millis(150)).map(|_| Message::Tick),
        window::open_events().map(Message::Opened),
        window::resize_events().map(|(_, size)| Message::Resize(size.width)),
        window::close_requests().map(Message::CloseRequested),
        event::listen_with(|event, status, _| {
            use keyboard::key::Named;
            match (event, status) {
                (
                    Event::Keyboard(keyboard::Event::KeyPressed {
                        key: keyboard::Key::Named(Named::Tab),
                        modifiers,
                        ..
                    }),
                    event::Status::Ignored,
                ) => Some(Message::FocusNext(modifiers.shift())),
                (
                    Event::Keyboard(keyboard::Event::KeyPressed {
                        key:
                            keyboard::Key::Named(
                                key
                                @ (Named::ArrowUp | Named::ArrowDown | Named::Home | Named::End),
                            ),
                        ..
                    }),
                    event::Status::Ignored,
                ) => Some(Message::NavigateSettings(key)),
                _ => None,
            }
        }),
    ])
}

fn main() -> iced::Result {
    let instance = discoverium_platform::instance::single_instance_or_exit(&Store::default_path());
    let activate = Arc::new(AtomicBool::new(false));
    if let Some(lock) = &instance {
        let activate = activate.clone();
        let _ = lock.listen(move || activate.store(true, Ordering::Relaxed));
    }
    iced::application(move || boot(activate.clone()), update, view)
        .title("Discoverium (iced)")
        .subscription(subscription)
        .theme(|s: &State| s.theme.clone())
        .settings(iced::Settings {
            default_font: iced::Font::DEFAULT,
            default_text_size: iced::Pixels(shared::SCALE.font_body),
            ..iced::Settings::default()
        })
        .window_size((1100.0, 720.0))
        .exit_on_close_request(false)
        .run()
}
