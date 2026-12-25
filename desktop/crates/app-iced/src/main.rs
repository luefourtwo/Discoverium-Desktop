//! Discoverium Desktop: iced front-end prototype (Elm architecture).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::hash::Hash;
use std::time::Duration;

use discoverium_core::catalog::CatalogEntry;
use discoverium_core::installed::{RepoSuggestion, SuggestionOrigin};
use discoverium_core::model::App;
use discoverium_core::service::{
    entry_tags, has_update, Backend, InstalledRow, ManualProgram, Snapshot, Store, TagTarget,
};
use discoverium_core::tags::{normalize, Group, TagFilter, TagSet};
use discoverium_core::target::Os;
use discoverium_platform::files;
use discoverium_tray::{Tray, TrayAction};
use iced::widget::{
    button, checkbox, column, container, image, pick_list, row, rule, scrollable, space, text,
    text_input, tooltip,
};
use iced::{border, Color, Element, Fill, Length, Subscription, Task, Theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Platform(Os);

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            Os::Windows => "Windows",
            Os::Macos => "macOS",
            Os::Linux => "Linux",
            Os::Android => "Android",
        })
    }
}

const PLATFORMS: [Platform; 4] = [
    Platform(Os::Windows),
    Platform(Os::Macos),
    Platform(Os::Linux),
    Platform(Os::Android),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Apps,
    Search,
    Installed,
}

type AppId = (String, Os);

#[derive(Debug, Clone, Copy)]
enum InstalledSelection {
    All,
    None,
    WithRepo,
    Untracked,
}

#[derive(Debug, Clone)]
enum FilterAction {
    Toggle(String),
    MatchMode,
    Clear,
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

#[derive(Debug, Clone)]
enum Message {
    Tick,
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
    SelectApps { updates_only: bool },
    ClearApps,
    CheckSelected,
    UpdateSelected,
    DownloadSelected,
    ConfirmRemoveSelected,
    CancelRemoveSelected,
    RemoveSelected,
    SearchResultToggled(String, bool),
    SelectSearchResults,
    ClearSearchResults,
    AddSelected,
    Rescan,
    FindRepos(String),
    FindReposAll,
    StopFinding,
    InstalledQueryChanged(String),
    WithRepoChanged(bool),
    ProgramToggled(String, bool),
    SelectPrograms(InstalledSelection),
    FindSelected,
    TrackSelected,
    ToggleCandidates(String),
    EditRepo(String),
    RepoUrlChanged(String),
    CancelRepo,
    LinkInstalled(String, String),
    Filter(bool, FilterAction),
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
    with_repo: bool,
    candidates_for: Option<String>,
    edit_repo_for: Option<String>,
    repo_url: String,
    bulk_tag: String,
    manual: Option<ManualEditor>,
}

struct State {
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
}

const ACCENT: Color = Color::from_rgb(0x1f as f32 / 255.0, 0xa1 as f32 / 255.0, 0x9a as f32 / 255.0);
const MUTED: Color = Color::from_rgb(0.55, 0.55, 0.55);

fn boot() -> State {
    let backend = Backend::new(Store::default_path());
    backend.set_installed_provider(discoverium_platform::installed::provider());
    backend.set_file_version_reader(files::file_version_reader());
    let platform = Platform(backend.target().os);
    let results = backend.search(platform.0, "");
    State {
        snap: backend.snapshot(),
        backend,
        tab: Tab::Apps,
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
        tray: discoverium_tray::create("Discoverium"),
    }
}

fn app_id(app: &App) -> AppId {
    (app.url.clone(), app.platform)
}

fn has_repo(p: &InstalledRow) -> bool {
    !p.suggestions.is_empty() || !p.tracked.is_empty()
}

fn shown_programs(s: &State) -> impl Iterator<Item = &InstalledRow> + Clone {
    s.installed.rows.iter().filter(|p| {
        (!s.installed.with_repo || has_repo(p)) && s.library_filter.matches(&p.tags.tags)
    })
}

fn shown_apps(s: &State) -> impl Iterator<Item = &App> + Clone {
    s.snap.apps.iter().filter(|app| s.library_filter.matches(&s.snap.app_tags(app).tags))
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
    match msg {
        Message::Tick => {
            if let Some(tray) = &s.tray {
                for a in tray.poll() {
                    match a {
                        TrayAction::Open => {}
                        TrayAction::Check => s.backend.check(None),
                        TrayAction::Quit => return iced::exit(),
                    }
                }
            }
        }
        Message::TabSelected(t) => {
            reload_installed = t == Tab::Installed && s.tab != t;
            s.tab = t;
        }
        Message::PlatformSelected(p) => {
            s.platform = p;
            s.results = s.backend.search(p.0, &s.query);
            s.search_selection.clear();
        }
        Message::QueryChanged(q) => {
            s.query = q;
            s.results = s.backend.search(s.platform.0, &s.query);
            s.search_selection.clear();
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
        Message::Remove(u, o) => s.backend.remove(&u, o),
        Message::Select(k) => s.selected = k,
        Message::AppToggled(key, checked) => set_selected(&mut s.app_selection, key, checked),
        Message::SelectApps { updates_only } => {
            s.app_selection = shown_apps(s)
                .filter(|app| !updates_only || has_update(app))
                .map(app_id)
                .collect();
        }
        Message::ClearApps => s.app_selection.clear(),
        Message::CheckSelected => {
            s.backend.check_many(Some(s.app_selection.iter().cloned().collect()));
        }
        Message::UpdateSelected => {
            let ids: Vec<AppId> = s.app_selection.iter().cloned().collect();
            s.backend.update_many(&ids);
        }
        Message::DownloadSelected => {
            let ids: Vec<AppId> = s.app_selection.iter().cloned().collect();
            s.backend.download_many(&ids);
        }
        Message::ConfirmRemoveSelected => s.confirming_removal = true,
        Message::CancelRemoveSelected => s.confirming_removal = false,
        Message::RemoveSelected => {
            if s.confirming_removal && !s.app_selection.is_empty() {
                let ids: Vec<AppId> = s.app_selection.drain().collect();
                s.backend.remove_many(&ids);
            }
            s.confirming_removal = false;
        }
        Message::SearchResultToggled(name, checked) => {
            set_selected(&mut s.search_selection, name, checked);
        }
        Message::SelectSearchResults => {
            s.search_selection = s.results.iter()
                .filter(|e| !s.backend.is_tracked(e, s.platform.0))
                .filter(|e| s.search_filter.matches(&entry_tags(e)))
                .map(|e| e.name.clone())
                .collect();
        }
        Message::ClearSearchResults => s.search_selection.clear(),
        Message::AddSelected => {
            let entries: Vec<CatalogEntry> = s.results.iter()
                .filter(|e| s.search_selection.contains(&e.name))
                .cloned()
                .collect();
            s.backend.add_entries(&entries, s.platform.0);
            s.search_selection.clear();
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
        Message::WithRepoChanged(checked) => s.installed.with_repo = checked,
        Message::ProgramToggled(key, checked) => {
            set_selected(&mut s.installed.selection, key, checked);
        }
        Message::SelectPrograms(which) => {
            let changes: Vec<_> = shown_programs(s).map(|p| {
                let checked = match which {
                    InstalledSelection::All => true,
                    InstalledSelection::None => false,
                    InstalledSelection::WithRepo => has_repo(p),
                    InstalledSelection::Untracked => p.tracked.is_empty(),
                };
                (p.program.key.clone(), checked)
            }).collect();
            for (key, checked) in changes {
                set_selected(&mut s.installed.selection, key, checked);
            }
        }
        Message::FindSelected => {
            s.backend.find_repos_many(Some(s.installed.selection.iter().cloned().collect()));
        }
        Message::TrackSelected => {
            let keys: Vec<String> = s.installed.selection.iter().cloned().collect();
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
        Message::Filter(search, action) => {
            let filter = if search { &mut s.search_filter } else {
                s.active_group = None;
                &mut s.library_filter
            };
            match action {
                FilterAction::Toggle(tag) => {
                    if !filter.tags.remove(&tag) {
                        filter.tags.insert(tag);
                    }
                }
                FilterAction::MatchMode => filter.match_all = !filter.match_all,
                FilterAction::Clear => *filter = TagFilter::default(),
            }
        }
        Message::SelectGroup(name) => {
            if s.active_group.as_ref() == Some(&name) {
                s.active_group = None;
                s.library_filter = TagFilter::default();
            } else if let Some(g) = s.snap.groups.iter().find(|g| g.name == name) {
                s.library_filter = TagFilter { tags: g.tags.clone(), match_all: g.match_all, untagged: g.untagged };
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
                        if s.snap.groups.iter().any(|g| {
                            g.name != *old && g.name.eq_ignore_ascii_case(name)
                        }) {
                            return refresh(s, reload_installed);
                        }
                        if s.active_group.as_ref() == Some(old) {
                            s.active_group = Some(name.to_string());
                        }
                    } else if !s.library_filter.tags.is_empty() {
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
            s.tag_editor = Some(TagEditor { target, value: String::new() });
        }
        Message::TagChanged(value) => {
            if let Some(editor) = &mut s.tag_editor {
                editor.value = value;
            }
        }
        Message::AddTag => {
            if let Some(editor) = &s.tag_editor {
                if let Some(tag) = normalize(&editor.value) {
                    s.backend.add_tag(std::slice::from_ref(&editor.target), &tag);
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
            if installed { s.installed.bulk_tag = value; } else { s.app_bulk_tag = value; }
        }
        Message::BulkTags(installed, action) => {
            let (targets, value): (Vec<_>, _) = if installed {
                (s.installed.selection.iter().cloned().map(|key| TagTarget::Program { key }).collect(),
                    &s.installed.bulk_tag)
            } else {
                (s.app_selection.iter().cloned().map(|(url, os)| TagTarget::App { url, os }).collect(),
                    &s.app_bulk_tag)
            };
            if !targets.is_empty() {
                match action {
                    BulkTagAction::Add => { s.backend.add_tag(&targets, value); }
                    BulkTagAction::Remove => { s.backend.remove_tag(&targets, value); }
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
                let path = if exe { files::pick_exe() } else { files::pick_folder() };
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
                            key: key.clone(), name: name.into(), version, publisher, path,
                        });
                        true
                    }
                } else {
                    s.backend.add_manual(name, version, publisher, path).is_some()
                };
                if saved {
                    s.installed.manual = None;
                }
            }
        }
        Message::CancelManual => s.installed.manual = None,
        Message::RemoveManual(key) => {
            s.backend.remove_manual(&key);
            if s.installed.manual.as_ref().and_then(|e| e.key.as_ref()) == Some(&key) {
                s.installed.manual = None;
            }
        }
    }
    refresh(s, reload_installed)
}

fn refresh(s: &mut State, reload_installed: bool) -> Task<Message> {
    let snap = s.backend.snapshot();
    if snap.apps != s.snap.apps {
        let ids: HashSet<AppId> = snap.apps.iter().map(app_id).collect();
        s.app_selection.retain(|key| ids.contains(key));
        if s.selected.as_ref().is_some_and(|key| !ids.contains(key)) {
            s.selected = None;
        }
        s.search_selection.retain(|name| s.results.iter().any(|e| {
            &e.name == name && !s.backend.is_tracked(e, s.platform.0)
        }));
    }
    if s.app_selection.is_empty() {
        s.confirming_removal = false;
    }
    if snap.installed != s.snap.installed {
        let keys: HashSet<&str> = snap.installed.iter().map(|p| p.key.as_str()).collect();
        s.installed.selection.retain(|key| keys.contains(key.as_str()));
    }
    // Status, progress, and icon downloads can change without affecting any row.
    if s.tab == Tab::Installed
        && (reload_installed || snap.installed != s.snap.installed
            || snap.found != s.snap.found || snap.apps != s.snap.apps
            || snap.tags != s.snap.tags || snap.manual != s.snap.manual)
    {
        s.installed.rows = s.backend.installed_rows(&s.installed.query);
    }
    s.snap = snap;
    Task::none()
}

fn app_icon(s: &State, url: Option<String>, name: &str, size: u32) -> Element<'static, Message> {
    if let Some(url) = url {
        let mut handles = s.icon_handles.borrow_mut();
        if !handles.contains_key(&url) {
            if let Some(icon) = s.backend.icon(&url) {
                let handle = image::Handle::from_rgba(icon.width, icon.height, (*icon.rgba).clone());
                handles.insert(url.clone(), handle);
            }
        }
        if let Some(handle) = handles.get(&url) {
            return image(handle.clone()).width(size).height(size).into();
        }
    }
    let initial = name.trim_start().chars().next().map_or_else(String::new, |c| c.to_string());
    container(text(initial).size(size / 2).color(ACCENT))
        .center(size)
        .style(|_| container::Style::default()
            .background(Color::from_rgb8(0x24, 0x2d, 0x30))
            .border(border::rounded(8)))
        .into()
}

fn chip<'a>(label: String, selected: bool, message: Message) -> iced::widget::Button<'a, Message> {
    button(text(label).size(12)).padding([3, 6])
        .style(if selected { button::primary } else { button::secondary })
        .on_press(message)
}

fn chip_strip<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    scrollable(container(content).padding(iced::Padding::default().bottom(6)))
        .direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(5).scroller_width(5)))
        .width(Fill)
        .into()
}

fn filter_bar(filter: &TagFilter, mut counts: Vec<(String, usize)>, search: bool) -> Element<'static, Message> {
    for tag in &filter.tags {
        if !counts.iter().any(|(name, _)| name == tag) {
            counts.push((tag.clone(), 0));
        }
    }
    let chips = row(counts.into_iter().map(|(tag, count)| {
        chip(format!("{tag} ({count})"), filter.tags.contains(&tag),
            Message::Filter(search, FilterAction::Toggle(tag))).into()
    })).spacing(4);
    row![
        chip(if filter.match_all { "All of these" } else { "Any of these" }.into(), false,
            Message::Filter(search, FilterAction::MatchMode)),
        chip("Clear".into(), false, Message::Filter(search, FilterAction::Clear)),
        chip_strip(chips),
    ].spacing(8).align_y(iced::Center).into()
}

fn group_editor(editor: &GroupEditor, can_save: bool) -> Element<'_, Message> {
    let save = (can_save && !editor.name.trim().is_empty()).then_some(Message::SaveGroup);
    row![
        text_input("Group name", &editor.name).size(12).width(135)
            .on_input(Message::GroupNameChanged).on_submit_maybe(save.clone()),
        button(text("Save").size(12)).on_press_maybe(save),
        chip("Cancel".into(), false, Message::CancelGroup),
    ].spacing(4).align_y(iced::Center).into()
}

fn library_bars(s: &State) -> Element<'_, Message> {
    let filter_bar = filter_bar(&s.library_filter, s.snap.tag_counts(), false);
    let mut groups = row![].spacing(6).align_y(iced::Center);
    for g in &s.snap.groups {
        let mut group = row![
            chip(g.name.clone(), s.active_group.as_ref() == Some(&g.name),
                Message::SelectGroup(g.name.clone())),
            button(text("Rename").size(11)).padding([3, 4]).style(button::text)
                .on_press(Message::OpenGroupEditor(Some(g.name.clone()))),
            tooltip(
                button(text("×").size(12)).padding([3, 4]).style(button::text)
                    .on_press(Message::DeleteGroup(g.name.clone())),
                text("Delete group").size(12), tooltip::Position::Bottom,
            ),
        ].spacing(2).align_y(iced::Center);
        if let Some(editor) = s.group_editor.as_ref().filter(|e| e.original.as_ref() == Some(&g.name)) {
            group = group.push(group_editor(editor, true));
        }
        groups = groups.push(container(group).padding(2).style(container::rounded_box));
    }
    let can_save = !s.library_filter.tags.is_empty();
    if let Some(editor) = s.group_editor.as_ref().filter(|e| e.original.is_none()) {
        groups = groups.push(group_editor(editor, can_save));
    } else if can_save {
        groups = groups.push(chip("+ Save filter as group".into(), false, Message::OpenGroupEditor(None)));
    } else if s.snap.groups.is_empty() {
        return filter_bar;
    }
    column![chip_strip(groups), filter_bar].spacing(6).into()
}

fn row_tags(s: &State, tags: &TagSet, target: TagTarget) -> Element<'static, Message> {
    let mut chips = row![].spacing(4).align_y(iced::Center);
    for tag in &tags.tags {
        let auto = tags.is_auto(tag);
        let label = text(tag.clone()).size(12);
        let label: Element<_> = if auto {
            tooltip(label.color(MUTED), text("guessed").size(12), tooltip::Position::Bottom).into()
        } else {
            label.into()
        };
        chips = chips.push(container(row![
            label,
            button(text("×").size(12)).padding([0, 3]).style(button::text)
                .on_press(Message::RemoveTag(target.clone(), tag.clone())),
        ].spacing(2).align_y(iced::Center)).padding([2, 5]).style(container::rounded_box));
    }
    if let Some(editor) = s.tag_editor.as_ref().filter(|e| e.target == target) {
        chips = chips.push(row![
            text_input("Tag", &editor.value).size(12).width(130)
                .on_input(Message::TagChanged).on_submit(Message::AddTag),
            chip("Cancel".into(), false, Message::CancelTag),
        ].spacing(4).align_y(iced::Center));
    } else {
        chips = chips.push(chip("+".into(), false, Message::OpenTagEditor(target.clone())));
    }
    chips.push(chip("Guess tags".into(), false, Message::GuessTags(target))).wrap().into()
}

fn bulk_tag_bar(value: &str, count: usize, installed: bool) -> Element<'_, Message> {
    let can_edit = count > 0 && normalize(value).is_some();
    row![
        text_input("Tag", value).width(135).on_input(move |v| Message::BulkTagChanged(installed, v)),
        button("Add tag to selected")
            .on_press_maybe(can_edit.then_some(Message::BulkTags(installed, BulkTagAction::Add))),
        button("Remove tag from selected")
            .on_press_maybe(can_edit.then_some(Message::BulkTags(installed, BulkTagAction::Remove))),
        button("Guess tags for selected")
            .on_press_maybe((count > 0).then_some(Message::BulkTags(installed, BulkTagAction::Guess))),
    ].spacing(8).align_y(iced::Center).wrap().into()
}

fn app_row<'a>(s: &State, app: &'a App) -> Element<'a, Message> {
    let key = app_id(app);
    let toggle = (!s.confirming_removal).then(|| {
        let key = key.clone();
        move |checked| Message::AppToggled(key.clone(), checked)
    });
    let latest: Element<Message> = if has_update(app) {
        text(format!("{}  ⬆ update", app.latest_version)).color(ACCENT).into()
    } else {
        text(if app.latest_version.is_empty() { "…".to_string() } else { app.latest_version.clone() }).into()
    };
    let mut actions = row![button("Check").on_press(Message::Check(key.0.clone(), key.1))].spacing(6);
    if app.latest_asset.is_some() {
        actions = actions.push(button("Download").on_press(Message::Download(key.0.clone(), key.1)));
    }
    let tags = row_tags(s, &s.snap.app_tags(app), TagTarget::App { url: key.0.clone(), os: key.1 });
    let summary = row![
        checkbox(s.app_selection.contains(&key)).on_toggle_maybe(toggle),
        button(row![
            app_icon(s, s.backend.repo_icon_url(&app.url), &app.name, 32),
            column![text(&app.name).size(15), text(&app.author).size(12).color(MUTED)],
        ].spacing(8).align_y(iced::Center))
            .style(button::text)
            .on_press(Message::Select(Some(key)))
            .width(220),
        text(Platform(app.platform).to_string()).width(80),
        text(app.installed_version.clone().unwrap_or_else(|| "—".into())).width(90),
        container(latest).width(150),
        actions,
    ]
    .spacing(10)
    .align_y(iced::Center);
    column![summary, container(tags).padding(iced::Padding::default().left(30))]
        .spacing(4).into()
}

fn app_selection_bar(s: &State) -> Element<'_, Message> {
    let count = s.app_selection.len();
    if s.confirming_removal {
        let label = if count == 1 { "Remove 1 app?".into() } else { format!("Remove {count} apps?") };
        return row![
            text(label),
            button("Remove").style(button::danger).on_press(Message::RemoveSelected),
            button("Cancel").on_press(Message::CancelRemoveSelected),
        ].spacing(8).align_y(iced::Center).into();
    }
    let updates = s.snap.apps.iter()
        .filter(|app| s.app_selection.contains(&app_id(app)) && has_update(app))
        .count();
    let selection = row![
        button("All").on_press(Message::SelectApps { updates_only: false }),
        button("None").on_press(Message::ClearApps),
        button("With updates").on_press(Message::SelectApps { updates_only: true }),
        text(format!("{count} selected")),
        button("Check selected").on_press_maybe((count > 0).then_some(Message::CheckSelected)),
        button(text(format!("Update selected ({updates})")))
            .on_press_maybe((updates > 0).then_some(Message::UpdateSelected)),
        button("Download selected").on_press_maybe((count > 0).then_some(Message::DownloadSelected)),
        button("Remove selected").style(button::danger)
            .on_press_maybe((count > 0).then_some(Message::ConfirmRemoveSelected)),
    ].spacing(8).align_y(iced::Center).wrap();
    column![selection, bulk_tag_bar(&s.app_bulk_tag, count, false)].spacing(6).into()
}

fn apps_tab(s: &State) -> Element<'_, Message> {
    let toolbar = row![
        button("⟳ Check all").on_press(Message::CheckAll),
        text_input("https://github.com/owner/repo", &s.add_url)
            .on_input(Message::AddUrlChanged)
            .on_submit(Message::AddUrl),
        button("Add").on_press(Message::AddUrl),
    ]
    .spacing(8);
    let mut shown = shown_apps(s).peekable();
    let body: Element<Message> = if s.snap.apps.is_empty() {
        text("No apps tracked yet. Find some in Search, or add a GitHub URL above.").into()
    } else if shown.peek().is_none() {
        text("No apps match the tag filter.").color(MUTED).into()
    } else {
        scrollable(column(shown.map(|app| app_row(s, app))).spacing(8))
            .height(Fill).into()
    };
    column![library_bars(s), toolbar, app_selection_bar(s), rule::horizontal(1), body]
        .spacing(10).into()
}

fn search_tab(s: &State) -> Element<'_, Message> {
    let mut counts = HashMap::new();
    let mut shown = Vec::new();
    for (i, entry) in s.results.iter().enumerate() {
        let tags = entry_tags(entry);
        if s.search_filter.matches(&tags) {
            shown.push((i, entry));
        }
        for tag in tags {
            *counts.entry(tag).or_insert(0) += 1;
        }
    }
    let mut counts: Vec<(String, usize)> = counts.into_iter().collect();
    counts.sort_by(|(a, na), (b, nb)| nb.cmp(na).then_with(|| a.cmp(b)));
    let bar = row![
        text("Platform:"),
        pick_list(PLATFORMS, Some(s.platform), Message::PlatformSelected),
        text_input("Search apps…", &s.query).on_input(Message::QueryChanged),
        text(format!("{} apps", shown.len())),
    ]
    .spacing(8)
    .align_y(iced::Center);
    let selected = s.search_selection.len();
    let selection = row![
        button("All").on_press(Message::SelectSearchResults),
        button("None").on_press(Message::ClearSearchResults),
        text(format!("{selected} selected")),
        button("Add selected").on_press_maybe((selected > 0).then_some(Message::AddSelected)),
    ].spacing(8).align_y(iced::Center);
    let items = shown.into_iter().map(|(i, e)| {
        let tracked = s.backend.is_tracked(e, s.platform.0);
        let mut title = row![text(&e.name).size(16)].spacing(6);
        if e.verified {
            title = title.push(text("✔ verified").size(12).color(ACCENT));
        }
        container(
            row![
                checkbox(!tracked && s.search_selection.contains(&e.name))
                    .on_toggle_maybe((!tracked).then(|| {
                        let name = e.name.clone();
                        move |checked| Message::SearchResultToggled(name.clone(), checked)
                    })),
                app_icon(s, s.backend.entry_icon_url(e), &e.name, 48),
                column![
                    title,
                    text(e.author.clone().unwrap_or_default()).size(12).color(MUTED),
                    text(&e.description),
                    text(e.categories.join(", ")).size(11).color(MUTED),
                ]
                .spacing(2)
                .width(Fill),
                if tracked {
                    button("Added")
                } else {
                    button("Add").on_press(Message::AddEntry(i))
                },
            ]
            .spacing(10)
            .align_y(iced::Center),
        )
        .padding(10)
        .style(container::rounded_box)
        .into()
    });
    column![
        bar,
        filter_bar(&s.search_filter, counts, true),
        selection,
        scrollable(column(items).spacing(8)).height(Fill),
    ].spacing(10).into()
}

const PROGRAM_WIDTH: Length = Length::FillPortion(2);
const REPOS_WIDTH: Length = Length::FillPortion(3);
const VERSION_WIDTH: u32 = 90;
const ACTIONS_WIDTH: u32 = 140;
const PROGRAM_CHECKBOX_WIDTH: u32 = 20;

fn origin_label(origin: SuggestionOrigin) -> &'static str {
    match origin {
        SuggestionOrigin::Installer => "from the installer's links",
        SuggestionOrigin::Catalog => "from the catalog",
        SuggestionOrigin::Homepage => "linked from its homepage",
        SuggestionOrigin::Search => "GitHub search",
    }
}

fn repo_is_tracked(p: &InstalledRow, url: &str) -> bool {
    p.tracked.iter().any(|t| {
        t.url.trim_end_matches('/').eq_ignore_ascii_case(url.trim_end_matches('/'))
    })
}

fn repo_candidate<'a>(p: &InstalledRow, suggestion: &'a RepoSuggestion) -> Element<'a, Message> {
    let mut heading = row![
        text(&suggestion.url).size(12).wrapping(text::Wrapping::WordOrGlyph).width(Fill),
    ].spacing(6).align_y(iced::Center);
    if suggestion.likely_official {
        heading = heading.push(
            container(text("likely official").size(11).color(Color::WHITE))
                .padding([2, 6])
                .style(|_| container::Style::default().background(ACCENT).border(border::rounded(8))),
        );
    }
    if !repo_is_tracked(p, &suggestion.url) {
        heading = heading.push(
            button(text("Track").size(12)).padding([2, 6])
                .on_press(Message::LinkInstalled(p.program.key.clone(), suggestion.url.clone())),
        );
    }
    let origin = origin_label(suggestion.origin);
    let metadata = suggestion.stars.map_or_else(|| origin.into(), |stars| format!("{origin} · ★ {stars}"));
    let mut info = column![heading, text(metadata).size(12).color(MUTED)].spacing(2);
    if let Some(description) = &suggestion.description {
        info = info.push(text(description).size(12).color(MUTED).wrapping(text::Wrapping::WordOrGlyph));
    }
    column![rule::horizontal(1), info].spacing(4).into()
}

fn installed_row<'a>(s: &'a State, p: &'a InstalledRow) -> Element<'a, Message> {
    let key = &p.program.key;
    let open = s.installed.candidates_for.as_ref() == Some(key);
    let mut repos = column![].spacing(6).width(REPOS_WIDTH);
    for link in &p.tracked {
        repos = repos.push(
            row![
                column![
                    text(if link.picked { "Linked" } else { "Matched by name" }).size(12).color(ACCENT),
                    text(&link.url).size(12).wrapping(text::Wrapping::WordOrGlyph),
                ].width(Fill),
                button(text("Remove").size(12)).padding([2, 6]).style(button::danger)
                    .on_press(Message::Remove(link.url.clone(), Os::current())),
            ].spacing(6).align_y(iced::Center),
        );
    }
    if p.tracked.is_empty() {
        if let Some(best) = &p.suggestion {
            repos = repos.push(column![
                text(&best.url).size(12).wrapping(text::Wrapping::WordOrGlyph),
                text(origin_label(best.origin)).size(12).color(MUTED),
            ]);
        } else {
            repos = repos.push(
                text(if p.searched { "No repo found online" } else { "No repo found" })
                    .size(12).color(MUTED),
            );
        }
    }
    if open {
        if p.suggestions.is_empty() {
            repos = repos.push(text(if p.searched { "No candidates." } else { "No candidates yet." })
                .size(12).color(MUTED));
        } else {
            repos = repos.push(column(p.suggestions.iter().map(|suggestion| repo_candidate(p, suggestion))).spacing(6));
        }
    }
    if s.installed.edit_repo_for.as_ref() == Some(key) {
        let url = s.installed.repo_url.trim();
        let link = (!url.is_empty()).then(|| Message::LinkInstalled(key.clone(), url.into()));
        repos = repos.push(
            row![
                text_input("https://github.com/owner/repo", &s.installed.repo_url)
                    .size(12)
                    .on_input(Message::RepoUrlChanged)
                    .on_submit_maybe(link.clone()),
                button(text("Link").size(12)).on_press_maybe(link),
                button(text("Cancel").size(12)).on_press(Message::CancelRepo),
            ].spacing(4).align_y(iced::Center),
        );
    }

    let mut actions = column![].spacing(4).width(ACTIONS_WIDTH);
    if let Some(best) = &p.suggestion {
        if best.likely_official && !repo_is_tracked(p, &best.url) {
            actions = actions.push(
                button(text("Track official repo").size(12))
                    .on_press(Message::LinkInstalled(key.clone(), best.url.clone())),
            );
        }
    }
    actions = actions.push(
        button(text(if p.searched { "Find again" } else { "Find repo" }).size(12))
            .on_press(Message::FindRepos(key.clone())),
    );
    if open || !p.suggestions.is_empty() {
        let label = if open { "Hide".into() } else { format!("Candidates ({})", p.suggestions.len()) };
        actions = actions.push(
            button(text(label).size(12)).on_press(Message::ToggleCandidates(key.clone())),
        );
    }
    let edit_label = if p.tracked.is_empty() { "Use another repo" } else { "Add another repo" };
    actions = actions.push(button(text(edit_label).size(12)).on_press(Message::EditRepo(key.clone())));
    if p.manual {
        actions = actions
            .push(button(text("Edit").size(12)).on_press(Message::OpenManual(Some(key.clone()))))
            .push(button(text("Remove program").size(12)).style(button::danger)
                .on_press(Message::RemoveManual(key.clone())));
    }

    let repo = p.tracked_url.as_deref().or_else(|| p.suggestion.as_ref().map(|best| best.url.as_str()));
    let icon_url = repo.and_then(|url| s.backend.repo_icon_url(url));
    let mut identity = column![
        text(&p.program.name).size(15).wrapping(text::Wrapping::WordOrGlyph),
        text(p.program.publisher.as_deref().unwrap_or_default()).size(12).color(MUTED),
    ].width(Fill);
    if p.manual {
        identity = identity.push(container(text("Manual").size(11).color(ACCENT))
            .padding([2, 6]).style(container::rounded_box));
    }
    let program = row![
        app_icon(s, icon_url, &p.program.name, 32),
        identity,
    ].spacing(8).align_y(iced::Center).width(PROGRAM_WIDTH);
    column![
        rule::horizontal(1),
        row![
            checkbox(s.installed.selection.contains(key)).size(PROGRAM_CHECKBOX_WIDTH)
                .on_toggle(|checked| Message::ProgramToggled(key.clone(), checked)),
            program,
            text(p.program.version.as_deref().unwrap_or("—")).size(13)
                .wrapping(text::Wrapping::WordOrGlyph).width(VERSION_WIDTH),
            repos,
            actions,
        ].spacing(10),
        container(row_tags(s, &p.tags, TagTarget::Program { key: key.clone() }))
            .padding(iced::Padding::default().left(30)),
    ].spacing(8).into()
}

fn manual_form(editor: &ManualEditor) -> Element<'_, Message> {
    let editing = editor.key.is_some();
    let save = (!editor.name.trim().is_empty() || (!editing && !editor.path.trim().is_empty()))
        .then_some(Message::SaveManual);
    container(column![
        row![
            text_input("Name", &editor.name).on_input(|v| Message::ManualChanged(ManualField::Name, v))
                .on_submit_maybe(save.clone()),
            text_input("Version", &editor.version).on_input(|v| Message::ManualChanged(ManualField::Version, v)),
            text_input("Publisher", &editor.publisher).on_input(|v| Message::ManualChanged(ManualField::Publisher, v)),
        ].spacing(8),
        row![
            text_input("Path", &editor.path).on_input(|v| Message::ManualChanged(ManualField::Path, v))
                .on_submit_maybe(save.clone()),
            button("Pick .exe…").on_press(Message::PickManualPath(true)),
            button("Pick folder…").on_press(Message::PickManualPath(false)),
        ].spacing(8),
        row![
            button(if editing { "Save" } else { "Add" }).on_press_maybe(save),
            button("Cancel").on_press(Message::CancelManual),
        ].spacing(8),
    ].spacing(8)).padding(8).style(container::rounded_box).into()
}

fn installed_tab(s: &State) -> Element<'_, Message> {
    let shown = shown_programs(s);
    let count = shown.clone().count();
    let find = match s.snap.finding {
        Some((done, total)) => button(text(format!("Stop finding ({done}/{total})")))
            .style(button::danger).on_press(Message::StopFinding),
        None => button("Find repos for all").on_press(Message::FindReposAll),
    };
    let toolbar = row![
        button("Rescan").on_press(Message::Rescan),
        button("Add program").on_press(Message::OpenManual(None)),
        find,
        text_input("Filter installed programs…", &s.installed.query)
            .on_input(Message::InstalledQueryChanged),
        checkbox(s.installed.with_repo).label("With a repo")
            .on_toggle(Message::WithRepoChanged),
        text(format!("{count} programs")).size(13).color(MUTED),
    ].spacing(8).align_y(iced::Center);
    let selected = s.installed.selection.len();
    let selection = row![
        button("All").on_press(Message::SelectPrograms(InstalledSelection::All)),
        button("None").on_press(Message::SelectPrograms(InstalledSelection::None)),
        button("With a repo").on_press(Message::SelectPrograms(InstalledSelection::WithRepo)),
        button("Untracked").on_press(Message::SelectPrograms(InstalledSelection::Untracked)),
        text(format!("{selected} selected")),
        button("Find repo for selected")
            .on_press_maybe((selected > 0 && s.snap.finding.is_none()).then_some(Message::FindSelected)),
        button("Track official repo for selected")
            .on_press_maybe((selected > 0).then_some(Message::TrackSelected)),
    ].spacing(8).align_y(iced::Center).wrap();
    let body: Element<Message> = if count == 0 {
        let empty = if s.installed.query.is_empty() && !s.installed.with_repo && s.library_filter.tags.is_empty() {
            "No installed programs found."
        } else {
            "No installed programs found for that filter."
        };
        text(empty).color(MUTED).into()
    } else {
        let headings = row![
            space::horizontal().width(PROGRAM_CHECKBOX_WIDTH),
            text("Program").size(13).color(MUTED).width(PROGRAM_WIDTH),
            text("Version").size(13).color(MUTED).width(VERSION_WIDTH),
            text("Repos").size(13).color(MUTED).width(REPOS_WIDTH),
            space::horizontal().width(ACTIONS_WIDTH),
        ].spacing(10);
        let items = column(shown.map(|p| installed_row(s, p))).spacing(8);
        column![headings, scrollable(items).height(Fill)].spacing(8).into()
    };
    let mut content = column![library_bars(s), toolbar].spacing(10);
    if let Some(editor) = &s.installed.manual {
        content = content.push(manual_form(editor));
    }
    content.push(selection).push(bulk_tag_bar(&s.installed.bulk_tag, selected, true))
        .push(rule::horizontal(1)).push(body).into()
}

fn detail<'a>(s: &State, app: &'a App) -> Element<'a, Message> {
    let asset = match (&app.latest_asset, &app.latest_asset_info) {
        (Some(a), Some(i)) => format!("{} ({:?}, {:?})", a.name, i.kind, i.arch),
        _ => "no file for this platform".into(),
    };
    let mut buttons = row![].spacing(6);
    if app.latest_asset.is_some() {
        buttons = buttons.push(button("⬇ Download").on_press(Message::Download(app.url.clone(), app.platform)));
    }
    buttons = buttons
        .push(button("Check").on_press(Message::Check(app.url.clone(), app.platform)))
        .push(button("Remove").style(button::danger).on_press(Message::Remove(app.url.clone(), app.platform)));
    container(
        column![
            row![
                app_icon(s, s.backend.repo_icon_url(&app.url), &app.name, 64),
                column![text(&app.name).size(22), text(format!("by {}", app.author)).color(MUTED)]
                    .width(Fill),
                button("✕").style(button::text).on_press(Message::Select(None)),
            ].spacing(8).align_y(iced::Center),
            text(&app.url).color(ACCENT).size(12),
            rule::horizontal(1),
            text(format!("Platform: {}", Platform(app.platform))),
            text(format!("Installed: {}", app.installed_version.as_deref().unwrap_or("not installed"))),
            text(format!("Latest: {}", app.latest_version)),
            text(format!(
                "Released: {}",
                app.release_date.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default()
            )),
            text(format!("Download: {asset}")),
            buttons,
            rule::horizontal(1),
            text("Changelog").size(16),
            scrollable(text(app.changelog.clone().unwrap_or_else(|| "—".into()))).height(Fill),
        ]
        .spacing(8),
    )
    .width(340)
    .padding(12)
    .style(container::rounded_box)
    .into()
}

fn view(s: &State) -> Element<'_, Message> {
    let tab_btn = |label: String, t: Tab| {
        let b = button(text(label)).on_press(Message::TabSelected(t));
        if s.tab == t { b.style(button::primary) } else { b.style(button::secondary) }
    };
    let header = row![
        text("Discoverium").size(22),
        tab_btn(format!("Apps ({})", s.snap.apps.len()), Tab::Apps),
        tab_btn("Search".into(), Tab::Search),
        tab_btn("Installed".into(), Tab::Installed),
    ]
    .spacing(12)
    .align_y(iced::Center);
    let main = match s.tab {
        Tab::Apps => apps_tab(s),
        Tab::Search => search_tab(s),
        Tab::Installed => installed_tab(s),
    };
    let selected = s
        .selected
        .as_ref()
        .and_then(|(u, o)| s.snap.apps.iter().find(|a| &a.url == u && a.platform == *o));
    let mut body = row![container(main).width(Fill)].spacing(12);
    if let Some(app) = selected {
        body = body.push(detail(s, app));
    }
    let status = text(if s.snap.busy > 0 {
        format!("Working… {}", s.snap.status)
    } else {
        s.snap.status.clone()
    })
    .size(12)
    .color(MUTED);
    column![header, rule::horizontal(1), container(body).height(Fill), status]
        .spacing(10)
        .padding(14)
        .into()
}

fn subscription(_: &State) -> Subscription<Message> {
    iced::time::every(Duration::from_millis(300)).map(|_| Message::Tick)
}

fn main() -> iced::Result {
    // One running copy per data folder; held until the app exits.
    let _instance = discoverium_platform::instance::single_instance_or_exit(&Store::default_path());
    iced::application(boot, update, view)
        .title("Discoverium (iced)")
        .subscription(subscription)
        .theme(|_: &State| Theme::Dark)
        .window_size((1100.0, 720.0))
        .run()
}
