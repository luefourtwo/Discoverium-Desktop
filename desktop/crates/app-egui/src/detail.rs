//! The app detail panel: facts, actions, Update health, hold, the last
//! download, and Versions (with the rollback warning) or the changelog.

use discoverium_core::health;
use discoverium_core::model::App;
use discoverium_core::service::{app_key, HealthIgnore, LaunchKind, Snapshot, TagTarget};
use discoverium_core::view;
use eframe::egui::{self, RichText};

use crate::{look, DiscoveriumApp};

impl DiscoveriumApp {
    pub(crate) fn show_versions(&mut self, app: &App) {
        self.selected = Some((app.url.clone(), app.platform));
        self.versions_open = true;
        self.confirm_version = None;
        self.open_error.clear();
        self.backend.load_versions(&app.url, app.platform, false);
    }

    pub(crate) fn health_ignore(&self, apps: &[&App], how: HealthIgnore) {
        let ids: Vec<_> = apps.iter().map(|a| (a.url.clone(), a.platform)).collect();
        self.backend.set_health_ignore(&ids, how);
    }

    pub(crate) fn detail_panel(&mut self, root: &mut egui::Ui, snap: &Snapshot, app: &App) {
        let c = self.c.clone();
        let id = (app.url.clone(), app.platform);
        let key = app_key(&app.url, app.platform);
        egui::Panel::right("detail")
            .min_size(c.scale.pane + c.scale.rail)
            .default_size(c.scale.pane + c.scale.rail + c.scale.pad * 3.0)
            .frame(c.card(0.0).fill(c.surface).inner_margin(egui::Margin::same(c.scale.pad as i8)).stroke(egui::Stroke::new(1.0, c.line)))
            .show(root, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let url = self.backend.repo_icon_url(&app.url);
                        self.icon(ui, url, &app.name, c.scale.icon_large);
                        ui.label(look::heading(&c, &app.name).size(c.scale.font_page).color(c.heading));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new("✕").color(c.muted)).frame(false)).clicked() {
                                self.selected = None;
                            }
                        });
                    });
                    ui.label(look::muted(&c, format!("by {}", app.author)));
                    ui.hyperlink(&app.url);
                    ui.add_space(c.scale.gap);
                    egui::Grid::new("facts").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                        let mut row = |k: &str, v: String| {
                            ui.label(look::muted(&c, k));
                            ui.label(v);
                            ui.end_row();
                        };
                        row("Platform", view::os_label(app.platform).into());
                        row("Installed", app.installed_version.clone().unwrap_or_else(|| "not installed".into()));
                        row("Latest", app.latest_version.clone());
                        row("Released", app.release_date.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default());
                        row("Download", view::asset_text(app));
                    });
                    ui.add_space(c.scale.gap);
                    ui.horizontal_wrapped(|ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        if app.latest_asset.is_some() && look::primary(ui, &c, true, "⬇ Download").clicked() {
                            self.backend.download(&app.url, app.platform);
                        }
                        if ui.button("Check").clicked() {
                            self.backend.check(Some(id.clone()));
                        }
                        if ui.button("Guess tags").on_hover_text("Guess again from the catalog and the repo's GitHub topics; tags you removed stay removed").clicked() {
                            self.backend.guess_tags(&[TagTarget::App { url: app.url.clone(), os: app.platform }]);
                        }
                        if look::toggle(ui, &c, self.versions_open, "Versions").clicked() {
                            if self.versions_open {
                                self.versions_open = false;
                            } else {
                                self.show_versions(app);
                            }
                        }
                        if look::danger(ui, &c, true, "Remove").clicked() {
                            self.backend.remove(&app.url, app.platform);
                            self.selected = None;
                        }
                    });
                    self.health_box(ui, snap, app);
                    if app.held {
                        look::warn_box(ui, &c, |ui| {
                            ui.label(view::held_text(app.installed_version.as_deref()));
                            if look::mini(ui, true, "Release hold").clicked() {
                                self.backend.set_hold(&app.url, app.platform, false);
                            }
                        });
                    }
                    if let Some(dl) = snap.downloads.get(&key) {
                        look::form_box(ui, &c, |ui| {
                            let file = dl.path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                            ui.horizontal_wrapped(|ui| {
                                ui.label(look::heading(&c, format!("Downloaded {}", dl.version)));
                                ui.label(format!(": {file}"));
                            });
                            ui.label(look::small_muted(&c, view::checksum_text(dl.verified)));
                            ui.horizontal_wrapped(|ui| {
                                let open = if dl.kind == LaunchKind::Installer {
                                    look::primary(ui, &c, true, "Run installer").on_hover_text(view::RUN_INSTALLER_TIP)
                                } else {
                                    ui.button("Show in folder")
                                };
                                if open.clicked() {
                                    self.open_error = match self.backend.open_download(&app.url, app.platform) {
                                        Ok(()) => String::new(),
                                        Err(e) => e.to_string(),
                                    };
                                }
                                if dl.kind == LaunchKind::Archive {
                                    ui.label(look::small_muted(&c, "Portable: unpack it where you like; nothing to install."));
                                }
                                if !app.held && dl.version != app.latest_version && ui.button("Stay on this version").on_hover_text("Hide the update badge for this app until you release it").clicked() {
                                    self.backend.set_hold(&app.url, app.platform, true);
                                }
                            });
                            if !self.open_error.is_empty() {
                                let e = self.open_error.clone();
                                look::warn_box(ui, &c, |ui| ui.label(e));
                            }
                        });
                    }
                    ui.add_space(c.scale.gap);
                    if self.versions_open {
                        self.versions(ui, snap, app);
                    } else {
                        ui.label(look::heading(&c, "Changelog").size(c.scale.font_title).color(c.heading));
                        c.card(6.0).fill(c.raised).inner_margin(egui::Margin::same(c.scale.gap as i8)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(app.changelog.as_deref().unwrap_or("—")).monospace().size(c.scale.font_small));
                        });
                    }
                });
            });
    }

    fn health_box(&mut self, ui: &mut egui::Ui, snap: &Snapshot, app: &App) {
        let c = self.c.clone();
        let hr = health::report_now(app, &snap.ui);
        if hr.has_issues() {
            let mut go = false;
            look::warn_box(ui, &c, |ui| {
                ui.horizontal(|ui| {
                    ui.label(look::heading(&c, "Update health"));
                    if look::link(ui, &c, "Open in Settings").clicked() {
                        go = true;
                    }
                });
                for l in &hr.labels {
                    ui.label(format!("• {l}"));
                }
                ui.horizontal(|ui| {
                    if look::mini(ui, true, "Ignore for this version").clicked() {
                        self.health_ignore(&[app], HealthIgnore::Version);
                    }
                    if look::danger_mini(ui, &c, true, "Ignore permanently").clicked() {
                        self.health_ignore(&[app], HealthIgnore::Always);
                    }
                });
            });
            if go {
                self.go_settings("health");
            }
        } else if hr.ignored {
            ui.horizontal_wrapped(|ui| {
                let how = if app.health.enabled { "for the current version" } else { "permanently" };
                ui.label(look::muted(&c, format!("Update health checks are ignored for this app ({how}).")));
                if look::mini(ui, true, "Restore").clicked() {
                    self.health_ignore(&[app], HealthIgnore::Watch);
                }
            });
        }
        egui::CollapsingHeader::new("Update health settings for this app").id_salt(("healthover", &app.url)).show(ui, |ui| {
            {
                for check in &view::HEALTH_CHECKS {
                    let cur = view::health_override(app, check);
                    let mut pick = cur.clone();
                    ui.push_id(check.per_app, |ui| {
                        if check.options.is_empty() {
                            let mut on = match cur.as_str() {
                                "on" => true,
                                "off" => false,
                                _ => view::health_bool(&snap.ui, check),
                            };
                            if look::setting_toggle(ui, &c, &mut on, check.label, check.label).changed() {
                                pick = if on { "on" } else { "off" }.into();
                            }
                            let mut inherit = cur.is_empty();
                            let inherit_label = format!("Use global setting for {}", check.label);
                            if look::setting_toggle(ui, &c, &mut inherit, "Use global setting", &inherit_label).changed() {
                                pick = if inherit { String::new() } else if on { "on".into() } else { "off".into() };
                            }
                        } else {
                            ui.label(look::small_muted(&c, check.label));
                            let choices = view::health_override_choices(&snap.ui, check);
                            let shown = choices.iter().find(|(v, _)| *v == cur).map_or(&cur, |(_, label)| label);
                            look::dropdown(&c, "threshold", shown.as_str()).show_ui(ui, |ui| {
                                for (value, label) in choices {
                                    ui.selectable_value(&mut pick, value, label);
                                }
                            });
                        }
                    });
                    if pick != cur {
                        let value = if pick.is_empty() { serde_json::Value::Null } else { pick.into() };
                        self.backend.set_app_settings(&[(app.url.clone(), app.platform)], &[(check.per_app.to_string(), value)].into_iter().collect());
                    }
                    ui.add_space(2.0);
                }
            }
        });
    }

    fn versions(&mut self, ui: &mut egui::Ui, snap: &Snapshot, app: &App) {
        let c = self.c.clone();
        let key = app_key(&app.url, app.platform);
        let vl = snap.versions.get(&key);
        let pre = snap.ui.get("show_prereleases").and_then(|v| v.as_bool()).unwrap_or(false);
        ui.label(look::heading(&c, "Versions").size(c.scale.font_title).color(c.heading));
        if let Some(v) = self.confirm_version.clone() {
            look::warn_box(ui, &c, |ui| {
                ui.label(look::bold(format!("Going back from {} to {v}.", app.installed_version.as_deref().unwrap_or(""))));
                ui.label(view::ROLLBACK_INSTALLER);
                ui.label(view::ROLLBACK_SETTINGS);
                ui.horizontal(|ui| {
                    if look::primary(ui, &c, true, &format!("Download {v}")).clicked() {
                        self.confirm_version = None;
                        self.backend.download_version(&app.url, app.platform, &v);
                    }
                    if ui.button("Cancel").clicked() {
                        self.confirm_version = None;
                    }
                });
            });
        }
        if let Some(e) = vl.and_then(|v| v.error.clone()) {
            look::warn_box(ui, &c, |ui| ui.label(e));
        }
        let items: Vec<_> = vl.map(|v| v.items.iter().filter(|x| pre || !x.prerelease || x.installed).collect()).unwrap_or_default();
        for v in &items {
            let off = v.asset.is_none();
            c.card(6.0).fill(if c.style.key == "default" { egui::Color32::TRANSPARENT } else { c.surface }).stroke(egui::Stroke::new(1.0, c.line)).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if off {
                    ui.multiply_opacity(0.6);
                }
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width() - 140.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(look::bold(&v.version));
                            if v.installed {
                                look::badge(ui, &c, look::Badge::Neutral, "installed");
                            }
                            if v.latest {
                                look::badge(ui, &c, look::Badge::Neutral, "latest");
                            }
                            if v.prerelease {
                                look::badge(ui, &c, look::Badge::Neutral, "pre-release");
                            }
                        });
                        let mut line = v.date.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default();
                        if let Some(a) = &v.asset {
                            line.push_str(&format!(" · {}", a.name));
                            if a.digest.is_some() {
                                line.push_str(" · checksum");
                            }
                        }
                        ui.label(look::small_muted(&c, line));
                        if off {
                            ui.label(look::small_muted(&c, v.no_file.clone().unwrap_or_default()));
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let tip = v.asset.as_ref().map(|a| format!("Download {}", a.name)).or_else(|| v.no_file.clone()).unwrap_or_default();
                        if look::mini(ui, !off, "Download").on_hover_text(tip.clone()).on_disabled_hover_text(tip).clicked() {
                            if v.older {
                                self.confirm_version = Some(v.version.clone());
                            } else {
                                self.backend.download_version(&app.url, app.platform, &v.version);
                            }
                        }
                        let open = self.open_notes.as_deref() == Some(v.version.as_str());
                        if look::mini(ui, true, if open { "Hide notes" } else { "Notes" }).clicked() {
                            self.open_notes = if open { None } else { Some(v.version.clone()) };
                        }
                    });
                });
                if self.open_notes.as_deref() == Some(v.version.as_str()) {
                    c.card(6.0).fill(c.raised).inner_margin(egui::Margin::same(c.scale.gap as i8)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(v.notes.as_deref().filter(|n| !n.is_empty()).unwrap_or("No release notes.")).monospace().size(c.scale.font_small));
                    });
                }
            });
            ui.add_space(c.scale.gap / 2.0);
        }
        match vl {
            Some(v) if v.loading => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(look::muted(&c, "Loading releases…"));
                });
            }
            Some(v) if v.more => {
                if ui.button("Load more (one GitHub request)").clicked() {
                    self.backend.load_versions(&app.url, app.platform, true);
                }
            }
            Some(v) if v.items.is_empty() && v.error.is_none() => {
                ui.label(look::muted(&c, "No releases found."));
            }
            _ => {}
        }
        if !pre && vl.is_some_and(|v| v.items.iter().any(|x| x.prerelease && !x.installed)) {
            ui.label(look::muted(&c, "Pre-releases are hidden; turn them on in Settings."));
        }
    }
}
