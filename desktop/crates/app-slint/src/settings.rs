use super::*;
use slint::{Color, ComponentHandle};

pub(super) fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

fn color(hex: &str) -> Color {
    let (r, g, b) = view::parse_hex(hex).unwrap_or_default();
    Color::from_rgb_u8(r, g, b)
}

fn icon(name: &str, color: &str) -> Image {
    Image::load_from_svg_data(view::icon_svg(name, color).as_bytes()).unwrap_or_default()
}

#[derive(Default)]
pub(super) struct Backdrop {
    #[cfg(windows)]
    requested: std::cell::Cell<Option<bool>>,
    #[cfg(windows)]
    applied: std::cell::Cell<Option<(isize, bool, bool)>>,
    #[cfg(windows)]
    alpha_renderer: std::cell::OnceCell<bool>,
}

impl Backdrop {
    pub(super) fn sync(&self, ui: &MainWindow) {
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            use slint::winit_030::WinitWindowAccessor;

            let window = ui.window();
            let style = ui.global::<Style>();
            let requested = self.requested.get();
            if requested.is_none() && self.applied.get().is_none() {
                return;
            }
            let ready = window
                .with_winit_window(|window| {
                    let Ok(handle) = window.window_handle() else {
                        return false;
                    };
                    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
                        return false;
                    };
                    let hwnd = handle.hwnd.get();
                    let previous = self.applied.get();
                    let Some(dark) = requested else {
                        if previous.is_some_and(|(old, _, _)| old == hwnd) {
                            discoverium_platform::clear_glass(hwnd);
                            window.set_transparent(false);
                        }
                        self.applied.set(None);
                        return false;
                    };
                    // The built-in software fallback rejects rendering notifications
                    // and presents an RGB surface. Only use glass with FemtoVG.
                    if !*self
                        .alpha_renderer
                        .get_or_init(|| ui.window().set_rendering_notifier(|_, _| {}).is_ok())
                    {
                        return false;
                    }
                    if let Some((old, old_dark, active)) = previous {
                        if old == hwnd && old_dark == dark {
                            return active;
                        }
                        if old == hwnd {
                            discoverium_platform::clear_glass(hwnd);
                        }
                    }
                    window.set_transparent(true);
                    let active = discoverium_platform::apply_glass(hwnd, dark) != "none";
                    if !active {
                        window.set_transparent(false);
                    }
                    self.applied.set(Some((hwnd, dark, active)));
                    active
                })
                .unwrap_or(false);
            style.set_glass(ready);
        }
        #[cfg(not(windows))]
        let _ = ui;
    }
}

fn style_font(spec: view::StyleSpec) -> &'static str {
    // Preserve the existing toolkit choice for Discoverium on other platforms.
    if !cfg!(windows) && spec.key == "default" {
        return "";
    }
    thread_local! {
        static FONTS: RefCell<fontique::Collection> =
            RefCell::new(fontique::Collection::new(fontique::CollectionOptions::default()));
    }
    FONTS.with(|fonts| {
        let mut fonts = fonts.borrow_mut();
        spec.fonts
            .iter()
            .copied()
            .find(|name| fonts.family_by_name(name).is_some())
            .unwrap_or_default()
    })
}

pub(super) fn appearance(
    ui: &MainWindow,
    snap: &Snapshot,
    (windows_dark, transparency): (bool, bool),
    backdrop: &Backdrop,
) {
    let look = view::look_env(&snap.ui, windows_dark, transparency);
    let p = &look.palette;
    let d = &look.density;
    let style = ui.global::<Style>();
    style.set_dark(p.dark);
    style.set_compact(look.compact);
    style.set_bg(color(p.bg));
    style.set_surface(color(p.surface));
    style.set_raised(color(p.raised));
    style.set_btn(color(p.btn));
    style.set_hover(color(p.btn_hover));
    style.set_input(color(p.input));
    style.set_border(color(p.border));
    style.set_line(color(p.line));
    style.set_line_strong(color(p.line_strong));
    style.set_text(color(p.text));
    style.set_muted(color(p.muted));
    style.set_heading(color(p.heading));
    style.set_danger(color(p.danger_text));
    style.set_warn_bg(color(p.warn_bg));
    style.set_warn_text(color(p.warn_text));
    style.set_accent(color(&look.accent));
    style.set_on_accent(color(look.on_accent));
    style.set_accent_text(color(&look.accent_text));
    style.set_gap(d.gap);
    style.set_pad_x(d.btn_pad_x);
    style.set_pad_y(d.btn_pad_y);
    style.set_cell(d.cell_pad);
    style.set_main_x(d.main_pad_x);
    style.set_main_y(d.main_pad_y);
    style.set_font(d.font);
    style.set_icon(d.icon);
    let spec = look.style;
    style.set_standard(spec.key == "default");
    style.set_radius(spec.radius);
    style.set_radius_card(spec.radius_card);
    style.set_radius_chip(spec.radius_chip);
    style.set_pill_buttons(spec.pill_buttons);
    style.set_button_border(spec.button_border);
    style.set_control_height(spec.control_height);
    style.set_switches(spec.switches);
    style.set_nav_pill(spec.nav_pill);
    style.set_heading_weight(i32::from(spec.heading_weight));
    style.set_shadow(spec.shadow);
    style.set_chrome_alpha(spec.chrome_alpha);
    style.set_hover_layer(spec.hover_layer);
    ui.set_font_family(style_font(spec).into());
    #[cfg(windows)]
    backdrop
        .requested
        .set((spec.backdrop == "glass").then_some(p.dark));
    backdrop.sync(ui);
    let data = ui.global::<SettingsData>();
    data.set_style_key(spec.key.into());
    data.set_theme(
        view::THEMES
            .iter()
            .find(|t| snap.ui.get("theme").and_then(|v| v.as_str()) == Some(t.key))
            .map_or("system", |t| t.key)
            .into(),
    );
    data.set_accent(look.accent.as_str().into());
    let (red, green, blue) = view::parse_hex(&look.accent).unwrap_or_default();
    data.set_red(red.into());
    data.set_green(green.into());
    data.set_blue(blue.into());
    data.set_custom_accent(snap.ui.contains_key("accent"));
    data.set_compact(look.compact);
    data.set_themes(model(
        view::THEMES
            .iter()
            .map(|t| {
                let p = view::palette(view::resolve_theme(Some(t.key), windows_dark));
                ThemeItem {
                    key: t.key.into(),
                    name: t.name.into(),
                    note: t.note.into(),
                    swatches: model(
                        [p.bg, p.surface, p.text, p.accent]
                            .into_iter()
                            .map(color)
                            .collect(),
                    ),
                }
            })
            .collect(),
    ));
    let section = view::settings_section(&snap.ui);
    data.set_section(
        view::SETTINGS_SECTIONS
            .iter()
            .position(|s| s.key == section)
            .unwrap_or(0) as i32,
    );
    data.set_collapsed(view::settings_collapsed(&snap.ui, view::SETTINGS_NARROW_PX));
    data.set_collapse_icon(icon("collapse", p.text));
    data.set_expand_icon(icon("expand", p.text));
    let flagged = snap
        .apps
        .iter()
        .filter(|a| {
            let report = health::report_now(a, &snap.ui);
            !report.hidden && report.has_issues()
        })
        .count() as i32;
    let sections = view::SETTINGS_SECTIONS
        .iter()
        .map(|s| SectionItem {
            name: s.name.into(),
            icon: icon(
                s.icon,
                if section == s.key {
                    &look.accent
                } else {
                    p.text
                },
            ),
            count: if s.key == "health" { flagged } else { 0 },
        })
        .collect();
    if let Some(existing) = data
        .get_sections()
        .as_any()
        .downcast_ref::<VecModel<SectionItem>>()
    {
        update_rows(existing, sections);
    }
}

pub(super) fn refresh(ui: &MainWindow, snap: &Snapshot, backend: &Backend, icons: &IconCache) {
    let data = ui.global::<SettingsData>();
    data.set_tray(view::close_to_tray(&snap.ui));
    data.set_tray_heading(view::CLOSE_TO_TRAY_HEADING.into());
    data.set_tray_label(view::CLOSE_TO_TRAY_LABEL.into());
    data.set_tray_note(view::CLOSE_TO_TRAY_NOTE.into());
    data.set_pre(
        snap.ui
            .get("show_prereleases")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    );
    let mut checks: Vec<_> = view::HEALTH_CHECKS
        .iter()
        .map(|c| {
            let current = view::health_number(&snap.ui, c);
            Choice {
                key: c.global.into(),
                label: c.label.into(),
                checked: c.options.is_empty() && view::health_bool(&snap.ui, c),
                choices: model(
                    c.options
                        .iter()
                        .map(|n| view::health_unit(*n, c.unit).into())
                        .collect(),
                ),
                index: c.options.iter().position(|n| *n == current).unwrap_or(0) as i32,
            }
        })
        .collect();
    for (key, label) in [
        (health::SHOW_INDICATOR, "Show an indicator in the app list"),
        (health::HIDE_NON_INSTALLED, "Hide non-installed apps"),
    ] {
        checks.push(Choice {
            key: key.0.into(),
            label: label.into(),
            checked: health::global_bool(&snap.ui, key),
            ..Default::default()
        });
    }
    data.set_checks(model(checks));
    let mut flagged = Vec::new();
    let mut ignored = Vec::new();
    for (key, a) in snap.apps.iter().enumerate() {
        let report = health::report_now(a, &snap.ui);
        if report.hidden || !(report.has_issues() || report.ignored) {
            continue;
        }
        let notes = if report.ignored {
            if a.health.enabled {
                "Ignored for the current version"
            } else {
                "Ignored permanently"
            }
            .into()
        } else {
            let latest = if a.latest_version.is_empty() {
                "…"
            } else {
                &a.latest_version
            };
            format!("{} · {latest}\n• {}", a.author, report.labels.join("\n• "))
        };
        let row = HealthItem {
            key: key as i32,
            name: a.name.as_str().into(),
            notes: notes.into(),
            icon: backend
                .repo_icon_url(&a.url)
                .and_then(|url| load_icon(backend, icons, &url))
                .unwrap_or_default(),
            initial: initial(&a.name),
            ignored: report.ignored,
        };
        if report.ignored {
            ignored.push(row);
        } else {
            flagged.push(row);
        }
    }
    flagged.sort_by(|a, b| a.name.cmp(&b.name));
    ignored.sort_by(|a, b| a.name.cmp(&b.name));
    if !data.get_flagged().iter().eq(flagged.iter().cloned()) {
        data.set_flagged(model(flagged));
    }
    if !data.get_ignored().iter().eq(ignored.iter().cloned()) {
        data.set_ignored(model(ignored));
    }
    let tokens = view::SOURCE_TOKENS
        .iter()
        .map(|t| TokenItem {
            key: t.key.into(),
            name: t.name.into(),
            note: t.note.into(),
            set: view::token_is_set(&snap.sources, t.key),
            testable: t.testable,
        })
        .collect();
    let token_model = data.get_tokens();
    if let Some(existing) = token_model.as_any().downcast_ref::<VecModel<TokenItem>>() {
        update_rows(existing, tokens);
    }
    data.set_proxy(snap.sources.gh_req_prefix.as_str().into());
    data.set_secrets_error(snap.sources.secrets_error.as_deref().unwrap_or("").into());
}

pub(super) fn wire(
    ui: &MainWindow,
    backend: &Backend,
    state: &Rc<RefCell<State>>,
    refresh: Rc<impl Fn() + 'static>,
) {
    let data = ui.global::<SettingsData>();
    data.set_health_intro(view::HEALTH_INTRO.into());
    data.set_sources_intro(view::SOURCES_INTRO.into());
    data.set_proxy_note(view::PROXY_NOTE.into());
    data.set_about(view::ABOUT_TEXT.into());
    data.set_about_note(view::ABOUT_NOTE.into());
    data.set_build(format!("Build {}", discoverium_platform::BUILD).into());
    data.set_licence(view::ICON_LICENCE.into());
    data.set_accents(model(
        view::ACCENT_PRESETS
            .iter()
            .map(|v| AccentItem {
                value: (*v).into(),
                paint: color(v),
            })
            .collect(),
    ));
    data.set_tokens(model(Vec::new()));
    data.set_sections(model(Vec::new()));
    let messages = Rc::new(VecModel::from(vec![
        SharedString::default();
        view::SOURCE_TOKENS.len()
    ]));
    data.set_token_messages(ModelRc::from(messages.clone()));
    ui.set_narrow_width(view::SETTINGS_NARROW_PX);
    data.set_style_heading(view::STYLE_HEADING.into());
    data.set_style_note(view::STYLE_NOTE.into());
    data.set_styles(model(
        view::STYLES
            .iter()
            .map(|style| StyleItem {
                key: style.key.into(),
                name: style.name.into(),
                note: style.note.into(),
            })
            .collect(),
    ));

    let b = backend.clone();
    data.on_choose_section(move |i| {
        if let Some(s) = view::SETTINGS_SECTIONS.get(i as usize) {
            if view::settings_section(&b.snapshot().ui) != s.key {
                let value = if s.key == "updates" {
                    Default::default()
                } else {
                    s.key.into()
                };
                b.set_ui([("settings_section".into(), value)].into());
            }
        }
    });
    let weak = ui.as_weak();
    let b = backend.clone();
    data.on_collapse(move || {
        if let Some(ui) = weak.upgrade() {
            let value = if ui.global::<SettingsData>().get_collapsed() {
                Default::default()
            } else {
                true.into()
            };
            b.set_ui([("settings_collapsed".into(), value)].into());
        }
    });
    let b = backend.clone();
    data.on_toggle(move |key, value| b.set_ui([(key.to_string(), value.into())].into()));
    let b = backend.clone();
    data.on_health_setting(move |key, index| {
        let value = view::HEALTH_CHECKS
            .iter()
            .find(|c| c.global == key.as_str())
            .and_then(|c| c.options.get(index as usize))
            .map_or_else(|| (index != 0).into(), |n| (*n).into());
        b.set_ui([(key.to_string(), value)].into());
    });
    let b = backend.clone();
    data.on_appearance(move |key, value| {
        if key == "accent" && !value.is_empty() && view::parse_hex(&value).is_none() {
            return;
        }
        b.set_ui(
            [(
                key.to_string(),
                if value.is_empty() {
                    Default::default()
                } else {
                    value.to_string().into()
                },
            )]
            .into(),
        );
    });
    let b = backend.clone();
    data.on_pick_accent(move |red, green, blue| {
        let value = format!(
            "#{:02x}{:02x}{:02x}",
            red.clamp(0, 255),
            green.clamp(0, 255),
            blue.clamp(0, 255)
        );
        b.set_ui([("accent".into(), value.into())].into());
    });
    let b = backend.clone();
    let weak = ui.as_weak();
    ui.on_go_health(move || {
        b.set_ui([("settings_section".into(), "health".into())].into());
        if let Some(ui) = weak.upgrade() {
            ui.set_page(3);
        }
    });
    let b = backend.clone();
    let st = state.clone();
    data.on_health_action(move |i, action| {
        let snap = b.snapshot();
        let ids = if i < 0 {
            snap.apps
                .iter()
                .filter(|a| {
                    let r = health::report_now(a, &snap.ui);
                    !r.hidden && r.has_issues()
                })
                .map(app_id)
                .collect::<Vec<_>>()
        } else {
            st.borrow()
                .app_ids
                .get(i as usize)
                .cloned()
                .into_iter()
                .collect()
        };
        if action == "details" {
            st.borrow_mut().selected = ids.into_iter().next();
            refresh();
        } else {
            let mode = match action.as_str() {
                "restore" => discoverium_core::service::HealthIgnore::Watch,
                "always" => discoverium_core::service::HealthIgnore::Always,
                _ => discoverium_core::service::HealthIgnore::Version,
            };
            b.set_health_ignore(&ids, mode);
        }
    });
    let b = backend.clone();
    let weak = ui.as_weak();
    data.on_save_proxy(move |draft| {
        let msg = match b.set_github_proxy(draft.trim()) {
            Ok(()) => "Saved.".into(),
            Err(e) => e.to_string(),
        };
        if let Some(ui) = weak.upgrade() {
            ui.global::<SettingsData>().set_proxy_message(msg.into());
        }
    });
    let b = backend.clone();
    let weak = ui.as_weak();
    data.on_token(move |key, action, draft| {
        let Some(i) = view::SOURCE_TOKENS
            .iter()
            .position(|t| t.key == key.as_str())
        else {
            return false;
        };
        let source = &view::SOURCE_TOKENS[i];
        match action.as_str() {
            "help" => {
                let _ = files::open_url(source.help);
                false
            }
            "test" if source.testable => {
                let Some(ui) = weak.upgrade() else {
                    return false;
                };
                ui.global::<SettingsData>().set_testing(true);
                let value = draft.trim();
                let typed = !value.is_empty();
                let weak = weak.clone();
                b.test_github_token_then(typed.then(|| value.to_owned()), move |result| {
                    let message = result.map_or_else(
                        |_| "GitHub token test failed.".into(),
                        |r| view::rate_limit_text(&r, typed),
                    );
                    let _ = weak.upgrade_in_event_loop(move |ui| {
                        let data = ui.global::<SettingsData>();
                        data.set_testing(false);
                        data.get_token_messages().set_row_data(i, message.into());
                    });
                });
                false
            }
            "remove" | "save" => {
                let saving = action == "save";
                let value = draft.trim();
                if saving && value.is_empty() {
                    return false;
                }
                let ok = b
                    .set_source_token(source.key, saving.then_some(value))
                    .is_ok();
                let message = match (ok, saving) {
                    (true, true) => "Saved in Credential Manager.",
                    (true, false) => "Removed.",
                    (false, true) => "Could not save the token.",
                    (false, false) => "Could not remove the token.",
                };
                messages.set_row_data(i, message.into());
                ok && saving
            }
            _ => false,
        }
    });
}
