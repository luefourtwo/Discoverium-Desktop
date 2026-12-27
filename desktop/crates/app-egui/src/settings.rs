//! Settings: categories on the left (icons, names, collapsible), the
//! chosen one on the right. Lists, texts and defaults from the core.

use std::sync::atomic::Ordering;

use discoverium_core::health;
use discoverium_core::model::App;
use discoverium_core::service::{HealthIgnore, Snapshot};
use discoverium_core::view;
use eframe::egui::{self, RichText};
use serde_json::Value;

use crate::{look, DiscoveriumApp};

impl DiscoveriumApp {
    fn settings_section(&mut self, ui: &mut egui::Ui, snap: &Snapshot, section: &str) {
        match section {
            "health" => self.health_section(ui, snap),
            "sources" => self.sources_section(ui, snap),
            "appearance" => self.appearance_section(ui, snap),
            "about" => self.about_section(ui),
            _ => self.updates_section(ui, snap),
        }
    }

    pub(crate) fn settings_tab(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let c = self.c.clone();
        let scale = c.scale;
        let mut section = view::settings_section(&snap.ui);
        let narrow = ui.available_width() < scale.pane + scale.pane_collapsed * 4.0;
        let icons_only = snap.ui.get("settings_collapsed").and_then(Value::as_bool).unwrap_or(false);
        let collapsed = narrow || icons_only;
        let flagged = self.health_flagged(snap).len();
        let width = if collapsed { scale.pane_collapsed } else { scale.pane };
        let sidebar_fill = if c.style.key == "liquid" {
            self.backdrop_fill(c.surface, c.style.chrome_alpha)
        } else {
            c.bg
        };
        let height = ui.available_height();
        egui::Panel::left("settings-sidebar").exact_size(width)
            .frame(egui::Frame::new().fill(sidebar_fill)
                .inner_margin(egui::Margin::symmetric((scale.gap / 2.0) as i8, 0)))
            .show(ui, |ui| {
                ui.set_height(height);
                ui.spacing_mut().item_spacing.y = scale.gap / 4.0;
                egui::Panel::bottom("settings-collapse").exact_size(scale.pane_item)
                    .frame(egui::Frame::new()).show(ui, |ui| {
                        let (icon, label) = if collapsed { ("expand", "Show names") } else { ("collapse", "Icons only") };
                        ui.add_enabled_ui(!narrow, |ui| {
                            if self.pane_item(ui, collapsed, false, (icon, icon), label, 0).clicked() {
                                self.set_ui("settings_collapsed", if icons_only { Value::Null } else { Value::Bool(true) });
                            }
                        }).response.on_disabled_hover_text("Widen the window to show category names");
                    });
                if !collapsed {
                    let response = look::field(ui, &c, &mut self.settings_query, "Search settings", ui.available_width(), scale.control_small, true);
                    look::search_icon(&mut self.icons, ui, &c, response.rect);
                    ui.add_space(scale.gap / 2.0);
                }
                let query = if collapsed { String::new() } else { self.settings_query.trim().to_lowercase() };
                egui::ScrollArea::vertical().id_salt("settings-categories").auto_shrink([false, false]).show(ui, |ui| {
                    let mut ids = Vec::new();
                    let mut focus = None;
                    let mut group = "";
                    for s in view::SETTINGS_SECTIONS {
                        if !s.name.to_lowercase().contains(&query) {
                            continue;
                        }
                        let next_group = match s.key {
                            "updates" | "health" => "Updates",
                            "sources" => "Accounts",
                            "appearance" => "Personalization",
                            _ => "Discoverium",
                        };
                        if !collapsed && group != next_group {
                            ui.add_space(scale.gap);
                            ui.horizontal(|ui| {
                                ui.add_space(scale.gap);
                                ui.label(look::heading(&c, next_group).size(scale.font_small).color(c.muted));
                            });
                            group = next_group;
                        }
                        let badge = if s.key == "health" { flagged } else { 0 };
                        let r = ui.push_id(s.key, |ui| self.pane_item(ui, collapsed, section == s.key, (s.key, s.icon), s.name, badge)).inner;
                        if r.has_focus() { focus = Some(ids.len()); }
                        ids.push(r.id);
                        if r.clicked() {
                            section = s.key;
                            self.go_settings(section);
                        }
                    }
                    if ids.is_empty() {
                        ui.label(look::small_muted(&c, "No matching settings"));
                    }
                    if let Some(i) = focus {
                        let n = ids.len();
                        let next = ui.input(|input| {
                            if input.key_pressed(egui::Key::ArrowDown) { Some((i + 1) % n) }
                            else if input.key_pressed(egui::Key::ArrowUp) { Some((i + n - 1) % n) }
                            else if input.key_pressed(egui::Key::Home) { Some(0) }
                            else if input.key_pressed(egui::Key::End) { Some(n - 1) }
                            else { None }
                        });
                        if let Some(next) = next { ui.memory_mut(|m| m.request_focus(ids[next])); }
                    }
                    look::reveal_focus(ui);
                });
            });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(self.backdrop_fill(c.bg, 1.0))
            .inner_margin(egui::Margin { top: 0, ..egui::Margin::same(scale.pad as i8) }))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt(("settings", section)).auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(ui.available_width().min(scale.pane + scale.rail * 6.5));
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                    self.settings_section(ui, snap, section);
                    look::reveal_focus(ui);
                });
            });
    }

    fn pane_item(&mut self, ui: &mut egui::Ui, collapsed: bool, active: bool, (category, icon): (&str, &'static str), name: &str, badge: usize) -> egui::Response {
        let c = &self.c;
        let scale = c.scale;
        let width = ui.available_width();
        let (rect, r) = ui.allocate_exact_size(egui::vec2(width, scale.pane_item), egui::Sense::click());
        let label = if badge == 0 { name.to_owned() } else { format!("{name}, {badge} flagged") };
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), active, &label));
        let (fill, fg) = match (c.style.key, active) {
            ("material", true) => (c.selected, c.on_selected),
            ("liquid", true) => (look::blend(c.accent, c.rail, 0.22), c.text),
            ("redmond", true) => (c.text.gamma_multiply(0.07), c.text),
            (_, true) => (c.accent.gamma_multiply(0.22), c.text),
            _ => (egui::Color32::TRANSPARENT, c.text),
        };
        let radius = match c.style.key { "material" => 255.0, "redmond" => 4.0, "liquid" => 8.0, _ => 6.0 };
        let p = ui.painter();
        p.rect_filled(rect, radius, if active { fill } else { look::state_fill(&r, fg, fill) });
        if active && c.style.key == "redmond" {
            look::nav_marker(ui, c, rect);
        }
        let x = if collapsed { rect.center().x } else { rect.left() + scale.gap + scale.icon / 2.0 };
        let icon_rect = egui::Rect::from_center_size(egui::pos2(x, rect.center().y), egui::Vec2::splat(scale.icon));
        self.icons.paint(ui, icon, icon_rect, c.icon_tint(category));
        if !collapsed {
            let text = if badge > 0 { format!("{name} ({badge})") } else { name.to_owned() };
            let text = if active { look::heading(c, text) } else { RichText::new(text) };
            let left = icon_rect.right() + scale.gap;
            let galley = egui::WidgetText::from(text.size(scale.font_body).color(fg)).into_galley(
                ui, Some(egui::TextWrapMode::Truncate), (rect.right() - left - scale.gap).max(0.0), egui::TextStyle::Body,
            );
            p.galley(egui::pos2(left, rect.center().y - galley.size().y / 2.0), galley, fg);
        }
        look::focus_ring(ui, &r, radius, c.focus());
        r.on_hover_text(label)
    }

    fn heading(&self, ui: &mut egui::Ui, text: &str) {
        let c = &self.c;
        ui.label(look::heading(c, text).size(c.scale.font_page).color(c.text));
    }

    fn subheading(&self, ui: &mut egui::Ui, text: &str) {
        let c = &self.c;
        ui.add_space(c.scale.section_gap - c.scale.gap);
        let color = if c.style.key == "material" { c.accent } else { c.text };
        ui.label(look::heading(c, text).size(c.scale.font_body).color(color));
    }

    fn updates_section(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        self.heading(ui, "Updates");
        self.subheading(ui, "Versions");
        let prereleases = "Show pre-releases (betas, release candidates) in version lists";
        let mut on = snap.ui.get("show_prereleases").and_then(|v| v.as_bool()).unwrap_or(false);
        if toggle_card(ui, &self.c, &mut on, prereleases) {
            self.set_ui("show_prereleases", Value::Bool(on));
        }
        self.subheading(ui, view::CLOSE_TO_TRAY_HEADING);
        let mut tray = view::close_to_tray(&snap.ui);
        if toggle_card(ui, &self.c, &mut tray, view::CLOSE_TO_TRAY_LABEL) {
            self.set_ui(view::CLOSE_TO_TRAY, Value::Bool(tray));
        }
        ui.label(look::small_muted(&self.c, view::CLOSE_TO_TRAY_NOTE));
    }

    pub(crate) fn health_flagged<'a>(&self, snap: &'a Snapshot) -> Vec<&'a App> {
        let mut v: Vec<&App> = snap.apps.iter().filter(|a| {
            let r = health::report_now(a, &snap.ui);
            !r.hidden && r.has_issues()
        }).collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }

    fn health_section(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let c = self.c.clone();
        self.heading(ui, "Update health");
        ui.label(look::muted(&c, view::HEALTH_INTRO));
        ui.add_space(c.scale.gap);
        settings_card(ui, &c, |ui| {
                for (i, check) in view::HEALTH_CHECKS.iter().enumerate() {
                    if i > 0 { settings_divider(ui, &c); }
                    if check.options.is_empty() {
                        let mut on = view::health_bool(&snap.ui, check);
                        if look::setting_toggle(ui, &c, &mut on, check.label, check.label).changed() {
                            self.set_ui(check.global, Value::Bool(on));
                        }
                    } else {
                        let cur = view::health_number(&snap.ui, check);
                        let mut pick = cur;
                        let height = c.scale.row;
                        let width = ui.available_width();
                        let select_width = (c.scale.pad * 7.0).min(width / 3.0);
                        ui.allocate_ui_with_layout(egui::vec2(width, height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add_space(c.scale.pad);
                            ui.add_sized([(width - c.scale.pad * 2.0 - select_width - c.scale.gap).max(1.0), height], egui::Label::new(RichText::new(check.label)
                                .size(c.scale.font_body)).wrap());
                            look::dropdown(&c, check.global, view::health_unit(cur, check.unit)).width(select_width).show_ui(ui, |ui| {
                                    for n in check.options {
                                        ui.selectable_value(&mut pick, *n, view::health_unit(*n, check.unit));
                                    }
                                });
                        });
                        if pick != cur { self.set_ui(check.global, Value::from(pick)); }
                    }
                }
                for (key, text) in [(health::SHOW_INDICATOR, "Show an indicator in the app list"), (health::HIDE_NON_INSTALLED, "Hide non-installed apps")] {
                    settings_divider(ui, &c);
                    let mut on = health::global_bool(&snap.ui, key);
                    if look::setting_toggle(ui, &c, &mut on, text, text).changed() {
                        self.set_ui(key.0, Value::Bool(on));
                    }
                }
            });
        let flagged = self.health_flagged(snap);
        let mut ignored: Vec<&App> = snap.apps.iter().filter(|a| {
            let r = health::report_now(a, &snap.ui);
            !r.hidden && r.ignored
        }).collect();
        ignored.sort_by(|a, b| a.name.cmp(&b.name));
        ui.add_space(c.scale.gap);
        if flagged.is_empty() && ignored.is_empty() {
            ui.label(look::muted(&c, "No update health issues detected."));
        }
        if !flagged.is_empty() {
            ui.horizontal(|ui| {
                ui.label(look::heading(&c, format!("Detected apps ({})", flagged.len())).size(c.scale.font_title).color(c.heading));
                if look::mini(ui, true, "Ignore all for this version").on_hover_text("Hide these warnings until each app's latest version changes").clicked() {
                    self.health_ignore(&flagged, HealthIgnore::Version);
                }
            });
            for app in &flagged {
                let labels = health::report_now(app, &snap.ui).labels;
                self.health_row(ui, app, |this, ui| {
                    ui.label(look::small_muted(&this.c, format!("{} · {}", app.author, if app.latest_version.is_empty() { "…" } else { &app.latest_version })));
                    for l in &labels {
                        ui.label(format!("• {l}"));
                    }
                }, |this, ui| {
                    if look::danger(ui, &c, true, "Ignore permanently").clicked() {
                        this.health_ignore(&[app], HealthIgnore::Always);
                    }
                    if ui.button("Ignore for this version").on_hover_text("Hide these warnings until the latest version changes").clicked() {
                        this.health_ignore(&[app], HealthIgnore::Version);
                    }
                    if ui.button("Details").clicked() {
                        this.selected = Some((app.url.clone(), app.platform));
                    }
                });
            }
        }
        if !ignored.is_empty() {
            ui.add_space(c.scale.gap);
            ui.label(look::heading(&c, format!("Ignored apps ({})", ignored.len())).size(c.scale.font_title).color(c.heading));
            for app in &ignored {
                let how = if app.health.enabled { "Ignored for the current version" } else { "Ignored permanently" };
                self.health_row(ui, app, |this, ui| {
                    ui.label(look::small_muted(&this.c, how));
                }, |this, ui| {
                    if ui.button("Restore").clicked() {
                        this.health_ignore(&[app], HealthIgnore::Watch);
                    }
                });
            }
        }
    }

    /// An app in the Update health lists: icon, name, details, buttons
    /// (added right to left).
    fn health_row(&mut self, ui: &mut egui::Ui, app: &App, details: impl FnOnce(&mut Self, &mut egui::Ui), buttons: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let c = self.c.clone();
        c.card(8.0).stroke(egui::Stroke::new(1.0, c.line)).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let url = self.backend.repo_icon_url(&app.url);
                self.icon(ui, url, &app.name, 32.0);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 380.0).max(200.0));
                    ui.label(look::bold(&app.name));
                    details(self, ui);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    buttons(self, ui)
                });
            });
        });
        ui.add_space(c.scale.gap / 2.0);
    }

    fn sources_section(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let c = self.c.clone();
        self.heading(ui, "Source-specific");
        ui.label(look::muted(&c, view::SOURCES_INTRO));
        if let Some(e) = &snap.sources.secrets_error {
            ui.label(RichText::new(e).color(c.danger_text));
        }
        for t in &view::SOURCE_TOKENS {
            let set = view::token_is_set(&snap.sources, t.key);
            ui.add_space(c.scale.gap);
            settings_block(ui, &c, |ui| {
                ui.horizontal(|ui| {
                    ui.label(look::heading(&c, t.name));
                    look::badge(ui, &c, look::Badge::Neutral, if set { "set" } else { "not set" });
                });
                let mut draft = self.token_draft.remove(t.key).unwrap_or_default();
                let showing = self.token_show.contains(t.key);
                let mut save = false;
                ui.horizontal(|ui| {
                    let hint = if set { "Saved. Type a new one to replace it" } else { "Paste a token" };
                    let r = ui.add(egui::TextEdit::singleline(&mut draft).password(!showing).hint_text(hint).desired_width(320.0));
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        save = true;
                    }
                    let has = !draft.trim().is_empty();
                    if ui.button(if showing { "Hide" } else { "Show" }).on_hover_text(if showing { "Hide what you typed" } else { "Show what you typed" }).clicked() {
                        if showing {
                            self.token_show.remove(t.key);
                        } else {
                            self.token_show.insert(t.key);
                        }
                    }
                    if look::primary(ui, &c, has, "Save").clicked() {
                        save = true;
                    }
                    if t.testable {
                        let testing = self.token_testing.load(Ordering::Relaxed);
                        if look::button(ui, !testing, if testing { "Testing…" } else { "Test" })
                            .on_hover_text("Ask GitHub how many requests are left with this token (the typed one, or the saved one)")
                            .clicked()
                        {
                            let typed = Some(draft.trim().to_string()).filter(|s| !s.is_empty());
                            let msgs = self.token_msg.clone();
                            let busy = self.token_testing.clone();
                            let ctx = ui.ctx().clone();
                            let key = t.key.to_string();
                            busy.store(true, Ordering::Relaxed);
                            let was_typed = typed.is_some();
                            self.backend.test_github_token_then(typed, move |r| {
                                let m = match r {
                                    Ok(r) => (true, view::rate_limit_text(&r, was_typed)),
                                    Err(e) => (false, e.to_string()),
                                };
                                msgs.lock().unwrap().insert(key, m);
                                busy.store(false, Ordering::Relaxed);
                                ctx.request_repaint();
                            });
                        }
                    }
                    if look::danger(ui, &c, set, "Remove").clicked() {
                        let m = match self.backend.set_source_token(t.key, None) {
                            Ok(()) => (true, "Removed.".to_string()),
                            Err(e) => (false, e.to_string()),
                        };
                        self.token_msg.lock().unwrap().insert(t.key.to_string(), m);
                    }
                });
                if save {
                    let value = draft.trim().to_string();
                    if !value.is_empty() {
                        let m = match self.backend.set_source_token(t.key, Some(&value)) {
                            Ok(()) => {
                                draft.clear();
                                self.token_show.remove(t.key);
                                (true, "Saved in Credential Manager.".to_string())
                            }
                            Err(e) => (false, e.to_string()),
                        };
                        self.token_msg.lock().unwrap().insert(t.key.to_string(), m);
                    }
                }
                self.token_draft.insert(t.key, draft);
                ui.horizontal_wrapped(|ui| {
                    ui.label(look::small_muted(&c, t.note));
                    if look::link(ui, &c, "How to create one").clicked() {
                        let _ = discoverium_platform::files::open_url(t.help);
                    }
                });
                if let Some((ok, text)) = self.token_msg.lock().unwrap().get(t.key).cloned() {
                    ui.label(RichText::new(text).size(c.scale.font_small).color(if ok { c.accent_text } else { c.danger_text }));
                }
            });
        }
        ui.add_space(c.scale.gap);
        settings_block(ui, &c, |ui| {
            ui.label(look::heading(&c, "GitHub request proxy"));
            let mut text = self.proxy_draft.clone().unwrap_or_else(|| snap.sources.gh_req_prefix.clone());
            let mut save = false;
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut text).hint_text("gh-proxy.com (leave empty for none)").desired_width(320.0));
                if r.changed() {
                    self.proxy_draft = Some(text.clone());
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    save = true;
                }
                if look::primary(ui, &c, self.proxy_draft.is_some(), "Save").clicked() {
                    save = true;
                }
            });
            if save {
                let v = self.proxy_draft.take().unwrap_or_default();
                let m = match self.backend.set_github_proxy(&v) {
                    Ok(()) => (true, if v.trim().is_empty() { "Saved. No proxy.".to_string() } else { "Saved. GitHub requests go through the proxy.".to_string() }),
                    Err(e) => (false, e.to_string()),
                };
                self.token_msg.lock().unwrap().insert("proxy".into(), m);
            }
            ui.label(look::small_muted(&c, view::PROXY_NOTE));
            if let Some((ok, text)) = self.token_msg.lock().unwrap().get("proxy").cloned() {
                ui.label(RichText::new(text).size(c.scale.font_small).color(if ok { c.accent_text } else { c.danger_text }));
            }
        });
    }

    fn appearance_section(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let c = self.c.clone();
        self.heading(ui, "Appearance");
        self.subheading(ui, view::STYLE_HEADING);
        let picked = view::style_key(&snap.ui);
        let card_width = (c.scale.pane - c.scale.rail).min((ui.available_width() - c.scale.gap * 2.0).max(1.0));
        let columns = |width: f32, count| (((width + c.scale.gap) / (card_width + 3.0 * c.scale.gap + 2.0)).floor() as usize).clamp(1, count);
        let style_cols = columns(ui.available_width(), view::STYLES.len());
        egui::Grid::new("styles").num_columns(style_cols).spacing(egui::Vec2::splat(c.scale.gap)).show(ui, |ui| {
            for (index, style) in view::STYLES.iter().enumerate() {
                let on = style.key == picked;
                let mut card = choice_card(&c, on);
                let response = ui.scope_builder(egui::UiBuilder::new().id_salt(style.key).sense(egui::Sense::click()), |ui| {
                    if ui.response().hovered() {
                        card.fill = look::blend(c.text, card.fill, c.style.hover_layer);
                    }
                    card.show(ui, |ui| {
                        ui.set_width(card_width);
                        ui.set_max_width(card_width);
                        ui.label(look::heading(&c, style.name));
                        ui.label(look::small_muted(&c, style.note));
                    });
                }).response;
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, style.name));
                look::focus_ring(ui, &response, card.corner_radius.nw as f32, c.focus());
                if response.clicked() && !on {
                    self.set_ui("style", style.key.into());
                }
                if (index + 1) % style_cols == 0 {
                    ui.end_row();
                }
            }
        });
        ui.label(look::small_muted(&c, view::STYLE_NOTE));
        self.color_settings(ui, snap, card_width, columns(ui.available_width(), view::COLORS.len()));
        self.controls_preview(ui);
        self.subheading(ui, "Theme");
        let current = snap.ui.get("theme").and_then(|v| v.as_str()).unwrap_or("system").to_string();
        let windows_dark = ui.ctx().system_theme() != Some(egui::Theme::Light);
        let cols = columns(ui.available_width(), view::THEMES.len());
        egui::Grid::new("themes").num_columns(cols).spacing(egui::Vec2::splat(c.scale.gap)).show(ui, |ui| {
            for (n, th) in view::THEMES.iter().enumerate() {
                let key = if th.key == "system" { view::resolve_theme(None, windows_dark) } else { th.key };
                let p = view::palette(key);
                let on = current == th.key;
                let mut frame = choice_card(&c, on);
                let r = ui
                    .scope_builder(egui::UiBuilder::new().id_salt(("theme", th.key)).sense(egui::Sense::click()), |ui| {
                        if ui.response().hovered() {
                            frame.fill = look::blend(c.text, frame.fill, c.style.hover_layer);
                        }
                        frame.show(ui, |ui| ui.vertical(|ui| {
                            ui.set_width(card_width);
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(card_width, c.scale.control), egui::Sense::hover());
                            let w = rect.width() / 4.0;
                            let corner = frame.corner_radius.nw;
                            for (i, col) in [p.bg, p.btn, p.text, p.accent].into_iter().enumerate() {
                                let r = egui::Rect::from_min_size(rect.min + egui::vec2(w * i as f32, 0.0), egui::vec2(w, rect.height()));
                                let cr = match i {
                                    0 => egui::CornerRadius { nw: corner, sw: corner, ne: 0, se: 0 },
                                    3 => egui::CornerRadius { nw: 0, sw: 0, ne: corner, se: corner },
                                    _ => egui::CornerRadius::ZERO,
                                };
                                ui.painter().rect_filled(r, cr, look::hex(col));
                            }
                            ui.painter().rect_stroke(rect, corner, egui::Stroke::new(1.0, c.line), egui::StrokeKind::Inside);
                            ui.label(look::heading(&c, th.name));
                            if !th.note.is_empty() {
                                ui.label(look::small_muted(&c, th.note));
                            }
                        }));

                    })
                    .response;
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, th.name));
                look::focus_ring(ui, &r, frame.corner_radius.nw as f32, c.focus());
                if r.clicked() {
                    self.set_ui("theme", th.key.into());
                }
                if (n + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
        self.subheading(ui, "Accent color");
        let lk = self.look.clone();
        let saved = snap.ui.get("accent").and_then(|v| v.as_str()).map(str::to_lowercase);
        let source_accent = saved.as_deref().unwrap_or(view::palette(&lk.theme).accent);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = c.scale.gap;
            for preset in &view::ACCENT_PRESETS {
                let picked = source_accent == *preset;
                if self.swatch(ui, preset, picked).clicked() {
                    self.set_ui("accent", (*preset).into());
                }
            }
            let (r, g, b) = view::parse_hex(source_accent).unwrap_or((0, 0, 0));
            let mut rgb = [r, g, b];
            let picker = egui::color_picker::color_edit_button_srgb(ui, &mut rgb).on_hover_text("Pick any color");
            look::focus_ring(ui, &picker, c.control_radius(), c.focus());
            if picker.changed() {
                self.set_ui("accent", look::to_hex(rgb).into());
            }
            if look::button(ui, saved.is_some(), "Reset to the theme's color").clicked() {
                self.set_ui("accent", Value::Null);
            }
        });
        ui.label(look::muted(&c, "Text on accent-colored buttons switches between black and white, whichever is easier to read."));
        self.subheading(ui, "Layout");
        let mut compact = lk.compact;
        let layout = "Compact: smaller spacing and icons, more rows on screen";
        if toggle_card(ui, &c, &mut compact, layout) {
            self.set_ui("compact", Value::Bool(compact));
        }
    }

    fn swatch(&self, ui: &mut egui::Ui, preset: &str, selected: bool) -> egui::Response {
        let c = &self.c;
        let size = c.scale.swatch;
        let (rect, r) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::click());
        let color = look::hex(preset);
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, preset));
        ui.painter().circle_filled(rect.center(), size / 2.0, color);
        if selected {
            ui.painter().circle_stroke(rect.center(), size / 2.0 + 2.0, egui::Stroke::new(2.0, c.text));
            let fg = if color.r() as u32 * 299 + color.g() as u32 * 587 + color.b() as u32 * 114 > 145_000 {
                egui::Color32::BLACK
            } else {
                egui::Color32::WHITE
            };
            look::paint_check(ui, egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(c.scale.icon)), fg);
        }
        look::focus_rect(ui, &r, rect.shrink(2.0), size, c.focus());
        r.on_hover_text(preset)
    }

    fn color_settings(&self, ui: &mut egui::Ui, snap: &Snapshot, width: f32, columns: usize) {
        let c = &self.c;
        self.subheading(ui, view::COLOR_HEADING);
        let mut show_elements = false;
        egui::Grid::new("color-modes").num_columns(columns).spacing(egui::Vec2::splat(c.scale.gap)).show(ui, |ui| {
            for (i, mode) in view::COLORS.iter().enumerate() {
                let selected = mode.key == c.color;
                let mut card = choice_card(c, selected);
                let r = ui.scope_builder(egui::UiBuilder::new().id_salt(mode.key).sense(egui::Sense::click()), |ui| {
                    if ui.response().hovered() {
                        card.fill = look::blend(c.text, card.fill, c.style.hover_layer);
                    }
                    card.show(ui, |ui| {
                        ui.set_width(width);
                        ui.set_max_width(width);
                        ui.label(look::heading(c, mode.name));
                        ui.label(look::small_muted(c, mode.note));
                    });
                }).response;
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, mode.name));
                look::focus_ring(ui, &r, f32::from(card.corner_radius.nw), c.focus());
                if r.clicked() {
                    show_elements |= mode.key == "custom";
                    self.backend.set_ui(view::color_choose(&snap.ui, mode.key));
                }
                if (i + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
        self.subheading(ui, view::COLOR_USE_HEADING);
        if show_elements {
            ui.scroll_to_cursor(None);
        }
        let custom = view::color_mode(&snap.ui) == "custom";
        let used = view::color_use(&snap.ui);
        ui.label(look::small_muted(c, if custom { "Each switch is saved as you change it." } else { "Pick Custom to choose each one." }));
        settings_card(ui, c, |ui| {
            for (i, (key, name, note)) in view::COLOR_ELEMENTS.into_iter().enumerate() {
                if i > 0 {
                    settings_divider(ui, c);
                }
                let mut on = used.get(key);
                // Under Minimal or Vibrant the switches show the preset and can't change.
                let changed = ui.add_enabled_ui(custom, |ui| look::setting_toggle(ui, c, &mut on, name, note).changed()).inner;
                if changed {
                    self.backend.set_ui([(key.to_string(), if on { Value::Bool(true) } else { Value::Null })].into_iter().collect());
                }
            }
        });
    }

    fn controls_preview(&mut self, ui: &mut egui::Ui) {
        let c = &self.c;
        let s = c.scale;
        self.subheading(ui, "Preview");
        settings_block(ui, c, |ui| {
            // Disabled UI never registers focus or input. Restore normal paint opacity.
            ui.disable();
            ui.set_opacity(1.0);
            ui.horizontal_wrapped(|ui| {
                look::primary(ui, c, true, "Primary");
                look::button(ui, true, "Secondary");
                look::danger(ui, c, true, "Remove");
                look::mini(ui, true, "Small");
                let opacity = ui.opacity();
                ui.multiply_opacity(ui.visuals().disabled_alpha());
                look::button(ui, false, "Disabled");
                ui.set_opacity(opacity);
            });
            ui.horizontal_wrapped(|ui| {
                for (on, label) in [(true, "On"), (false, "Off")] {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(s.switch_w, s.switch_h), egui::Sense::hover());
                    look::paint_switch(ui, c, rect, on);
                    ui.label(label);
                }
                look::checkbox(ui, c, &mut true, "Selected");
                look::checkbox(ui, c, &mut false, "Not selected");
                look::dropdown(c, "preview-dropdown", "Dropdown").width(s.pad * 8.0).show_ui(ui, |_| {});
            });
            ui.horizontal_wrapped(|ui| {
                let width = ((ui.available_width() - s.gap) / 2.0).max(s.pad * 7.0);
                look::field(ui, c, &mut String::new(), "Text field", width, s.control, false);
                let r = look::field(ui, c, &mut String::new(), "Search", width, s.control, true);
                look::search_icon(&mut self.icons, ui, c, r.rect);
            });
            ui.horizontal_wrapped(|ui| {
                for tag in ["games", "media", "utilities"] {
                    look::tag_sample(ui, c, tag);
                }
                look::badge(ui, c, look::Badge::Update, "update");
                look::badge(ui, c, look::Badge::Current, "up to date");
                look::badge(ui, c, look::Badge::Failed, "check failed");
                for (category, icon) in [("updates", "update"), ("health", "health"), ("appearance", "palette")] {
                    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(s.icon), egui::Sense::hover());
                    self.icons.paint(ui, icon, rect, c.icon_tint(category));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(look::muted(c, "Show"));
                look::segmented(ui, c, |ui| {
                    look::segment(ui, c, true, "All", 3, 0, 3);
                    look::segment(ui, c, false, "Updates", 1, 1, 3);
                    look::segment(ui, c, false, "Held", 0, 2, 3);
                });
            });
        });
    }

    fn about_section(&mut self, ui: &mut egui::Ui) {
        let c = self.c.clone();
        self.heading(ui, "About");
        let draw = |ui: &mut egui::Ui| {
            ui.label(view::ABOUT_TEXT);
            ui.label(look::muted(&c, view::ABOUT_NOTE));
            ui.add_space(c.scale.gap);
            ui.label(RichText::new(format!("Build {}", discoverium_platform::BUILD)).monospace());
            ui.label(look::small_muted(&c, view::ICON_LICENCE));
        };
        settings_block(ui, &c, draw);
    }
}

fn settings_block(ui: &mut egui::Ui, c: &look::Colors, draw: impl FnOnce(&mut egui::Ui)) {
    c.card(8.0).fill(c.raised).inner_margin(egui::Margin::same(c.scale.pad as i8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        draw(ui);
    });
}

fn settings_card<R>(ui: &mut egui::Ui, c: &look::Colors, draw: impl FnOnce(&mut egui::Ui) -> R) -> R {
    c.card(8.0).fill(c.raised).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        draw(ui)
    }).inner
}

fn settings_divider(ui: &mut egui::Ui, c: &look::Colors) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, egui::Stroke::new(1.0, c.line));
}

fn toggle_card(ui: &mut egui::Ui, c: &look::Colors, on: &mut bool, label: &str) -> bool {
    settings_card(ui, c, |ui| look::setting_toggle(ui, c, on, label, label).changed())
}

fn choice_card(c: &look::Colors, on: bool) -> egui::Frame {
    let fill = if on && c.style.key == "material" { c.selected } else { c.raised };
    let border = if on && c.style.key != "material" { c.accent }
        else if c.style.key == "default" || c.style.key == "material" { c.line }
        else { c.card_stroke().color };
    c.card(8.0).fill(fill).stroke(egui::Stroke::new(1.0, border))
        .inner_margin(egui::Margin::same(c.scale.gap as i8))
}
