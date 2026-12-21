//! Discoverium Desktop: iced front-end prototype (Elm architecture).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::time::Duration;

use discoverium_core::catalog::CatalogEntry;
use discoverium_core::installed::{RepoSuggestion, SuggestionOrigin};
use discoverium_core::model::App;
use discoverium_core::service::{has_update, Backend, InstalledRow, Snapshot, Store};
use discoverium_core::target::Os;
use discoverium_tray::{Tray, TrayAction};
use iced::widget::{
    button, checkbox, column, container, image, pick_list, row, rule, scrollable, space, text,
    text_input,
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
    Select(Option<(String, Os)>),
    Rescan,
    FindRepos(String),
    FindReposAll,
    StopFinding,
    InstalledQueryChanged(String),
    WithRepoChanged(bool),
    ToggleCandidates(String),
    EditRepo(String),
    RepoUrlChanged(String),
    CancelRepo,
    LinkInstalled(String, String),
}

#[derive(Default)]
struct InstalledView {
    rows: Vec<InstalledRow>,
    query: String,
    with_repo: bool,
    candidates_for: Option<String>,
    edit_repo_for: Option<String>,
    repo_url: String,
}

struct State {
    backend: Backend,
    snap: Snapshot,
    tab: Tab,
    platform: Platform,
    query: String,
    add_url: String,
    results: Vec<CatalogEntry>,
    installed: InstalledView,
    icon_handles: RefCell<HashMap<String, image::Handle>>,
    selected: Option<(String, Os)>,
    tray: Option<Tray>,
}

const ACCENT: Color = Color::from_rgb(0x1f as f32 / 255.0, 0xa1 as f32 / 255.0, 0x9a as f32 / 255.0);
const MUTED: Color = Color::from_rgb(0.55, 0.55, 0.55);

fn boot() -> State {
    let backend = Backend::new(Store::default_path());
    backend.set_installed_provider(discoverium_platform::installed::provider());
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
        installed: InstalledView::default(),
        icon_handles: RefCell::default(),
        selected: None,
        tray: discoverium_tray::create("Discoverium"),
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
            if s.selected.as_ref() == Some(&(u, o)) {
                s.selected = None;
            }
        }
        Message::Select(k) => s.selected = k,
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
    }
    let snap = s.backend.snapshot();
    // Status, progress, and icon downloads can change without affecting any row.
    if s.tab == Tab::Installed
        && (reload_installed || snap.installed != s.snap.installed
            || snap.found != s.snap.found || snap.apps != s.snap.apps)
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

fn app_row<'a>(s: &State, app: &'a App) -> Element<'a, Message> {
    let key = (app.url.clone(), app.platform);
    let latest: Element<Message> = if has_update(app) {
        text(format!("{}  ⬆ update", app.latest_version)).color(ACCENT).into()
    } else {
        text(if app.latest_version.is_empty() { "…".to_string() } else { app.latest_version.clone() }).into()
    };
    let mut actions = row![button("Check").on_press(Message::Check(key.0.clone(), key.1))].spacing(6);
    if app.latest_asset.is_some() {
        actions = actions.push(button("Download").on_press(Message::Download(key.0.clone(), key.1)));
    }
    row![
        button(row![
            app_icon(s, s.backend.repo_icon_url(&app.url), &app.name, 32),
            column![text(&app.name).size(15), text(&app.author).size(12).color(MUTED)],
        ].spacing(8).align_y(iced::Center))
            .style(button::text)
            .on_press(Message::Select(Some(key.clone())))
            .width(220),
        text(Platform(app.platform).to_string()).width(80),
        text(app.installed_version.clone().unwrap_or_else(|| "—".into())).width(90),
        container(latest).width(150),
        actions,
    ]
    .spacing(10)
    .align_y(iced::Center)
    .into()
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
    let body: Element<Message> = if s.snap.apps.is_empty() {
        text("No apps tracked yet. Find some in Search, or add a GitHub URL above.").into()
    } else {
        scrollable(column(s.snap.apps.iter().map(|app| app_row(s, app))).spacing(8))
            .height(Fill).into()
    };
    column![toolbar, rule::horizontal(1), body].spacing(10).into()
}

fn search_tab(s: &State) -> Element<'_, Message> {
    let bar = row![
        text("Platform:"),
        pick_list(PLATFORMS, Some(s.platform), Message::PlatformSelected),
        text_input("Search apps…", &s.query).on_input(Message::QueryChanged),
        text(format!("{} apps", s.results.len())),
    ]
    .spacing(8)
    .align_y(iced::Center);
    let items = s.results.iter().enumerate().map(|(i, e)| {
        let tracked = s.backend.is_tracked(e, s.platform.0);
        let mut title = row![text(&e.name).size(16)].spacing(6);
        if e.verified {
            title = title.push(text("✔ verified").size(12).color(ACCENT));
        }
        container(
            row![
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
    column![bar, scrollable(column(items).spacing(8)).height(Fill)].spacing(10).into()
}

const PROGRAM_WIDTH: Length = Length::FillPortion(2);
const REPOS_WIDTH: Length = Length::FillPortion(3);
const VERSION_WIDTH: u32 = 90;
const ACTIONS_WIDTH: u32 = 140;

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

    let repo = p.tracked_url.as_deref().or_else(|| p.suggestion.as_ref().map(|best| best.url.as_str()));
    let icon_url = repo.and_then(|url| s.backend.repo_icon_url(url));
    let program = row![
        app_icon(s, icon_url, &p.program.name, 32),
        column![
            text(&p.program.name).size(15).wrapping(text::Wrapping::WordOrGlyph),
            text(p.program.publisher.as_deref().unwrap_or_default()).size(12).color(MUTED),
        ].width(Fill),
    ].spacing(8).align_y(iced::Center).width(PROGRAM_WIDTH);
    column![
        rule::horizontal(1),
        row![
            program,
            text(p.program.version.as_deref().unwrap_or("—")).size(13)
                .wrapping(text::Wrapping::WordOrGlyph).width(VERSION_WIDTH),
            repos,
            actions,
        ].spacing(10),
    ].spacing(8).into()
}

fn installed_tab(s: &State) -> Element<'_, Message> {
    let shown = s.installed.rows.iter().filter(|p| {
        !s.installed.with_repo || !p.suggestions.is_empty() || !p.tracked.is_empty()
    });
    let count = shown.clone().count();
    let find = match s.snap.finding {
        Some((done, total)) => button(text(format!("Stop finding ({done}/{total})")))
            .style(button::danger).on_press(Message::StopFinding),
        None => button("Find repos for all").on_press(Message::FindReposAll),
    };
    let toolbar = row![
        button("Rescan").on_press(Message::Rescan),
        find,
        text_input("Filter installed programs…", &s.installed.query)
            .on_input(Message::InstalledQueryChanged),
        checkbox(s.installed.with_repo).label("With a repo")
            .on_toggle(Message::WithRepoChanged),
        text(format!("{count} programs")).size(13).color(MUTED),
    ].spacing(8).align_y(iced::Center);
    let body: Element<Message> = if count == 0 {
        let empty = if s.installed.query.is_empty() && !s.installed.with_repo {
            "No installed programs found."
        } else {
            "No installed programs found for that filter."
        };
        text(empty).color(MUTED).into()
    } else {
        let headings = row![
            text("Program").size(13).color(MUTED).width(PROGRAM_WIDTH),
            text("Version").size(13).color(MUTED).width(VERSION_WIDTH),
            text("Repos").size(13).color(MUTED).width(REPOS_WIDTH),
            space::horizontal().width(ACTIONS_WIDTH),
        ].spacing(10);
        let items = column(shown.map(|p| installed_row(s, p))).spacing(8);
        column![headings, scrollable(items).height(Fill)].spacing(8).into()
    };
    column![toolbar, rule::horizontal(1), body].spacing(10).into()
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
    iced::application(boot, update, view)
        .title("Discoverium (iced)")
        .subscription(subscription)
        .theme(|_: &State| Theme::Dark)
        .window_size((1100.0, 720.0))
        .run()
}
