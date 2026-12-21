//! Discoverium Desktop: iced front-end prototype (Elm architecture).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fmt;
use std::time::Duration;

use discoverium_core::catalog::CatalogEntry;
use discoverium_core::model::App;
use discoverium_core::service::{has_update, Backend, Snapshot, Store};
use discoverium_core::target::Os;
use discoverium_tray::{Tray, TrayAction};
use iced::widget::{button, column, container, pick_list, row, rule, scrollable, space, text, text_input};
use iced::{Color, Element, Fill, Subscription, Task, Theme};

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
}

struct State {
    backend: Backend,
    snap: Snapshot,
    tab: Tab,
    platform: Platform,
    query: String,
    add_url: String,
    results: Vec<CatalogEntry>,
    selected: Option<(String, Os)>,
    tray: Option<Tray>,
}

const ACCENT: Color = Color::from_rgb(0x1f as f32 / 255.0, 0xa1 as f32 / 255.0, 0x9a as f32 / 255.0);
const MUTED: Color = Color::from_rgb(0.55, 0.55, 0.55);

fn boot() -> State {
    let backend = Backend::new(Store::default_path());
    if let Ok(list) = discoverium_platform::installed::list() {
        backend.update_apps(|apps| {
            discoverium_platform::installed::apply_detected(apps, &list);
        });
    }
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
        selected: None,
        tray: discoverium_tray::create("Discoverium"),
    }
}

fn update(s: &mut State, msg: Message) -> Task<Message> {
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
            s.snap = s.backend.snapshot();
        }
        Message::TabSelected(t) => s.tab = t,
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
            s.selected = None;
        }
        Message::Select(k) => s.selected = k,
    }
    s.snap = s.backend.snapshot();
    Task::none()
}

fn app_row(app: &App) -> Element<'_, Message> {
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
        button(column![text(&app.name).size(15), text(&app.author).size(12).color(MUTED)])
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
        scrollable(column(s.snap.apps.iter().map(app_row)).spacing(8)).height(Fill).into()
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
            .align_y(iced::Center),
        )
        .padding(10)
        .style(container::rounded_box)
        .into()
    });
    column![bar, scrollable(column(items).spacing(8)).height(Fill)].spacing(10).into()
}

fn detail(app: &App) -> Element<'_, Message> {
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
            row![text(&app.name).size(22), space::horizontal(), button("✕").style(button::text).on_press(Message::Select(None))],
            text(format!("by {}", app.author)).color(MUTED),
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
    ]
    .spacing(12)
    .align_y(iced::Center);
    let main = match s.tab {
        Tab::Apps => apps_tab(s),
        Tab::Search => search_tab(s),
    };
    let selected = s
        .selected
        .as_ref()
        .and_then(|(u, o)| s.snap.apps.iter().find(|a| &a.url == u && a.platform == *o));
    let mut body = row![container(main).width(Fill)].spacing(12);
    if let Some(app) = selected {
        body = body.push(detail(app));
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
