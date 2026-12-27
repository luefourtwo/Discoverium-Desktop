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
    let sections = &shared::SETTINGS_SECTIONS;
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

fn icon(s: &State, name: &'static str, active: bool) -> Element<'static, Message> {
    let color = if active {
        s.look.accent.as_str()
    } else {
        s.look.palette.text
    };
    let key = format!("settings:{name}:{color}");
    let mut handles = s.icon_handles.borrow_mut();
    if let Some(handle) = handles.get(&key) {
        return image(handle.clone()).width(24).height(24).into();
    }
    // Iced's SVG feature needs uncached dependencies. Rasterize the shared paths at 3x.
    let svg = shared::icon_svg(name, color);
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
    image(handle).width(24).height(24).into()
}

pub fn view(s: &State) -> Element<'_, Message> {
    let current = shared::settings_section(&s.snap.ui);
    let collapsed = shared::settings_collapsed(&s.snap.ui, s.width);
    let narrow = s.width < shared::SETTINGS_NARROW_PX;
    let density = s.look.density;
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
    let width = if collapsed { 56 } else { 210 };
    let mut pane = column![].padding(6).spacing(3).width(width).height(Fill);
    for section in &shared::SETTINGS_SECTIONS {
        let active = current == section.key;
        let glyph = icon(s, section.icon, active);
        let glyph: Element<_> = if section.key == "health" && !flagged.is_empty() {
            stack![
                container(glyph).width(36).height(26),
                container(badge(s, flagged.len().to_string(), true))
                    .width(36)
                    .height(26)
                    .align_x(iced::Right)
                    .align_y(iced::Bottom),
            ]
            .into()
        } else {
            container(glyph).width(36).into()
        };
        let mut item = row![glyph].align_y(iced::Center);
        if !collapsed {
            let label = if active {
                bold(s, section.name)
            } else {
                text(s, section.name)
            };
            item = item.push(label.size(density.font));
        }
        let label = if section.key == "health" && !flagged.is_empty() {
            format!("{}, {} flagged", section.name, flagged.len())
        } else {
            section.name.into()
        };
        let palette = &s.look.palette;
        let spec = s.look.style;
        let strength = if spec.nav_pill { 0.20 } else { 0.22 };
        let background = color(&shared::mix(palette.bg, &s.look.accent, strength));
        let radius = if spec.nav_pill || spec.key != "default" {
            button_radius(spec)
        } else {
            8.0
        };
        let hover = color(palette.btn_hover);
        let base = color(palette.bg);
        let category = button(s, item)
            .width(Fill)
            .padding(control_padding(s, [8, 4], density.font))
            .style(move |theme, status| {
                let mut style = button_style::text(theme, status);
                style.background = if active {
                    Some(background.into())
                } else if status == button_style::Status::Hovered {
                    Some(hover.into())
                } else {
                    None
                };
                if status == button_style::Status::Hovered && spec.hover_layer > 0.0 {
                    let fill = if active { background } else { base };
                    style.background = Some(tint(fill, style.text_color, spec.hover_layer).into());
                }
                style.border = border::rounded(radius);
                style
            })
            .on_press(Message::Settings(section.key));
        pane = pane.push(tip(s, category, label));
    }
    let help = if narrow {
        "The window is too narrow for names"
    } else if collapsed {
        "Show category names"
    } else {
        "Icons only"
    };
    let mut toggle = row![icon(
        s,
        if collapsed { "expand" } else { "collapse" },
        false
    )]
    .spacing(density.gap)
    .align_y(iced::Center);
    if !collapsed {
        toggle = toggle.push(muted(s, "Icons only"));
    }
    pane = pane.push(space::vertical().height(Fill)).push(tip(
        s,
        button(s, toggle)
            .width(Fill)
            .padding(control_padding(s, [6, 6], density.font))
            .style(flat_button_skin(s))
            .on_press_maybe((!narrow).then_some(Message::SetUi(
                "settings_collapsed",
                if collapsed { Value::Null } else { true.into() },
            ))),
        help,
    ));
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
        .spacing(density.gap)
        .into(),
        _ => column![
            bold(s, "Versions").size(15),
            setting_row(
                s,
                "Show pre-releases (betas, release candidates) in version lists",
                setting_toggle(s, ui_bool(s, "show_prereleases"), |on| Message::SetUi(
                    "show_prereleases",
                    on.into()
                ))
            ),
            bold(s, shared::CLOSE_TO_TRAY_HEADING).size(15),
            setting_row(
                s,
                shared::CLOSE_TO_TRAY_LABEL,
                setting_toggle(s, shared::close_to_tray(&s.snap.ui), |on| Message::SetUi(
                    shared::CLOSE_TO_TRAY,
                    on.into()
                ))
            ),
            muted(s, shared::CLOSE_TO_TRAY_NOTE).size(12),
        ]
        .spacing(density.gap)
        .into(),
    };
    let body = column![
        bold(s, name).size(15).color(color(s.look.palette.text)),
        content
    ]
    .spacing(density.gap)
    .padding([density.main_pad_y, density.main_pad_x])
    .width(Fill)
    .max_width(760);
    row![
        container(pane).height(Fill).style({
            let skin = chrome_skin(s);
            move |_| skin
        }),
        rule::vertical(1),
        scrollable(body).width(Fill).height(Fill)
    ]
    .into()
}

fn health_settings<'a>(
    s: &'a State,
    flagged: Vec<(&'a App, health::Report)>,
    ignored: Vec<&'a App>,
) -> Element<'a, Message> {
    let gap = s.look.density.gap;
    let ui = &s.snap.ui;
    let mut body = column![muted(s, shared::HEALTH_INTRO)].spacing(gap);
    for check in &shared::HEALTH_CHECKS {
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
        body = body.push(
            row![text(s, check.label).width(Fill), control]
                .align_y(iced::Center)
                .spacing(gap),
        );
    }
    for (key, label) in [
        (health::SHOW_INDICATOR, "Show an indicator in the app list"),
        (health::HIDE_NON_INSTALLED, "Hide non-installed apps"),
    ] {
        body = body.push(
            row![
                text(s, label).width(Fill),
                setting_toggle(s, health::global_bool(ui, key), move |on| Message::SetUi(
                    key.0,
                    on.into()
                )),
            ]
            .align_y(iced::Center)
            .spacing(gap),
        );
    }
    if flagged.is_empty() && ignored.is_empty() {
        body = body.push(muted(s, "No update health issues detected."));
    }
    if !flagged.is_empty() {
        let ids = flagged.iter().map(|(app, _)| app_id(app)).collect();
        body = body.push(
            row![
                bold(s, format!("Detected apps ({})", flagged.len())).size(15),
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
                s.look.density.icon as u32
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
                        .on_press(Message::HealthIgnore(vec![id], HealthIgnore::Always)),
                ]
                .spacing(gap)
                .wrap(),
            );
        }
        body = body.push(card);
    }
    if !ignored.is_empty() {
        body = body.push(bold(s, format!("Ignored apps ({})", ignored.len())).size(15));
    }
    for app in ignored {
        body = body.push(panel(
            s,
            row![
                app_icon(
                    s,
                    s.backend.repo_icon_url(&app.url),
                    &app.name,
                    s.look.density.icon as u32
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
    let gap = s.look.density.gap;
    let state = &s.settings;
    let density = s.look.density;
    let nav_width = if shared::settings_collapsed(&s.snap.ui, s.width) {
        56.0
    } else {
        210.0
    };
    let fields_width =
        main_width(s).min(nav_width + 760.0) - nav_width - 2.0 * density.main_pad_x - 12.0;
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
        .font(look::notes_font(s))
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
                bold(s, spec.name).size(14),
                badge(s, if is_set { "set" } else { "not set" }, !is_set)
            ]
            .spacing(gap),
            fields,
            linked_text(
                s,
                format!("{} ", spec.note),
                "How to create one",
                spec.help.into(),
                12.0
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
        bold(s, "GitHub request proxy").size(14),
        row![
            text_input(
                s,
                "gh-proxy.com (leave empty for none)",
                state
                    .proxy
                    .as_deref()
                    .unwrap_or(&s.snap.sources.gh_req_prefix)
            )
            .font(look::notes_font(s))
            .on_input(|v| Message::Source(ProxyDraft(v)))
            .on_submit_maybe(save.clone()),
            button(s, text(s, "Save"))
                .style(button_skin(s, ButtonKind::Primary))
                .on_press_maybe(save),
        ]
        .spacing(gap)
        .align_y(iced::Center),
        muted(s, shared::PROXY_NOTE).size(12),
    ]
    .spacing(gap);
    if let Some((ok, message)) = state.messages.get("proxy") {
        proxy = proxy.push(feedback(s, *ok, message));
    }
    body.push(proxy).into()
}

fn feedback<'a>(s: &State, ok: bool, message: &'a str) -> iced::widget::Text<'a> {
    text(s, message).size(12).color(color(if ok {
        &s.look.accent_text
    } else {
        s.look.palette.danger_text
    }))
}

fn appearance(s: &State) -> Element<'_, Message> {
    let gap = s.look.density.gap;
    let active = s
        .snap
        .ui
        .get("theme")
        .and_then(Value::as_str)
        .unwrap_or("system");
    let mut styles = row![].spacing(gap);
    for style in shared::STYLES {
        let content = column![bold(s, style.name), muted(s, style.note).size(12)].spacing(3);
        styles = styles.push(
            choice_card(s, content, style.key == s.look.style.key)
                .width(190)
                .on_press(Message::SetUi("style", style.key.into())),
        );
    }
    let mut themes = row![].spacing(gap);
    for theme in &shared::THEMES {
        let resolved = shared::resolve_theme(Some(theme.key), s.windows_dark);
        let p = shared::palette(resolved);
        let swatches = row([p.bg, p.btn, p.text, p.accent].map(|hex| swatch(hex, 38, 36)));
        let mut card = column![swatches, bold(s, theme.name)].spacing(3);
        if !theme.note.is_empty() {
            card = card.push(muted(s, theme.note).size(12));
        }
        themes = themes.push(
            choice_card(s, card, active == theme.key)
                .width(170)
                .height(116)
                .on_press(Message::SetUi("theme", theme.key.into())),
        );
    }
    let mut accents = row![].spacing(gap).align_y(iced::Center);
    let diameter = 26.0_f32.max(s.look.style.control_height);
    let layer = s.look.style.hover_layer;
    let foreground = color(s.look.palette.text);
    for hex in shared::ACCENT_PRESETS {
        let chosen = s.look.accent == hex;
        let bg = color(hex);
        let line = color(s.look.palette.border);
        let ring = color(if chosen {
            s.look.palette.text
        } else {
            s.look.palette.bg
        });
        accents = accents.push(tip(
            s,
            container(
                button(s, space::horizontal())
                    .width(diameter)
                    .height(diameter)
                    .padding(0)
                    .style(move |_, status| button_style::Style {
                        border: border::rounded(diameter / 2.0).width(2).color(line),
                        ..button_style::Style::default().with_background(
                            if status == button_style::Status::Hovered {
                                tint(bg, foreground, layer)
                            } else {
                                bg
                            },
                        )
                    })
                    .on_press(Message::SetUi("accent", hex.into())),
            )
            .padding(2)
            .style(move |_| {
                container::Style::default()
                    .border(border::rounded(diameter / 2.0 + 3.0).width(1).color(ring))
            }),
            hex,
        ));
    }
    accents = accents
        .push(tip(
            s,
            button(s, swatch(&s.look.accent, 19, 19))
                .padding(control_padding(s, 4, 12.0))
                .on_press(Message::Source(SourceMessage::AccentPicker)),
            "Pick any colour",
        ))
        .push(
            button(s, text(s, "Reset to the theme's colour")).on_press_maybe(
                s.snap
                    .ui
                    .contains_key("accent")
                    .then_some(Message::SetUi("accent", Value::Null)),
            ),
        );
    let mut body = column![
        bold(s, shared::STYLE_HEADING).size(15),
        styles.wrap(),
        muted(s, shared::STYLE_NOTE).size(12),
        bold(s, "Theme").size(15),
        themes.wrap(),
        bold(s, "Accent colour").size(15),
        accents.wrap()
    ]
    .spacing(gap);
    if s.settings.picker {
        let (r, g, b) = shared::parse_hex(&s.look.accent).expect("validated accent colour");
        let components = [r, g, b];
        let mut picker = column![muted(s, s.look.accent.clone())].spacing(gap);
        for (i, (label, value)) in ["Red", "Green", "Blue"]
            .into_iter()
            .zip(components)
            .enumerate()
        {
            picker = picker.push(
                row![
                    text(s, label).width(54),
                    slider(0..=255, value, move |value| {
                        let mut rgb = components;
                        rgb[i] = value;
                        Message::SetUi(
                            "accent",
                            format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]).into(),
                        )
                    })
                    .width(180),
                    text(s, value.to_string()),
                ]
                .spacing(gap)
                .align_y(iced::Center),
            );
        }
        body = body.push(panel(s, picker, false));
    }
    body.push(muted(s, "Text on accent-coloured buttons switches between black and white, whichever is easier to read."))
        .push(bold(s, "Layout").size(15))
        .push(setting_row(s, "Compact: smaller spacing and icons, more rows on screen",
            setting_toggle(s, s.look.compact, |on| Message::SetUi("compact", on.into()))))
        .into()
}

fn choice_card<'a>(
    s: &State,
    content: impl Into<Element<'a, Message>>,
    selected: bool,
) -> iced::widget::Button<'a, Message> {
    let spec = s.look.style;
    let card = card_skin(s, 6.0);
    let skin = button_skin(s, ButtonKind::Normal);
    let outline = color(if selected {
        &s.look.accent
    } else {
        s.look.palette.border
    });
    let width = if selected {
        2
    } else {
        u32::from(spec.button_border)
    };
    button(s, content)
        .padding(8)
        .style(move |theme, status| button_style::Style {
            border: card.border.width(width).color(outline),
            shadow: card.shadow,
            ..skin(theme, status)
        })
}

fn setting_row<'a>(
    s: &State,
    label: &'a str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![text(s, label).width(Fill), control.into()]
        .spacing(s.look.density.gap)
        .align_y(iced::Center)
        .into()
}

fn swatch(hex: &str, width: u32, height: u32) -> Element<'static, Message> {
    let bg = color(hex);
    container(space::horizontal())
        .width(width)
        .height(height)
        .style(move |_| container::Style::default().background(bg))
        .into()
}
