use super::*;
use iced::keyboard::key::Named;
use iced::widget::column;
use iced::widget::{slider, stack};
use std::sync::mpsc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice(pub String, pub String);

impl From<(String, String)> for Choice {
    fn from((value, label): (String, String)) -> Self {
        Self(value, label)
    }
}

impl fmt::Display for Choice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.1)
    }
}

#[derive(Clone)]
pub enum SourceMessage {
    Draft(&'static str, String),
    Show(&'static str),
    Save(&'static str),
    Remove(&'static str),
    Test,
    ProxyDraft(String),
    SaveProxy,
    AccentPicker,
}

#[derive(Default)]
pub struct SettingsState {
    drafts: HashMap<&'static str, String>,
    visible: HashSet<&'static str>,
    messages: HashMap<&'static str, (bool, String)>,
    proxy: Option<String>,
    test: Option<mpsc::Receiver<(bool, String)>>,
    picker: bool,
    pub ignore_menu: Option<AppId>,
}

pub fn tick(s: &mut State) {
    if let Some(receiver) = &s.settings.test {
        match receiver.try_recv() {
            Ok(result) => {
                s.settings.messages.insert("github-creds", result);
                s.settings.test = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => s.settings.test = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
}

pub fn update(s: &mut State, msg: SourceMessage) {
    let state = &mut s.settings;
    match msg {
        SourceMessage::Draft(key, value) => {
            state.drafts.insert(key, value);
        }
        SourceMessage::Show(key) => {
            if !state.visible.remove(key) {
                state.visible.insert(key);
            }
        }
        SourceMessage::Save(key) => {
            let Some(value) = state
                .drafts
                .get(key)
                .map(|v| v.trim())
                .filter(|v| !v.is_empty())
            else {
                return;
            };
            let result = if value.chars().any(|c| c.is_whitespace() || c.is_control()) {
                (
                    false,
                    "A token has no spaces in it; check what was pasted".into(),
                )
            } else if s.backend.set_source_token(key, Some(value)).is_ok() {
                state.drafts.remove(key);
                state.visible.remove(key);
                (true, "Saved in Credential Manager.".into())
            } else {
                (
                    false,
                    "Couldn't save the token in Credential Manager.".into(),
                )
            };
            state.messages.insert(key, result);
        }
        SourceMessage::Remove(key) => {
            let result = if s.backend.set_source_token(key, None).is_ok() {
                (true, "Removed.".into())
            } else {
                (false, "Couldn't remove the saved token.".into())
            };
            state.messages.insert(key, result);
        }
        SourceMessage::Test if state.test.is_none() => {
            let draft = state
                .drafts
                .get("github-creds")
                .map(|v| v.trim())
                .filter(|v| !v.is_empty())
                .map(str::to_owned);
            let typed = draft.is_some();
            let (send, receive) = mpsc::channel();
            state.test = Some(receive);
            s.backend.test_github_token_then(draft, move |result| {
                let result = match result {
                    Ok(limit) => (true, shared::rate_limit_text(&limit, typed)),
                    Err(_) => (false, "Couldn't test the GitHub token.".into()),
                };
                let _ = send.send(result);
            });
        }
        SourceMessage::Test => {}
        SourceMessage::ProxyDraft(value) => state.proxy = Some(value),
        SourceMessage::SaveProxy => {
            if let Some(value) = &state.proxy {
                let result = match s.backend.set_github_proxy(value) {
                    Ok(()) => {
                        state.proxy = None;
                        (true, "Saved.".into())
                    }
                    Err(e) => (false, e.to_string()),
                };
                state.messages.insert("proxy", result);
            }
        }
        SourceMessage::AccentPicker => state.picker = !state.picker,
    }
}

pub fn navigate(s: &State, key: Named) {
    let sections: Vec<_> =
        matching_sections(s, shared::settings_collapsed(&s.snap.ui, s.width)).collect();
    if sections.is_empty() {
        return;
    }
    let current = shared::settings_section(&s.snap.ui);
    let i = sections
        .iter()
        .position(|section| section.key == current)
        .unwrap_or_default();
    let next = match key {
        Named::ArrowUp => (i + sections.len() - 1) % sections.len(),
        Named::ArrowDown => (i + 1) % sections.len(),
        Named::Home => 0,
        Named::End => sections.len() - 1,
        _ => return,
    };
    let key = sections[next].key;
    set_ui(
        s,
        "settings_section",
        if key == "updates" {
            Value::Null
        } else {
            key.into()
        },
    );
}

pub fn glyph(s: &State, name: &str, color: &str, size: u32) -> Element<'static, Message> {
    let key = format!("settings:{name}:{color}");
    let mut handles = s.icon_handles.borrow_mut();
    if let Some(handle) = handles.get(&key) {
        return image(handle.clone()).width(size).height(size).into();
    }
    // Iced's SVG feature needs uncached dependencies. Rasterize the shared paths at 3x.
    let path = match name {
        "dropdown-triangle" => Some("M4 8h16l-8 9z"),
        "dropdown-chevron" => Some("M3 8l2-2 7 7 7-7 2 2-9 9z"),
        "dropdown-double" => {
            Some("M6 9l6-6 6 6-1.5 1.5L12 6l-4.5 4.5z M6 15l1.5-1.5L12 18l4.5-4.5L18 15l-6 6z")
        }
        "dropdown-narrow" => Some("M5 9l1.5-1.5 5.5 5.5 5.5-5.5L19 9l-7 7z"),
        _ => None,
    };
    let svg = path.map_or_else(|| shared::icon_svg(name, color), |d| {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><path fill="{color}" d="{d}"/></svg>"#)
    });
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default())
        .expect("shared Material icon");
    let mut pixmap = resvg::tiny_skia::Pixmap::new(72, 72).expect("24px Material icon at 3x");
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(3.0, 3.0),
        &mut pixmap.as_mut(),
    );
    let rgba: Vec<_> = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let c = pixel.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    let handle = image::Handle::from_rgba(72, 72, rgba);
    handles.insert(key, handle.clone());
    image(handle).width(size).height(size).into()
}

pub fn view(s: &State) -> Element<'_, Message> {
    let current = shared::settings_section(&s.snap.ui);
    let collapsed = shared::settings_collapsed(&s.snap.ui, s.width);
    let narrow = s.width < shared::SETTINGS_NARROW_PX;
    let scale = s.look.scale;
    let mut flagged = Vec::new();
    let mut ignored = Vec::new();
    for app in &s.snap.apps {
        let report = health::report_now(app, &s.snap.ui);
        if !report.hidden {
            if report.has_issues() {
                flagged.push((app, report));
            } else if report.ignored {
                ignored.push(app);
            }
        }
    }
    flagged.sort_by(|(a, _), (b, _)| a.name.cmp(&b.name));
    ignored.sort_by(|a, b| a.name.cmp(&b.name));
    let width = if collapsed {
        scale.pane_collapsed
    } else {
        scale.pane
    };
    let inset = if collapsed {
        scale.gap / 2.0
    } else {
        scale.pad * 0.75
    };
    let mut pane = column![].spacing(scale.gap / 4.0);
    if !collapsed {
        pane = pane.push(
            container(
                look::search_input(s, "Search settings", &s.settings_query, true)
                    .on_input(Message::SettingsQuery),
            )
            .padding(iced::Padding::default().bottom(scale.gap)),
        );
    }
    let mut previous_group = "";
    for section in matching_sections(s, collapsed) {
        let group = match section.key {
            "updates" | "health" => "Updates",
            "sources" => "Accounts",
            "appearance" => "Personalization",
            _ => "Discoverium",
        };
        if !collapsed && group != previous_group {
            pane = pane.push(
                container(
                    look::semibold(s, group)
                        .size(scale.font_small)
                        .color(color(s.look.palette.muted)),
                )
                .padding(iced::Padding::default().top(scale.gap).left(scale.gap)),
            );
            previous_group = group;
        }

        let active = current == section.key;
        let (mut fill, _, radius) = look::nav_indicator(s, active);
        let mut ink = s.look.palette.text;
        if active && look::liquid(s) && !s.look.color_use.icons {
            fill = color(&s.look.accent);
            ink = s.look.on_accent;
        } else if active && look::material(s) {
            ink = &s.look.roles.on_secondary_container;
        }
        let icon_ink = look::category_ink(s, section.key);
        let icon = glyph(s, section.icon, &icon_ink, scale.icon as u32);
        let count = (section.key == "health" && !flagged.is_empty()).then_some(flagged.len());
        let icon = if let Some(count) = count {
            stack![
                container(icon).center(scale.icon_large + scale.gap),
                container(badge(s, count.to_string(), true))
                    .align_right(scale.icon_large + scale.gap)
                    .align_bottom(scale.icon_large + scale.gap),
            ]
            .into()
        } else {
            container(icon)
                .center_x(scale.icon_large + scale.gap)
                .into()
        };
        let label = count.map_or_else(
            || section.name.into(),
            |n| format!("{}, {n} flagged", section.name),
        );
        pane = pane.push(tip(
            s,
            pane_button(
                s,
                icon,
                (!collapsed).then_some(section.name),
                active,
                fill,
                ink,
                radius,
            )
            .on_press(Message::Settings(section.key)),
            label,
        ));
    }
    let help = if narrow {
        "The window is too narrow for names"
    } else if collapsed {
        "Show category names"
    } else {
        "Icons only"
    };
    let switch = look::switch(
        s,
        collapsed,
        (!narrow).then_some(Message::SetUi(
            "settings_collapsed",
            if collapsed { Value::Null } else { true.into() },
        )),
    );
    let toggle = tip(
        s,
        container(if collapsed {
            switch
        } else {
            row![switch, text(s, "Icons only")]
                .spacing(scale.gap)
                .align_y(iced::Center)
                .into()
        })
        .center_y(scale.pane_item)
        .padding([0.0, scale.gap / 2.0]),
        help,
    );
    let sidebar = column![scrollable(pane).height(Fill), toggle].padding([0.0, inset]);
    let name = shared::SETTINGS_SECTIONS
        .iter()
        .find(|section| section.key == current)
        .map_or("Updates", |section| section.name);
    let content: Element<_> = match current {
        "health" => health_settings(s, flagged, ignored),
        "sources" => sources(s),
        "appearance" => appearance(s),
        "about" => column![
            text(s, shared::ABOUT_TEXT),
            muted(s, shared::ABOUT_NOTE),
            muted(s, format!("Build {}", discoverium_platform::BUILD)),
            muted(s, shared::ICON_LICENCE),
        ]
        .spacing(scale.gap)
        .into(),
        _ => column![
            heading(s, "Versions"),
            setting_row(
                s,
                "Show pre-releases (betas, release candidates) in version lists",
                setting_toggle(s, ui_bool(s, "show_prereleases"), |on| Message::SetUi(
                    "show_prereleases",
                    on.into()
                ))
            ),
            container(heading(s, shared::CLOSE_TO_TRAY_HEADING))
                .padding(iced::Padding::default().top(scale.section_gap - scale.gap)),
            setting_row(
                s,
                shared::CLOSE_TO_TRAY_LABEL,
                setting_toggle(s, shared::close_to_tray(&s.snap.ui), |on| Message::SetUi(
                    shared::CLOSE_TO_TRAY,
                    on.into()
                ))
            ),
            muted(s, shared::CLOSE_TO_TRAY_NOTE).size(s.look.scale.font_small),
        ]
        .spacing(scale.gap)
        .into(),
    };
    let title = look::semibold(s, name).size(scale.font_page);
    let body = column![title, content]
        .spacing(scale.pad)
        .padding([0.0, scale.pad])
        .width(Fill)
        .max_width(760);
    let skin = if look::liquid(s) {
        chrome_skin(s)
    } else {
        container::Style::default()
    };
    row![
        container(sidebar)
            .width(width)
            .height(Fill)
            .style(move |_| skin),
        scrollable(body).width(Fill).height(Fill),
    ]
    .into()
}

fn matching_sections(
    s: &State,
    collapsed: bool,
) -> impl Iterator<Item = &'static shared::SettingsSection> {
    let query = s.settings_query.trim().to_lowercase();
    shared::SETTINGS_SECTIONS
        .iter()
        .filter(move |section| collapsed || section.name.to_lowercase().contains(&query))
}

fn pane_button<'a>(
    s: &State,
    icon: Element<'a, Message>,
    label: Option<&'a str>,
    active: bool,
    fill: Color,
    ink: &str,
    radius: f32,
) -> controls::Button<'a> {
    let scale = s.look.scale;
    let body = if let Some(label) = label {
        let label = if active {
            look::semibold(s, label)
        } else {
            text(s, label)
        };
        let content = row![icon, label].spacing(scale.gap).align_y(iced::Center);
        container(content)
            .width(Fill)
            .center_y(Fill)
            .padding([0.0, scale.gap / 2.0])
    } else {
        container(icon).center(Fill)
    };
    button(s, look::nav_marker(s, body.into(), active))
        .width(Fill)
        .height(scale.pane_item)
        .padding(0)
        .style(look::paint(fill, color(ink), radius, None))
}

fn heading<'a>(s: &State, label: impl text_widget::IntoFragment<'a>) -> iced::widget::Text<'a> {
    let heading = bold(s, label);
    if look::material(s) {
        heading.color(color(&s.look.roles.primary))
    } else {
        heading
    }
}

fn health_settings<'a>(
    s: &'a State,
    flagged: Vec<(&'a App, health::Report)>,
    ignored: Vec<&'a App>,
) -> Element<'a, Message> {
    let gap = s.look.scale.gap;
    let ui = &s.snap.ui;
    let mut body = column![muted(s, shared::HEALTH_INTRO)].spacing(gap);
    let mut controls = column![];
    for (index, check) in shared::HEALTH_CHECKS.iter().enumerate() {
        let control: Element<_> = if check.options.is_empty() {
            setting_toggle(s, shared::health_bool(ui, check), |on| {
                Message::SetUi(check.global, on.into())
            })
        } else {
            let options: Vec<_> = check
                .options
                .iter()
                .map(|n| Choice(n.to_string(), shared::health_unit(*n, check.unit)))
                .collect();
            let value = shared::health_number(ui, check);
            let selected = Choice(value.to_string(), shared::health_unit(value, check.unit));
            pick_list(s, options, Some(selected), |c| {
                Message::SetUi(
                    check.global,
                    c.0.parse::<i64>().expect("numeric choice").into(),
                )
            })
            .into()
        };
        let line = setting_line(s, check.label, control);
        if index > 0 {
            controls = controls.push(look::hairline(s, 0));
        }
        controls = controls.push(line);
    }
    for (key, label) in [
        (health::SHOW_INDICATOR, "Show an indicator in the app list"),
        (health::HIDE_NON_INSTALLED, "Hide non-installed apps"),
    ] {
        let line = setting_line(
            s,
            label,
            setting_toggle(s, health::global_bool(ui, key), move |on| {
                Message::SetUi(key.0, on.into())
            }),
        );
        controls = controls.push(look::hairline(s, 0)).push(line);
    }
    body = body
        .push(heading(s, "Checks"))
        .push(look::card(s, controls));
    if flagged.is_empty() && ignored.is_empty() {
        body = body.push(muted(s, "No update health issues detected."));
    }
    if !flagged.is_empty() {
        let ids = flagged.iter().map(|(app, _)| app_id(app)).collect();
        body = body.push(
            row![
                bold(s, format!("Detected apps ({})", flagged.len())).size(s.look.scale.font_title),
                tip(
                    s,
                    button(s, text(s, "Ignore all for this version"))
                        .on_press(Message::HealthIgnore(ids, HealthIgnore::Version)),
                    "Hide these warnings until each app's latest version changes"
                ),
            ]
            .spacing(gap)
            .align_y(iced::Center)
            .wrap(),
        );
    }
    for (app, report) in flagged {
        let id = app_id(app);
        let version = if app.latest_version.is_empty() {
            "…"
        } else {
            &app.latest_version
        };
        let mut info = column![
            bold(s, &app.name),
            muted(s, format!("{} · {version}", app.author))
        ]
        .width(Fill);
        for label in report.labels {
            info = info.push(text(s, format!("• {label}")));
        }
        let mut card = column![row![
            app_icon(
                s,
                s.backend.repo_icon_url(&app.url),
                &app.name,
                s.look.scale.icon_large as u32
            ),
            info,
        ]
        .spacing(gap)
        .align_y(iced::Center)]
        .spacing(gap);
        let actions = row![
            button(s, text(s, "Details")).on_press(Message::Select(Some(id.clone()))),
            button(s, text(s, "Ignore…")).on_press(Message::HealthMenu(id.clone())),
        ]
        .spacing(gap);
        card = card.push(actions);
        if s.settings.ignore_menu.as_ref() == Some(&id) {
            card = card.push(
                row![
                    tip(
                        s,
                        button(s, text(s, "Ignore for this version")).on_press(
                            Message::HealthIgnore(vec![id.clone()], HealthIgnore::Version)
                        ),
                        "Hide these warnings until the latest version changes"
                    ),
                    button(s, text(s, "Ignore permanently"))
                        .style(button_skin(s, ButtonKind::Danger))
                        .on_press(Message::HealthIgnore(vec![id], HealthIgnore::Always)),
                ]
                .spacing(gap)
                .wrap(),
            );
        }
        body = body.push(look::card(s, card).padding(s.look.scale.pad));
    }
    if !ignored.is_empty() {
        body = body.push(
            bold(s, format!("Ignored apps ({})", ignored.len())).size(s.look.scale.font_title),
        );
    }
    for app in ignored {
        body = body.push(panel(
            s,
            row![
                app_icon(
                    s,
                    s.backend.repo_icon_url(&app.url),
                    &app.name,
                    s.look.scale.icon_large as u32
                ),
                column![
                    bold(s, &app.name),
                    muted(
                        s,
                        if app.health.enabled {
                            "Ignored for the current version"
                        } else {
                            "Ignored permanently"
                        }
                    ),
                ]
                .width(Fill),
                button(s, text(s, "Restore")).on_press(Message::HealthIgnore(
                    vec![app_id(app)],
                    HealthIgnore::Watch
                )),
            ]
            .spacing(gap)
            .align_y(iced::Center),
            false,
        ));
    }
    body.into()
}

fn sources(s: &State) -> Element<'_, Message> {
    use SourceMessage::*;
    let gap = s.look.scale.gap;
    let state = &s.settings;
    let scale = s.look.scale;
    let nav_width = if shared::settings_collapsed(&s.snap.ui, s.width) {
        scale.pane_collapsed
    } else {
        scale.pane
    };
    let fields_width = main_width(s).min(nav_width + 760.0) - nav_width - 2.0 * scale.pad - 12.0;
    let mut body = column![muted(s, shared::SOURCES_INTRO)].spacing(gap + 4.0);
    if let Some(error) = &s.snap.sources.secrets_error {
        body = body.push(text(s, error).color(color(s.look.palette.danger_text)));
    }
    for spec in &shared::SOURCE_TOKENS {
        let key = spec.key;
        let is_set = shared::token_is_set(&s.snap.sources, key);
        let showing = state.visible.contains(key);
        let draft = state.drafts.get(key).map_or("", String::as_str);
        let save = (!draft.trim().is_empty()).then_some(Message::Source(Save(key)));
        let mut controls = row![
            tip(
                s,
                button(s, text(s, if showing { "Hide" } else { "Show" }))
                    .on_press(Message::Source(Show(key))),
                if showing {
                    "Hide what you typed"
                } else {
                    "Show what you typed"
                }
            ),
            button(s, text(s, "Save"))
                .style(button_skin(s, ButtonKind::Primary))
                .on_press_maybe(save.clone()),
        ]
        .spacing(gap);
        if spec.testable {
            let testing = state.test.is_some();
            controls = controls.push(tip(s, button(s, text(s, if testing { "Testing…" } else { "Test" }))
                .on_press_maybe((!testing).then_some(Message::Source(Test))),
                "Ask GitHub how many requests are left with this token (the typed one, or the saved one)"));
        }
        controls = controls.push(
            button(s, text(s, "Remove"))
                .style(button_skin(s, ButtonKind::Danger))
                .on_press_maybe(is_set.then_some(Message::Source(Remove(key)))),
        );
        let input = text_input(
            s,
            if is_set {
                "Saved. Type a new one to replace it"
            } else {
                "Paste a token"
            },
            draft,
        )
        .font(look::notes_font())
        .secure(!showing)
        .on_input(move |v| Message::Source(Draft(key, v)))
        .on_submit_maybe(save);
        let fields: Element<_> = if fields_width >= 430.0 {
            row![input, controls]
                .spacing(gap)
                .align_y(iced::Center)
                .into()
        } else {
            column![input, controls.wrap()].spacing(gap).into()
        };
        let mut card = column![
            row![
                bold(s, spec.name),
                badge(s, if is_set { "set" } else { "not set" }, !is_set)
            ]
            .spacing(gap),
            fields,
            linked_text(
                s,
                format!("{} ", spec.note),
                "How to create one",
                spec.help.into(),
                scale.font_small
            ),
        ]
        .spacing(gap);
        if let Some((ok, message)) = state.messages.get(key) {
            card = card.push(feedback(s, *ok, message));
        }
        body = body.push(card);
    }
    let save = state.proxy.is_some().then_some(Message::Source(SaveProxy));
    let mut proxy = column![
        bold(s, "GitHub request proxy"),
        row![
            text_input(
                s,
                "gh-proxy.com (leave empty for none)",
                state
                    .proxy
                    .as_deref()
                    .unwrap_or(&s.snap.sources.gh_req_prefix)
            )
            .font(look::notes_font())
            .on_input(|v| Message::Source(ProxyDraft(v)))
            .on_submit_maybe(save.clone()),
            button(s, text(s, "Save"))
                .style(button_skin(s, ButtonKind::Primary))
                .on_press_maybe(save),
        ]
        .spacing(gap)
        .align_y(iced::Center),
        muted(s, shared::PROXY_NOTE).size(s.look.scale.font_small),
    ]
    .spacing(gap);
    if let Some((ok, message)) = state.messages.get("proxy") {
        proxy = proxy.push(feedback(s, *ok, message));
    }
    body.push(look::card(s, proxy).padding(scale.pad)).into()
}

fn feedback<'a>(s: &State, ok: bool, message: &'a str) -> iced::widget::Text<'a> {
    text(s, message)
        .size(s.look.scale.font_small)
        .color(color(if ok {
            &s.look.accent_text
        } else {
            s.look.palette.danger_text
        }))
}

fn appearance(s: &State) -> Element<'_, Message> {
    let gap = s.look.scale.gap;
    let active = s
        .snap
        .ui
        .get("theme")
        .and_then(Value::as_str)
        .unwrap_or("system");
    let scale = s.look.scale;
    let mut styles = row![].spacing(gap);
    for style in shared::STYLES {
        let content = column![
            bold(s, style.name),
            muted(s, style.note).size(s.look.scale.font_small)
        ]
        .spacing(gap / 2.0);
        styles = styles.push(
            choice_card(s, content, style.key == s.look.style.key)
                .width(scale.pane * 0.73)
                .on_press(Message::SetUi("style", style.key.into())),
        );
    }
    let mut themes = row![].spacing(gap);
    for theme in &shared::THEMES {
        let resolved = shared::resolve_theme(Some(theme.key), s.windows_dark);
        let p = shared::palette(resolved);
        let swatches = row([p.bg, p.btn, p.text, p.accent]
            .map(|hex| swatch(hex, scale.control + scale.gap / 4.0, scale.control)));
        let mut card = column![swatches, bold(s, theme.name)].spacing(gap / 2.0);
        if !theme.note.is_empty() {
            card = card.push(muted(s, theme.note).size(s.look.scale.font_small));
        }
        themes = themes.push(
            choice_card(s, card, active == theme.key)
                .width(scale.pane - 4.0 * scale.pad)
                .height(scale.row * 2.0 + scale.gap / 2.0)
                .on_press(Message::SetUi("theme", theme.key.into())),
        );
    }
    let mut accents = row![].spacing(gap).align_y(iced::Center);
    let saved = s.snap.ui.get("accent").and_then(Value::as_str);
    let active_accent = saved.unwrap_or(&s.look.accent);
    for hex in shared::ACCENT_PRESETS {
        accents = accents.push(accent_swatch(
            s,
            hex,
            active_accent.eq_ignore_ascii_case(hex),
            hex,
            Message::SetUi("accent", hex.into()),
        ));
    }
    let custom = saved.is_some()
        && !shared::ACCENT_PRESETS
            .iter()
            .any(|hex| active_accent.eq_ignore_ascii_case(hex));
    accents = accents
        .push(accent_swatch(
            s,
            active_accent,
            custom,
            "Pick any color",
            Message::Source(SourceMessage::AccentPicker),
        ))
        .push(
            button(s, text(s, "Reset to the theme's color")).on_press_maybe(
                s.snap
                    .ui
                    .contains_key("accent")
                    .then_some(Message::SetUi("accent", Value::Null)),
            ),
        );
    let mut body = column![
        heading(s, shared::STYLE_HEADING),
        styles.wrap(),
        muted(s, shared::STYLE_NOTE).size(s.look.scale.font_small),
        colors(s),
        appearance_preview(s),
        heading(s, "Theme"),
        themes.wrap(),
        heading(s, "Accent color"),
        accents.wrap()
    ]
    .spacing(gap);
    if s.settings.picker {
        let accent = saved.unwrap_or(&s.look.accent);
        let (r, g, b) = shared::parse_hex(accent).expect("validated accent color");
        let components = [r, g, b];
        let mut picker = column![muted(s, accent)].spacing(gap);
        for (i, (label, value)) in ["Red", "Green", "Blue"]
            .into_iter()
            .zip(components)
            .enumerate()
        {
            let change = move |value| {
                let mut rgb = components;
                rgb[i] = value;
                Message::SetUi(
                    "accent",
                    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]).into(),
                )
            };
            let track = slider(0..=255, value, change)
                .height(scale.icon_large)
                .width(scale.pane - 3.0 * scale.pad);
            let track = controls::step_control(
                track.into(),
                controls::focus_color(s),
                Some(change(value.saturating_sub(1))),
                Some(change(value.saturating_add(1))),
            );
            picker = picker.push(
                row![
                    text(s, label).width(scale.pane_collapsed),
                    track,
                    text(s, value.to_string()),
                ]
                .spacing(gap)
                .align_y(iced::Center),
            );
        }
        body = body.push(panel(s, picker, false));
    }
    body.push(muted(s, "Text on accent-colored buttons switches between black and white, whichever is easier to read."))
        .push(heading(s, "Layout"))
        .push(setting_row(s, "Compact: smaller spacing and icons, more rows on screen",
            setting_toggle(s, s.look.compact, |on| Message::SetUi("compact", on.into()))))
        .into()
}

fn colors(s: &State) -> Element<'_, Message> {
    let scale = s.look.scale;
    let mode = s.look.color;
    let cards = row(shared::COLORS.map(|choice| {
        let content = column![bold(s, choice.name), muted(s, choice.note)].spacing(scale.gap / 2.0);
        choice_card(s, content, mode == choice.key)
            .width(scale.pane * 0.73)
            .on_press(Message::ColorPreset(choice.key))
            .into()
    }))
    .spacing(scale.gap)
    .wrap();
    let use_color = shared::color_use(&s.snap.ui);
    let custom = mode == "custom";
    let mut switches = column![];
    for (i, (key, name, note)) in shared::COLOR_ELEMENTS.into_iter().enumerate() {
        if i > 0 {
            switches = switches.push(look::hairline(s, scale.pad as u16));
        }
        let checked = use_color.get(key);
        // Under Minimal or Vibrant the switches show the preset and can't change.
        let control = look::switch(s, checked, custom.then_some(Message::ColorElement(key, !checked)));
        let label = column![text(s, name), muted(s, note)].spacing(2).width(Fill);
        let line = row![label, control].spacing(scale.gap).align_y(iced::Center).padding([scale.gap, scale.pad]);
        switches = switches.push(line);
    }
    column![
        heading(s, shared::COLOR_HEADING),
        cards,
        heading(s, shared::COLOR_USE_HEADING),
        muted(s, if custom { "Each switch is saved as you change it." } else { "Pick Custom to choose each one." }),
        look::card(s, switches),
    ]
    .spacing(scale.gap)
    .into()
}

fn appearance_preview(s: &State) -> Element<'_, Message> {
    use look::{status_badge, BadgeKind};
    let scale = s.look.scale;
    let sample = |label, kind| {
        button(s, text(s, label))
            .style(button_skin(s, kind))
            .on_press(Message::Preview)
    };
    let checked = |selected, label| {
        checkbox(s, selected)
            .label(label)
            .on_toggle(|_| Message::Preview)
    };
    let toggle = |checked, label| {
        row![look::switch(s, checked, None), text(s, label)]
            .align_y(iced::Center)
            .spacing(scale.gap)
    };
    let icon = |id, name| glyph(s, name, &look::category_ink(s, id), scale.icon as u32);
    let field_width = scale.pane * 0.75;
    let demo = column![
        heading(s, "Preview"),
        row![
            sample("Primary", ButtonKind::Primary),
            sample("Secondary", ButtonKind::Normal),
            sample("Remove", ButtonKind::Danger),
            mini(s, "Small").on_press(Message::Preview),
            button(s, text(s, "Disabled")),
        ]
        .spacing(scale.gap)
        .wrap(),
        row![
            toggle(true, "On"),
            toggle(false, "Off"),
            checked(true, "Selected"),
            checked(false, "Not selected"),
            pick_list(s, ["Dropdown", "Second"], Some("Dropdown"), |_| {
                Message::Preview
            }),
        ]
        .spacing(scale.gap)
        .align_y(iced::Center)
        .wrap(),
        row![
            text_input(s, "Text field", "").width(field_width),
            look::search_input(s, "Search", "", false).width(field_width),
        ]
        .spacing(scale.gap)
        .wrap(),
        row![
            look::tag_sample(s, "games"),
            look::tag_sample(s, "media"),
            look::tag_sample(s, "utilities"),
            status_badge(s, "update", BadgeKind::Update),
            status_badge(s, "up to date", BadgeKind::Current),
            status_badge(s, "check failed", BadgeKind::Failed),
            icon("updates", "update"),
            icon("health", "health"),
            icon("appearance", "palette"),
        ]
        .spacing(scale.gap)
        .align_y(iced::Center)
        .wrap(),
        filters::preview_show(s),
    ]
    .spacing(scale.gap);
    look::card(s, controls::preview(demo))
        .padding(scale.pad)
        .into()
}

fn accent_swatch<'a>(
    s: &State,
    hex: &str,
    selected: bool,
    label: &'a str,
    action: Message,
) -> Element<'a, Message> {
    let scale = s.look.scale;
    let diameter = scale.swatch;
    let ring = color(s.look.palette.text);
    let mark = if selected {
        glyph(s, "check", shared::on_accent(hex), scale.icon_small as u32)
    } else {
        space::horizontal().into()
    };
    let dot = button(s, container(mark).center(diameter))
        .width(diameter)
        .height(diameter)
        .padding(0)
        .style(look::paint(
            color(hex),
            ring,
            diameter / 2.0,
            Some(Color::BLACK.scale_alpha(0.2)),
        ))
        .on_press(action);
    tip(
        s,
        container(dot).padding(2).style(move |_| {
            container::Style::default().border(
                border::rounded(diameter)
                    .width(if selected { 2 } else { 0 })
                    .color(ring),
            )
        }),
        label,
    )
}

fn choice_card<'a>(
    s: &State,
    content: impl Into<Element<'a, Message>>,
    selected: bool,
) -> controls::Button<'a> {
    let m = look::material(s);
    let r = &s.look.roles;
    let (fill, ink) = if m && selected {
        (
            color(&r.secondary_container),
            color(&r.on_secondary_container),
        )
    } else {
        (look::card_fill(s), color(s.look.palette.text))
    };
    let card = card_skin(s, 8.0);
    let skin = look::paint(fill, ink, 0.0, None);
    let line = color(if m {
        &r.outline_variant
    } else {
        s.look.palette.line
    });
    let accent = color(&s.look.accent);
    button(s, content)
        .height(Length::Shrink)
        .padding(s.look.scale.gap)
        .style(move |theme, status| {
            let stroke = if selected && !m {
                card.border.width(2).color(accent)
            } else if !selected {
                card.border.width(1).color(line)
            } else {
                card.border
            };
            button_style::Style {
                border: stroke,
                ..skin(theme, status)
            }
        })
}

fn setting_row<'a>(
    s: &State,
    label: &'a str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    look::card(s, setting_line(s, label, control.into())).into()
}

fn setting_line<'a>(
    s: &State,
    label: &'a str,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    let scale = s.look.scale;
    row![
        space::horizontal().width(0).height(scale.row),
        text(s, label).width(Fill),
        control,
    ]
    .spacing(scale.gap)
    .align_y(iced::Center)
    .padding([0.0, scale.pad])
    .into()
}

fn swatch(hex: &str, width: f32, height: f32) -> Element<'static, Message> {
    let bg = color(hex);
    container(space::horizontal())
        .width(width)
        .height(height)
        .style(move |_| container::Style::default().background(bg))
        .into()
}
