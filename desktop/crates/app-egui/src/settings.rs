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
    pub(crate) fn settings_tab(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let c = self.c.clone();
        let section = view::settings_section(&snap.ui);
        let width = ui.ctx().content_rect().width();
        let narrow = width < view::SETTINGS_NARROW_PX;
        let collapsed = view::settings_collapsed(&snap.ui, width);
        let flagged = self.health_flagged(snap).len();
        let pane_w = if collapsed { 52.0 } else { 210.0 };
        ui.horizontal_top(|ui| {
            // Left pane.
            let sidebar = ui.painter().add(egui::Shape::Noop);
            let pane = ui.allocate_ui_with_layout(egui::vec2(pane_w, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(pane_w);
                ui.spacing_mut().item_spacing.y = 2.0;
                let mut ids = Vec::new();
                let mut focused = None;
                for (i, s) in view::SETTINGS_SECTIONS.iter().enumerate() {
                    let label = if s.key == "health" && flagged > 0 { format!("{}, {flagged} flagged", s.name) } else { s.name.to_string() };
                    let badge = if s.key == "health" { flagged } else { 0 };
                    let r = self.pane_item(ui, pane_w, collapsed, section == s.key, s.icon, s.name, badge, true, &label);
                    if r.has_focus() {
                        focused = Some(i);
                    }
                    ids.push(r.id);
                    if r.clicked() && section != s.key {
                        self.set_ui("settings_section", if s.key == "updates" { Value::Null } else { s.key.into() });
                    }
                }
                // Arrow keys, Home and End move between categories.
                if let Some(i) = focused {
                    let n = ids.len();
                    let to = ui.input(|inp| {
                        if inp.key_pressed(egui::Key::ArrowDown) {
                            Some((i + 1) % n)
                        } else if inp.key_pressed(egui::Key::ArrowUp) {
                            Some((i + n - 1) % n)
                        } else if inp.key_pressed(egui::Key::Home) {
                            Some(0)
                        } else if inp.key_pressed(egui::Key::End) {
                            Some(n - 1)
                        } else {
                            None
                        }
                    });
                    if let Some(t) = to {
                        ui.memory_mut(|m| m.request_focus(ids[t]));
                    }
                }
                ui.add_space((ui.available_height() - 44.0).max(8.0));
                let (icon, name, tip) = if narrow {
                    (if collapsed { "expand" } else { "collapse" }, "Icons only", "The window is too narrow for names")
                } else if collapsed {
                    ("expand", "Show names", "Show names")
                } else {
                    ("collapse", "Icons only", "Icons only")
                };
                let r = self.pane_item(ui, pane_w, collapsed, false, icon, name, 0, !narrow, if collapsed { "Show category names" } else { "Show icons only" });
                let r = r.on_hover_text(tip);
                if r.clicked() {
                    let on = snap.ui.get("settings_collapsed").and_then(|v| v.as_bool()).unwrap_or(false);
                    self.set_ui("settings_collapsed", if on { Value::Null } else { Value::Bool(true) });
                }
            });
            if c.style.key != "default" {
                let rect = pane.response.rect.expand(2.0);
                let frame = c.card(0.0).fill(c.chrome());
                ui.painter().set(sidebar, egui::Shape::Vec(vec![
                    frame.shadow.as_shape(rect, frame.corner_radius).into(),
                    egui::Shape::rect_filled(rect, frame.corner_radius, frame.fill),
                ]));
            }
            let x = pane.response.rect.right() + 4.0;
            ui.painter().vline(x, pane.response.rect.y_range(), egui::Stroke::new(1.0, c.line));
            ui.add_space(16.0);
            // Right: the chosen category.
            if c.style.chrome_alpha < 1.0 {
                let rect = ui.available_rect_before_wrap();
                let frame = c.card(0.0).fill(self.content_fill(c.bg));
                ui.painter().add(frame.shadow.as_shape(rect, frame.corner_radius));
                ui.painter().rect_filled(rect, frame.corner_radius, frame.fill);
            }
            egui::ScrollArea::vertical().id_salt(("settings", section)).auto_shrink([false, false]).show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_max_width(ui.available_width().min(860.0));
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                    match section {
                        "health" => self.health_section(ui, snap),
                        "sources" => self.sources_section(ui, snap),
                        "appearance" => self.appearance_section(ui, snap),
                        "about" => self.about_section(ui),
                        _ => self.updates_section(ui, snap),
                    }
                });
            });
        });
    }

    /// A category button: icon (with a count badge), name unless collapsed.
    #[allow(clippy::too_many_arguments)]
    fn pane_item(&mut self, ui: &mut egui::Ui, w: f32, collapsed: bool, active: bool, icon: &'static str, name: &str, badge: usize, enabled: bool, label: &str) -> egui::Response {
        let c = self.c.clone();
        let (rect, r) = ui.allocate_exact_size(egui::vec2(w, 38.0_f32.max(c.style.control_height)), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
        let label = label.to_string();
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, active, &label));
        let p = ui.painter();
        let radius = if c.style.nav_pill || c.style.pill_buttons {
            rect.height() / 2.0
        } else if c.style.key == "default" {
            8.0
        } else {
            c.style.radius
        };
        let hover = r.hovered() && enabled;
        if active || hover {
            let base = if active {
                look::blend(c.accent, if c.style.nav_pill { c.surface } else { c.bg }, 0.22)
            } else if c.style.hover_layer > 0.0 {
                c.btn
            } else {
                c.btn_hover
            };
            let fill = if hover { look::blend(c.text, base, c.style.hover_layer) } else { base };
            p.rect_filled(rect, radius, fill);
        }
        if r.has_focus() {
            p.rect_stroke(rect.shrink(1.0), radius, egui::Stroke::new(2.0, c.accent), egui::StrokeKind::Inside);
        }
        let opacity = if enabled { 1.0 } else { 0.5 };
        let icon_x = if collapsed { rect.center().x - 10.0 } else { rect.left() + 10.0 };
        let icon_rect = egui::Rect::from_min_size(egui::pos2(icon_x, rect.center().y - 10.0), egui::vec2(20.0, 20.0));
        let tint = if active { c.accent } else { c.text };
        self.icons.paint(ui, icon, icon_rect, tint.gamma_multiply(opacity));
        if badge > 0 {
            let center = icon_rect.right_top() + egui::vec2(3.0, 2.0);
            let text = badge.to_string();
            let wdt = 16f32.max(8.0 + 6.0 * text.len() as f32);
            let b = egui::Rect::from_center_size(center, egui::vec2(wdt, 16.0));
            p.rect_filled(b, if c.style.key == "default" { 8.0 } else { c.style.radius_chip }, egui::Color32::from_rgb(0xc7, 0x7d, 0x10));
            p.text(b.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(10.0), egui::Color32::WHITE);
        }
        if !collapsed {
            let t = if active { look::bold(name) } else { RichText::new(name) };
            let galley = egui::WidgetText::from(t.color(c.text.gamma_multiply(opacity))).into_galley(ui, Some(egui::TextWrapMode::Truncate), w - 48.0, egui::TextStyle::Button);
            p.galley(egui::pos2(rect.left() + 42.0, rect.center().y - galley.size().y / 2.0), galley, c.text);
        }
        if collapsed && enabled {
            r.on_hover_text(name)
        } else {
            r
        }
    }

    fn heading(&self, ui: &mut egui::Ui, text: &str) {
        ui.label(look::heading(&self.c, text).size(15.0).color(self.c.text));
        ui.add_space(4.0);
    }

    fn subheading(&self, ui: &mut egui::Ui, text: &str) {
        ui.add_space(6.0);
        ui.label(look::heading(&self.c, text).size(15.0).color(self.c.heading));
    }

    fn updates_section(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        self.heading(ui, "Updates");
        self.subheading(ui, "Versions");
        let prereleases = "Show pre-releases (betas, release candidates) in version lists";
        let mut on = snap.ui.get("show_prereleases").and_then(|v| v.as_bool()).unwrap_or(false);
        if look::setting_toggle(ui, &self.c, &mut on, prereleases, prereleases).changed() {
            self.set_ui("show_prereleases", Value::Bool(on));
        }
        self.subheading(ui, view::CLOSE_TO_TRAY_HEADING);
        let mut tray = view::close_to_tray(&snap.ui);
        if look::setting_toggle(ui, &self.c, &mut tray, view::CLOSE_TO_TRAY_LABEL, view::CLOSE_TO_TRAY_LABEL).changed() {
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
        ui.add_space(6.0);
        egui::Grid::new("healthset").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            for check in &view::HEALTH_CHECKS {
                ui.label(check.label);
                if check.options.is_empty() {
                    let mut on = view::health_bool(&snap.ui, check);
                    if look::setting_toggle(ui, &c, &mut on, "", check.label).changed() {
                        self.set_ui(check.global, Value::Bool(on));
                    }
                } else {
                    let cur = view::health_number(&snap.ui, check);
                    let mut pick = cur;
                    egui::ComboBox::from_id_salt(check.global).selected_text(view::health_unit(cur, check.unit)).show_ui(ui, |ui| {
                        for n in check.options {
                            ui.selectable_value(&mut pick, *n, view::health_unit(*n, check.unit));
                        }
                    });
                    if pick != cur {
                        self.set_ui(check.global, Value::from(pick));
                    }
                }
                ui.end_row();
            }
            for (key, text) in [(health::SHOW_INDICATOR, "Show an indicator in the app list"), (health::HIDE_NON_INSTALLED, "Hide non-installed apps")] {
                ui.label(text);
                let mut on = health::global_bool(&snap.ui, key);
                if look::setting_toggle(ui, &c, &mut on, "", text).changed() {
                    self.set_ui(key.0, Value::Bool(on));
                }
                ui.end_row();
            }
        });
        let flagged = self.health_flagged(snap);
        let mut ignored: Vec<&App> = snap.apps.iter().filter(|a| {
            let r = health::report_now(a, &snap.ui);
            !r.hidden && r.ignored
        }).collect();
        ignored.sort_by(|a, b| a.name.cmp(&b.name));
        ui.add_space(8.0);
        if flagged.is_empty() && ignored.is_empty() {
            ui.label(look::muted(&c, "No update health issues detected."));
        }
        if !flagged.is_empty() {
            ui.horizontal(|ui| {
                ui.label(look::heading(&c, format!("Detected apps ({})", flagged.len())).size(15.0).color(c.heading));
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
                    if ui.button("Ignore permanently").clicked() {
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
            ui.add_space(6.0);
            ui.label(look::heading(&c, format!("Ignored apps ({})", ignored.len())).size(15.0).color(c.heading));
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
        ui.add_space(4.0);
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
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(look::heading(&c, t.name));
                    look::badge(ui, &c, !set, if set { "set" } else { "not set" });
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
                    ui.label(RichText::new(text).size(12.0).color(if ok { c.accent_text } else { c.danger_text }));
                }
            });
        }
        ui.add_space(8.0);
        ui.vertical(|ui| {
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
                ui.label(RichText::new(text).size(12.0).color(if ok { c.accent_text } else { c.danger_text }));
            }
        });
    }

    fn appearance_section(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let c = self.c.clone();
        self.heading(ui, "Appearance");
        self.subheading(ui, view::STYLE_HEADING);
        let picked = view::style_key(&snap.ui);
        let style_cols = (((ui.available_width() + 10.0) / 198.0).floor() as usize).clamp(1, view::STYLES.len());
        egui::Grid::new("styles").num_columns(style_cols).spacing([10.0, 10.0]).show(ui, |ui| {
            for (index, style) in view::STYLES.iter().enumerate() {
                let on = style.key == picked;
                let mut card = choice_card(&c, on);
                let response = ui.scope_builder(egui::UiBuilder::new().id_salt(style.key).sense(egui::Sense::click()), |ui| {
                    if ui.response().hovered() {
                        card.fill = look::blend(c.text, card.fill, c.style.hover_layer);
                    }
                    card.show(ui, |ui| {
                        ui.set_width(170.0);
                        ui.set_max_width(170.0);
                        ui.label(look::heading(&c, style.name));
                        ui.label(look::small_muted(&c, style.note));
                    });
                }).response;
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, style.name));
                if response.has_focus() {
                    ui.painter().rect_stroke(response.rect, card.corner_radius, egui::Stroke::new(1.0, c.accent_text), egui::StrokeKind::Inside);
                }
                if response.clicked() && !on {
                    self.set_ui("style", style.key.into());
                }
                if (index + 1) % style_cols == 0 {
                    ui.end_row();
                }
            }
        });
        ui.label(look::small_muted(&c, view::STYLE_NOTE));
        self.subheading(ui, "Theme");
        let current = snap.ui.get("theme").and_then(|v| v.as_str()).unwrap_or("system").to_string();
        let windows_dark = ui.ctx().system_theme() != Some(egui::Theme::Light);
        let cols = (((ui.available_width() + 10.0) / 198.0).floor() as usize).clamp(1, 6);
        egui::Grid::new("themes").num_columns(cols).spacing([10.0, 10.0]).show(ui, |ui| {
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
                            ui.set_width(170.0);
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(170.0, 38.0), egui::Sense::hover());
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
                if r.clicked() {
                    self.set_ui("theme", th.key.into());
                }
                if (n + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
        self.subheading(ui, "Accent colour");
        let lk = &self.look;
        let saved = snap.ui.get("accent").and_then(|v| v.as_str()).map(str::to_lowercase);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for preset in &view::ACCENT_PRESETS {
                let size = 26.0_f32.max(c.style.control_height);
                let (rect, r) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::click());
                let on = lk.accent == *preset;
                let p = ui.painter();
                p.circle_filled(rect.center(), 13.0, look::hex(preset));
                p.circle_stroke(rect.center(), 12.0, egui::Stroke::new(2.0, c.border));
                if on {
                    p.circle_stroke(rect.center(), 16.0, egui::Stroke::new(2.0, c.text));
                }
                if r.on_hover_text(*preset).clicked() {
                    self.set_ui("accent", (*preset).into());
                }
            }
            let (r, g, b) = view::parse_hex(&lk.accent).unwrap_or((0, 0, 0));
            let mut rgb = [r, g, b];
            if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).on_hover_text("Pick any colour").changed() {
                self.set_ui("accent", look::to_hex(rgb).into());
            }
            if look::button(ui, saved.is_some(), "Reset to the theme's colour").clicked() {
                self.set_ui("accent", Value::Null);
            }
        });
        ui.label(look::muted(&c, "Text on accent-coloured buttons switches between black and white, whichever is easier to read."));
        self.subheading(ui, "Layout");
        let mut compact = lk.compact;
        let layout = "Compact: smaller spacing and icons, more rows on screen";
        if look::setting_toggle(ui, &c, &mut compact, layout, layout).changed() {
            self.set_ui("compact", Value::Bool(compact));
        }
    }

    fn about_section(&mut self, ui: &mut egui::Ui) {
        let c = self.c.clone();
        self.heading(ui, "About");
        ui.label(view::ABOUT_TEXT);
        ui.label(look::muted(&c, view::ABOUT_NOTE));
        ui.add_space(6.0);
        ui.label(RichText::new(format!("Build {}", discoverium_platform::BUILD)).monospace());
        ui.label(look::small_muted(&c, view::ICON_LICENCE));
    }
}

fn choice_card(c: &look::Colors, on: bool) -> egui::Frame {
    c.card(6.0)
        .fill(c.btn)
        .stroke(egui::Stroke::new(if on { 2.0 } else { 1.0 }, if on { c.accent } else { c.border }))
        .inner_margin(egui::Margin::same(8))
}
