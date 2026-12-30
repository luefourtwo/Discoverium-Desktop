use super::*;
use slint::{Color, ComponentHandle};
use discoverium_core::service::{self, alerts, order, records};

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
    requested: std::cell::Cell<Option<(bool, &'static str)>>,
    #[cfg(windows)]
    applied: std::cell::Cell<Option<(isize, bool, &'static str, bool)>>,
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
                    let Some((dark, kind)) = requested else {
                        if previous.is_some_and(|(old, _, _, _)| old == hwnd) {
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
                    if let Some((old, old_dark, old_kind, active)) = previous {
                        if old == hwnd && old_dark == dark && old_kind == kind {
                            return active;
                        }
                    }
                    discoverium_platform::clear_glass(hwnd);
                    window.set_transparent(true);
                    let active = discoverium_platform::apply_backdrop(hwnd, dark, kind) != "none";
                    if !active {
                        window.set_transparent(false);
                    }
                    self.applied.set(Some((hwnd, dark, kind, active)));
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
    let spec = look.style;
    let material = spec.key == "material";
    let liquid = spec.key == "liquid";
    let redmond = spec.key == "redmond";
    let roles = &look.roles;
    let p = &look.palette;
    let scale = look.scale;
    let style = ui.global::<Style>();
    style.set_dark(p.dark);
    style.set_bg(color(if material { &roles.surface } else { p.bg }));
    style.set_surface(color(if material {
        &roles.surface_container
    } else {
        p.surface
    }));
    style.set_raised(color(if material {
        &roles.surface_low
    } else {
        p.raised
    }));
    style.set_btn(color(if material {
        &roles.secondary_container
    } else {
        p.btn
    }));
    style.set_hover(color(p.btn_hover));
    style.set_input(color(if material {
        &roles.surface_high
    } else {
        p.input
    }));
    style.set_border(color(if material { &roles.outline } else { p.border }));
    style.set_line(color(if material {
        &roles.outline_variant
    } else {
        p.line
    }));
    style.set_line_strong(color(if material {
        &roles.outline
    } else {
        p.line_strong
    }));
    style.set_text(color(if material { &roles.on_surface } else { p.text }));
    style.set_muted(color(if material {
        &roles.on_surface_variant
    } else {
        p.muted
    }));
    style.set_heading(color(if material {
        &roles.on_surface
    } else {
        p.heading
    }));
    style.set_danger(color(p.danger_text));
    style.set_warn_bg(color(p.warn_bg));
    style.set_warn_text(color(p.warn_text));
    style.set_accent(color(if material {
        &roles.primary
    } else {
        &look.accent
    }));
    style.set_on_accent(color(if material {
        &roles.on_primary
    } else {
        look.on_accent
    }));
    style.set_accent_text(color(&look.accent_text));
    style.set_gap(scale.gap);
    style.set_pad(scale.pad);
    style.set_section_gap(scale.section_gap);
    style.set_font(scale.font_body);
    style.set_font_small(scale.font_small);
    style.set_font_title(scale.font_title);
    style.set_font_page(scale.font_page);
    style.set_font_page_title(scale.font_page_title);
    style.set_space_xs(scale.space_xs);
    style.set_space_m(scale.space_m);
    style.set_space_xl(scale.space_xl);
    style.set_row_setting(scale.row_setting);
    style.set_row_setting_desc(scale.row_setting_desc);
    style.set_icon_small(scale.icon_small);
    style.set_icon(scale.icon);
    style.set_icon_large(scale.icon_large);
    style.set_control_height(scale.control);
    style.set_control_small(scale.control_small);
    style.set_row(scale.row);
    style.set_rail(scale.rail);
    style.set_indicator_width(scale.rail_indicator_w);
    style.set_indicator_height(scale.rail_indicator_h);
    style.set_bar(scale.bar);
    style.set_pane(scale.pane);
    style.set_pane_collapsed(scale.pane_collapsed);
    style.set_pane_item(scale.pane_item);
    style.set_switch_width(scale.switch_w);
    style.set_switch_height(scale.switch_h);
    style.set_swatch(scale.swatch);
    style.set_standard(spec.key == "default");
    style.set_material(material);
    style.set_liquid(liquid);
    style.set_redmond(redmond);
    style.set_primary_container(color(&roles.primary_container));
    style.set_on_primary_container(color(&roles.on_primary_container));
    style.set_on_secondary(color(&roles.on_secondary_container));
    style.set_surface_highest(color(&roles.surface_highest));
    style.set_radius(if liquid { 6.0 } else { spec.radius });
    style.set_radius_card(if material { 12.0 } else { spec.radius_card });
    style.set_radius_chip(spec.radius_chip);
    style.set_pill_buttons(spec.pill_buttons);
    style.set_button_border(spec.button_border);
    let colors = look.color_use;
    style.set_contrast(look.theme == "contrast");
    style.set_danger_border(color(p.danger_border));
    style.set_color_switch_off(colors.controls);
    style.set_color_icons(colors.icons);
    style.set_color_badges(colors.status);
    style.set_color_tags(colors.status);
    style.set_color_danger(colors.controls);
    style.set_color_header(colors.header);
    style.set_nav_pill(spec.nav_pill);
    style.set_shadow(if material || liquid || redmond {
        0.0
    } else {
        spec.shadow
    });
    style.set_chrome_alpha(spec.chrome_alpha);
    style.set_hover_layer(spec.hover_layer);
    ui.set_font_family(style_font(view::style_spec("default")).into());
    #[cfg(windows)]
    backdrop.requested.set(
        (spec.backdrop != "none" && transparency && (!liquid || spec.chrome_alpha < 1.0))
            .then_some((p.dark, spec.backdrop)),
    );
    backdrop.sync(ui);
    let data = ui.global::<SettingsData>();
    data.set_style_key(spec.key.into());
    data.set_color_mode(look.color.into());
    let saved = view::color_use(&snap.ui);
    let custom = view::color_mode(&snap.ui) == "custom";
    let rows = data.get_color_elements();
    if let Some(rows) = rows.as_any().downcast_ref::<VecModel<Choice>>() {
        update_rows(
            rows,
            view::COLOR_ELEMENTS
                .iter()
                .map(|&(key, label, note)| Choice {
                    key: key.into(),
                    label: label.into(),
                    note: note.into(),
                    checked: saved.get(key),
                    // Under Minimal or Vibrant the switches show the preset.
                    enabled: custom,
                    ..Default::default()
                })
                .collect(),
        );
    }
    data.set_theme(
        view::THEMES
            .iter()
            .find(|t| snap.ui.get("theme").and_then(|v| v.as_str()) == Some(t.key))
            .map_or("system", |t| t.key)
            .into(),
    );
    let accent = snap
        .ui
        .get("accent")
        .and_then(|value| value.as_str())
        .filter(|value| view::parse_hex(value).is_some())
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| look.accent.clone());
    data.set_accent(accent.as_str().into());
    let (red, green, blue) = view::parse_hex(&accent).unwrap_or_default();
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
            group: match s.key {
                "updates" => "Updates",
                "sources" => "Accounts",
                "appearance" => "Personalization",
                "about" => "Discoverium",
                _ => "",
            }
            .into(),
            icon: icon(s.icon, "#ffffff"),
            key: s.key.into(),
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
    data.set_help_prereleases(view::setting_help("show_prereleases").into());
    data.set_help_tray(view::setting_help(view::CLOSE_TO_TRAY).into());
    data.set_help_compact(view::setting_help("compact").into());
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
                help: view::setting_help(c.global).into(),
                note: Default::default(),
                enabled: true,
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
            help: view::setting_help(key.0).into(),
            checked: health::global_bool(&snap.ui, key),
            ..Default::default()
        });
    }
    let rows = data.get_checks();
    if let Some(rows) = rows.as_any().downcast_ref::<VecModel<Choice>>() {
        update_rows(rows, checks);
    }
    // Settings › Updates, Source-specific and Appearance › App list.
    let ui_bool = |k: &str| snap.ui.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
    let toggle = |key: &'static str, label: &str| Choice {
        key: key.into(),
        label: label.into(),
        help: view::setting_help(key).into(),
        checked: ui_bool(key),
        enabled: true,
        ..Default::default()
    };
    let choice = |key: &'static str, label: &str, labels: Vec<String>, index: usize| Choice {
        key: key.into(),
        label: label.into(),
        help: view::setting_help(key).into(),
        enabled: true,
        choices: model(labels.into_iter().map(Into::into).collect()),
        index: index as i32,
        ..Default::default()
    };
    let hours = snap.ui.get(view::MIN_AGE_HOURS_KEY).and_then(|v| v.as_i64()).unwrap_or(0);
    let update_prefs = vec![choice(
        view::MIN_AGE_HOURS_KEY,
        view::MIN_AGE_HOURS_LABEL,
        service::MIN_AGE_HOUR_OPTIONS.iter().map(|h| view::min_age_hours_label(*h)).collect(),
        service::MIN_AGE_HOUR_OPTIONS.iter().position(|h| *h == hours).unwrap_or(0),
    )];
    // Settings › Updates › Checking and Notifications: one card each.
    let check_prefs = vec![{
        let every = records::interval_minutes(&snap.ui);
        choice(
            records::CHECK_INTERVAL,
            "Check for updates",
            records::INTERVALS.iter().map(|(_, l)| l.to_string()).collect(),
            records::INTERVALS.iter().position(|(m, _)| *m == every).unwrap_or(0),
        )
    },
    toggle(records::CHECK_ON_START, "Check for updates when Discoverium opens"),
    toggle(records::SCHEDULED_TASK, "Check even when Discoverium is closed (Windows scheduled task)"),
    ];
    let notify_prefs = vec![
    toggle(alerts::NOTIFY_UPDATES, alerts::SWITCHES[0].1),
    toggle(alerts::NOTIFY_ERRORS, alerts::SWITCHES[1].1),
    toggle(alerts::NOTIFY_MISC, alerts::SWITCHES[2].1),
    toggle(alerts::NOTIFY_DOWNLOADS, alerts::SWITCHES[3].1),
    ];
    // The activity log, newest first.
    let only_errors = data.get_log_errors_only();
    let log: Vec<LogLine> = snap
        .log
        .iter()
        .rev()
        .filter(|l| !only_errors || l.error)
        .take(200)
        .map(|l| LogLine { text: format!("{}  {}", l.at.format("%Y-%m-%d %H:%M"), l.text).into(), error: l.error })
        .collect();
    let rows = data.get_log();
    if let Some(rows) = rows.as_any().downcast_ref::<VecModel<LogLine>>() {
        update_rows(rows, log);
    }
    let source_prefs = vec![toggle(view::REPO_RENAME_KEY, view::REPO_RENAME_LABEL)];
    let (col, desc) = order::sort_choice(snap);
    let list_prefs = vec![
        choice(
            order::SORT_KEY,
            "Order",
            order::SORTS.iter().map(|(_, l)| l.to_string()).collect(),
            order::SORTS.iter().position(|(k, _)| *k == col).unwrap_or(0),
        ),
        choice(order::ORDER_KEY, "Direction", vec!["Ascending".into(), "Descending".into()], desc as usize),
        toggle(order::PIN_UPDATES_KEY, "Apps with updates first"),
        toggle(order::BURY_KEY, "Not-installed apps last"),
        toggle(order::GROUP_KEY, "Group by tag"),
    ];
    for (rows, new) in [
        (data.get_update_prefs(), update_prefs),
        (data.get_check_prefs(), check_prefs),
        (data.get_notify_prefs(), notify_prefs),
        (data.get_source_prefs(), source_prefs),
        (data.get_list_prefs(), list_prefs),
    ] {
        if let Some(rows) = rows.as_any().downcast_ref::<VecModel<Choice>>() {
            update_rows(rows, new);
        }
    }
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

fn category_matches(name: &str, query: &str) -> bool {
    name.to_lowercase().contains(&query.trim().to_lowercase())
}

pub(super) fn wire(
    ui: &MainWindow,
    backend: &Backend,
    state: &Rc<RefCell<State>>,
    refresh: Rc<impl Fn() + 'static>,
) {
    let data = ui.global::<SettingsData>();
    let style = ui.global::<Style>();
    style.on_category_color(|id, dark| {
        view::category_hue(id.as_str())
            .map(|hue| color(&view::hue_color(hue, dark)))
            .unwrap_or_default()
    });
    style.on_tag_color(|tag, dark| color(&view::hue_color(view::tag_hue(tag.as_str()), dark)));
    style.on_tag_fill(|tag, dark| color(&view::hue_fill(view::tag_hue(tag.as_str()), dark)));
    style.set_preview_icons(model(
        ["update", "health", "palette"]
            .into_iter()
            .map(|name| icon(name, "#ffffff"))
            .collect(),
    ));
    style.set_nav_icons(model(
        ["apps", "search", "installed", "settings", "misc"]
            .into_iter()
            .map(|name| icon(name, "#ffffff"))
            .collect(),
    ));
    style.set_add_icon(icon("add", "#ffffff"));
    style.set_check_icon(icon("check", "#ffffff"));
    style.set_chevron_icon(icon("chevron", "#ffffff"));
    data.on_category_matches(|name, query| category_matches(&name, &query));
    data.on_category_target(|query, from, step, include_collapse| {
        let count = view::SETTINGS_SECTIONS.len() as i32;
        let candidates: Vec<_> = (0..count + i32::from(include_collapse))
            .filter(|&i| {
                i == count || category_matches(view::SETTINGS_SECTIONS[i as usize].name, &query)
            })
            .collect();
        let first = candidates.first().copied().unwrap_or(from);
        let last = candidates.last().copied().unwrap_or(from);
        match step {
            -2 => first,
            2 => last,
            -1 => candidates
                .iter()
                .rev()
                .copied()
                .find(|&i| i < from)
                .unwrap_or(last),
            _ => candidates
                .iter()
                .copied()
                .find(|&i| i > from)
                .unwrap_or(first),
        }
    });
    data.set_health_intro(view::HEALTH_INTRO.into());
    data.set_sources_intro(view::SOURCES_INTRO.into());
    data.set_proxy_note(view::PROXY_NOTE.into());
    data.set_about(format!("{}\n\n{}", view::ABOUT_TEXT, view::ABOUT_CREDITS).into());
    data.set_about_note(view::ABOUT_NOTE.into());
    data.set_build(format!("Build {}", discoverium_platform::BUILD).into());
    data.set_licence(view::ICON_LICENCE.into());
    data.set_accents(model(
        view::ACCENT_PRESETS
            .iter()
            .map(|v| AccentItem {
                value: (*v).into(),
                paint: color(v),
                mark: color(view::on_accent(v)),
            })
            .collect(),
    ));
    data.set_checks(model(Vec::<Choice>::new()));
    data.set_update_prefs(model(Vec::<Choice>::new()));
    data.set_check_prefs(model(Vec::<Choice>::new()));
    data.set_notify_prefs(model(Vec::<Choice>::new()));
    data.set_source_prefs(model(Vec::<Choice>::new()));
    data.set_list_prefs(model(Vec::<Choice>::new()));
    data.set_log(model(Vec::<LogLine>::new()));
    let b = backend.clone();
    data.on_records(move |what, _| {
        use records::ExportFormat;
        let export = |f: ExportFormat| match files::pick_folder_titled("Pick where to save the export") {
            None => String::new(),
            Some(dir) => b.export_to(f, &dir).map_or_else(|e| e.to_string(), |p| format!("Saved {}", p.display())),
        };
        match what.as_str() {
            "export" => export(ExportFormat::Discoverium),
            "export-obtainium" => export(ExportFormat::Obtainium),
            "import" => match files::pick_json() {
                None => String::new(),
                Some(p) => match std::fs::read_to_string(&p) {
                    Err(e) => e.to_string(),
                    Ok(t) => b.import(&t).map_or_else(|e| e.to_string(), |r| r.text()),
                },
            },
            "show-log" => files::show_in_folder(&b.log_path()).err().map(|e| e.to_string()).unwrap_or_default(),
            "clear-log" => {
                b.clear_log();
                String::new()
            }
            // "refresh-log": the filter changed; the next refresh redraws.
            _ => {
                b.poke();
                String::new()
            }
        }
        .into()
    });
    let b = backend.clone();
    data.on_pref(move |key, index| {
        let i = index.max(0) as usize;
        // Defaults are saved as no value, as in Tauri.
        let value: service::UiValue = match key.as_str() {
            records::CHECK_INTERVAL => records::INTERVALS.get(i).filter(|(m, _)| *m != 0).map_or(Default::default(), |(m, _)| (*m).into()),
            view::MIN_AGE_HOURS_KEY => service::MIN_AGE_HOUR_OPTIONS.get(i).filter(|h| **h != 0).map_or(Default::default(), |h| (*h).into()),
            order::SORT_KEY => order::SORTS.get(i).filter(|(k, _)| *k != "nameAuthor").map_or(Default::default(), |(k, _)| (*k).into()),
            order::ORDER_KEY => if i == 1 { "descending".into() } else { Default::default() },
            _ => if i != 0 { true.into() } else { Default::default() },
        };
        // The scheduled task follows its switch and the schedule.
        let snap = b.snapshot();
        let task_on = snap.ui.get(records::SCHEDULED_TASK).and_then(|v| v.as_bool()).unwrap_or(false);
        let mut next = snap.ui.clone();
        next.insert(key.to_string(), value.clone());
        let want = next.get(records::SCHEDULED_TASK).and_then(|v| v.as_bool()).unwrap_or(false);
        if key.as_str() == records::SCHEDULED_TASK || (task_on && key.as_str() == records::CHECK_INTERVAL) {
            if let Err(e) = discoverium_platform::schedule::set_task(want, records::task_hours(&next)) {
                b.log(true, &format!("Scheduled task: {e}"));
                b.poke();
                return;
            }
            b.log(false, if want { "Scheduled task set" } else { "Scheduled task removed" });
        }
        b.set_ui([(key.to_string(), value)].into());
    });
    data.set_tokens(model(Vec::new()));
    data.set_sections(model(Vec::new()));
    let messages = Rc::new(VecModel::from(vec![
        SharedString::default();
        view::SOURCE_TOKENS.len()
    ]));
    data.set_token_messages(ModelRc::from(messages.clone()));
    ui.set_narrow_width(view::SETTINGS_NARROW_PX);
    data.set_color_heading(view::COLOR_HEADING.into());
    data.set_color_use_heading(view::COLOR_USE_HEADING.into());
    data.set_color_elements(model(Vec::<Choice>::new()));
    data.set_colors(model(
        view::COLORS
            .iter()
            .map(|item| StyleItem {
                key: item.key.into(),
                name: item.name.into(),
                note: item.note.into(),
            })
            .collect(),
    ));
    let b = backend.clone();
    data.on_color_preset(move |mode| {
        let snap = b.snapshot();
        b.set_ui(view::color_choose(&snap.ui, mode.as_str()));
    });
    let b = backend.clone();
    data.on_color_toggle(move |key, checked| {
        b.set_ui([(key.to_string(), if checked { true.into() } else { Default::default() })].into_iter().collect());
    });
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
