//! The Apps, Search and Installed tabs.

use std::collections::HashSet;

use discoverium_core::catalog::CatalogEntry;
use discoverium_core::health;
use discoverium_core::model::App;
use discoverium_core::service::{entry_tags, has_update, InstalledRow, ManualProgram, Snapshot, TagTarget};
use discoverium_core::target::Os;
use discoverium_core::view;
use eframe::egui::{self, RichText};

use crate::look;
use crate::{cell, header_cell, right_group, table_row, wrap_cell, DiscoveriumApp, Tab};

const APP_GUESS_TIP: &str = "Guess again from the catalog, the name and (for apps) the repo's GitHub topics; tags you removed stay removed";

impl DiscoveriumApp {
    pub(crate) fn apps_tab(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let c = self.c.clone();
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            if ui.button("⟳ Check all").clicked() {
                self.backend.check(None);
            }
            let r = list_field(ui, &c, &mut self.add_url, "A GitHub, GitLab or Codeberg project URL", 340.0);
            if std::mem::take(&mut self.focus_add_url) {
                r.request_focus();
                r.scroll_to_me(Some(egui::Align::Center));
            }
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let add = if c.style.key == "material" {
                look::primary(ui, &c, !self.add_url.trim().is_empty(), "Add")
            } else { ui.button("Add") };
            if (add.clicked() || enter) && !self.add_url.trim().is_empty() {
                self.backend.add_url(self.add_url.trim(), self.platform);
                self.add_url.clear();
            }
        });
        ui.add_space(c.scale.gap / 2.0);
        // Text and tag filters first ("base"), then Show.
        let tags: Vec<_> = snap.apps.iter().map(|a| snap.app_tags(a)).collect();
        let reports: Vec<health::Report> = snap.apps.iter().map(|a| health::report_now(a, &snap.ui)).collect();
        let keys: Vec<Vec<&'static str>> = snap.apps.iter().zip(&reports).map(|(a, r)| view::app_show_keys(a, has_update(a), r.has_issues())).collect();
        self.groups_bar(ui, snap);
        let info = view::tag_counts(tags.iter().map(|t| &t.tags));
        self.tag_filter_bar(ui, Tab::Apps, &info, false);
        let base: Vec<usize> = (0..snap.apps.len()).filter(|&i| self.filter.matches(&tags[i].tags)).collect();
        let base_keys: Vec<Vec<&'static str>> = base.iter().map(|&i| keys[i].clone()).collect();
        self.show_bar(ui, snap, Tab::Apps, &view::SHOW_APPS, &base_keys, view::tag_filter_active(&self.filter));
        let picked = view::show_picked(&snap.ui, "apps");
        let shown: Vec<usize> = base.into_iter().filter(|&i| view::show_passes(&picked, &keys[i])).collect();
        if snap.apps.is_empty() {
            ui.label(look::muted(&c, "No apps tracked yet. Find some in Search, or add a GitHub, GitLab or Codeberg URL above."));
            return;
        }
        // Selection: dropped when the app is gone; bulk actions act only on
        // selected apps that are shown.
        let ids: HashSet<(String, Os)> = snap.apps.iter().map(|a| (a.url.clone(), a.platform)).collect();
        self.sel_apps.retain(|k| ids.contains(k));
        let id_of = |a: &App| (a.url.clone(), a.platform);
        let chosen: Vec<(String, Os)> = shown.iter().map(|&i| id_of(&snap.apps[i])).filter(|k| self.sel_apps.contains(k)).collect();
        let hidden = self.sel_apps.len() - chosen.len();
        let n = chosen.len();
        let updates = shown.iter().map(|&i| &snap.apps[i]).filter(|a| self.sel_apps.contains(&id_of(a)) && has_update(a) && a.latest_asset.is_some()).count();
        look::form_box(ui, &c, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            if self.confirm_remove {
                ui.label(format!("Remove {n} apps from the list? Their files and installs stay."));
                if look::danger(ui, &c, true, "Remove").clicked() {
                    self.backend.remove_many(&chosen);
                    self.sel_apps.clear();
                    self.confirm_remove = false;
                }
                if ui.button("Cancel").clicked() {
                    self.confirm_remove = false;
                }
                return;
            }
            ui.label(look::muted(&c, "Select"));
            let eligible = shown.len();
            let mut all_selected = eligible != 0 && n == eligible;
            if ui.add_enabled_ui(eligible != 0, |ui| look::checkbox(ui, &c, &mut all_selected, "All")).inner.changed() {
                for key in shown.iter().map(|&i| id_of(&snap.apps[i])) {
                    if all_selected {
                        self.sel_apps.insert(key);
                    } else {
                        self.sel_apps.remove(&key);
                    }
                }
            }
            if look::mini(ui, true, "None").clicked() {
                self.sel_apps.clear();
            }
            if look::mini(ui, true, "With updates").clicked() {
                self.sel_apps = shown.iter().map(|&i| &snap.apps[i]).filter(|a| has_update(a)).map(id_of).collect();
            }
            let r = ui.label(look::muted(&c, view::selection_text(n, hidden)));
            if hidden > 0 {
                r.on_hover_text("Hidden rows stay selected, but actions only act on the ones shown");
            }
            right_group(ui, "apps-bulk", |ui| {
                if look::button(ui, n > 0, "Check selected").clicked() {
                    self.backend.check_many(Some(chosen.clone()));
                }
                if look::button(ui, updates > 0, &format!("Update selected ({updates})")).clicked() {
                    self.backend.update_many(&chosen);
                }
                if look::button(ui, n > 0, "Download selected").clicked() {
                    self.backend.download_many(&chosen);
                }
                if look::danger(ui, &c, n > 0, "Remove selected").clicked() {
                    self.confirm_remove = true;
                }
            });
        });
        if !self.confirm_remove {
            let targets: Vec<TagTarget> = chosen.iter().map(|(url, os)| TagTarget::App { url: url.clone(), os: *os }).collect();
            self.bulk_tags(ui, &targets, "Guess again from the catalog and GitHub topics (one GitHub call per app); tags you removed stay removed");
        }
        });
        if shown.is_empty() {
            self.nothing_matches(ui, Tab::Apps);
            return;
        }
        ui.add_space(c.scale.gap);
        let show_indicator = health::global_bool(&snap.ui, health::SHOW_INDICATOR);
        let icon = c.scale.icon;
        list_card(ui, &c, |ui| {
            let w = ui.available_width().max(c.scale.pane * 3.25);
            ui.set_min_width(w);
            let (ck, plat, inst, latest) = (28.0, 86.0, 120.0, 165.0);
            let gaps = ui.spacing().item_spacing.x * 5.0;
            // The buttons column gives way first (its buttons wrap), then the App column.
            let act = (w - ck - plat - inst - latest - gaps - 240.0).clamp(96.0, 230.0);
            let one_line = act >= 230.0;
            let name_w = (w - ck - plat - inst - latest - act - gaps).max(200.0);
            ui.horizontal(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                header_cell(ui, &c, ck, "");
                header_cell(ui, &c, name_w, "App");
                header_cell(ui, &c, plat, "Platform");
                header_cell(ui, &c, inst, "Installed");
                header_cell(ui, &c, latest, "Latest");
            });
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), egui::Stroke::new(1.0, c.line_strong));
            ui.add_space(c.scale.gap);
            for &i in &shown {
                let app = &snap.apps[i];
                let key = id_of(app);
                let sel = self.selected.as_ref() == Some(&key);
                let row_id = format!("app:{}|{:?}", app.url, app.platform);
                let mut heights = std::mem::take(&mut self.row_h);
                let resp = table_row(ui, &mut heights, &row_id, Some(sel), &c, |ui, h| {
                    let mut m: f32 = 0.0;
                    m = m.max(cell(ui, ck, h, false, |ui| {
                        let mut picked = self.sel_apps.contains(&key);
                        if look::checkbox(ui, &c, &mut picked, "").changed() {
                            if picked {
                                self.sel_apps.insert(key.clone());
                            } else {
                                self.sel_apps.remove(&key);
                            }
                        }
                    }));
                    m = m.max(cell(ui, name_w, h, false, |ui| {
                        let url = self.backend.repo_icon_url(&app.url);
                        self.icon(ui, url, &app.name, icon);
                        crate::vcenter(ui, &format!("{row_id}#name"), |ui| {
                            ui.set_max_width(name_w - icon - 12.0);
                            ui.label(row_name(&c, &app.name));
                            ui.label(row_support(&c, &app.author));
                            let target = TagTarget::App { url: app.url.clone(), os: app.platform };
                            self.tag_chips(ui, &tags[i], target, &row_id, APP_GUESS_TIP);
                        });
                    }));
                    m = m.max(cell(ui, plat, h, false, |ui| {
                        ui.label(view::os_label(app.platform));
                    }));
                    m = m.max(cell(ui, inst, h, false, |ui| {
                        ui.label(app.installed_version.as_deref().unwrap_or("—"));
                        if app.held {
                            look::badge(ui, &c, look::Badge::Neutral, "held").on_hover_text("Held at this version: updates are hidden until you release it");
                        }
                    }));
                    m = m.max(wrap_cell(ui, latest, h, |ui| {
                        if has_update(app) {
                            ui.label(RichText::new(&app.latest_version).color(c.accent_text));
                            look::badge(ui, &c, look::Badge::Update, "update");
                        } else {
                            ui.label(if app.latest_version.is_empty() { "…" } else { &app.latest_version });
                            if app.last_check_error.is_none() && app.installed_version.as_deref() == Some(app.latest_version.as_str())
                                && !app.latest_version.is_empty()
                            {
                                look::badge(ui, &c, look::Badge::Current, "up to date");
                            }
                        }
                        if let Some(error) = &app.last_check_error {
                            look::badge(ui, &c, look::Badge::Failed, "check failed").on_hover_text(error);
                        }
                        if show_indicator && reports[i].has_issues() {
                            let tip = format!("{}\n(click for Settings › Update health)", reports[i].labels.join("\n"));
                            let response = look::badge(ui, &c, look::Badge::Failed, "health")
                                .interact(egui::Sense::click()).on_hover_text(tip);
                            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Update health"));
                            look::focus_ring(ui, &response, c.chip_radius(), c.focus());
                            if response.clicked() {
                                self.go_settings("health");
                            }
                        }
                    }));
                    let actions = |ui: &mut egui::Ui| {
                        let labels: &[&str] = if app.latest_asset.is_some() { &["Check", "Versions", "Download"] } else { &["Check", "Versions"] };
                        if one_line {
                            crate::push_right(ui, act, labels);
                        }
                        if ui.button("Check").clicked() {
                            self.backend.check(Some(key.clone()));
                        }
                        if ui.button("Versions").on_hover_text("Pick a version to download, older ones included").clicked() {
                            self.show_versions(app);
                        }
                        if app.latest_asset.is_some() {
                            let download = if c.style.key == "material" { look::primary(ui, &c, true, "Download") }
                                else { ui.button("Download") };
                            if download.clicked() {
                                self.backend.download(&app.url, app.platform);
                            }
                        }
                    };
                    m = m.max(if one_line { cell(ui, act, h, false, actions) } else { wrap_cell(ui, act, h, actions) });
                    m
                });
                self.row_h = heights;
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, sel, &app.name));
                if resp.clicked() {
                    self.selected = Some(key.clone());
                }
            }
        });
    }

    pub(crate) fn search_tab(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let c = self.c.clone();
        let want = (self.query.clone(), self.platform, snap.generation);
        if self.results_for.as_ref() != Some(&want) {
            self.results = self.backend.search(self.platform, &self.query);
            self.results_for = Some(want);
        }
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.label("Platform");
            let before = self.platform;
            look::dropdown(&c, "platform", view::os_label(self.platform)).show_ui(ui, |ui| {
                for os in Os::all() {
                    ui.selectable_value(&mut self.platform, os, view::os_label(os));
                }
            });
            let r = look::field(ui, &c, &mut self.query, "Search apps…", c.scale.pad * 20.0, c.scale.control, true);
            look::search_icon(&mut self.icons, ui, &c, r.rect);
            if r.changed() || before != self.platform {
                self.sel_entries.clear();
            }
            ui.label(look::muted(&c, format!("{} apps", self.results.len())));
        });
        ui.add_space(c.scale.gap / 2.0);
        let platform = self.platform;
        let results = self.results.clone();
        let tags: Vec<_> = results.iter().map(entry_tags).collect();
        let tracked: Vec<bool> = results.iter().map(|e| self.backend.is_tracked(e, platform)).collect();
        let keys: Vec<Vec<&'static str>> = tracked.iter().map(|t| view::search_show_keys(*t)).collect();
        let info = view::tag_counts(tags.iter());
        if self.tag_filter_bar(ui, Tab::Search, &info, true) {
            // Selections stay; only shown ones are added.
        }
        let base: Vec<usize> = (0..results.len()).filter(|&i| self.search_filter.matches(&tags[i])).collect();
        let base_keys: Vec<Vec<&'static str>> = base.iter().map(|&i| keys[i].clone()).collect();
        self.show_bar(ui, snap, Tab::Search, &view::SHOW_SEARCH, &base_keys, view::tag_filter_active(&self.search_filter));
        let picked = view::show_picked(&snap.ui, "search");
        let shown: Vec<usize> = base.into_iter().filter(|&i| view::show_passes(&picked, &keys[i])).collect();
        if !results.is_empty() && shown.is_empty() {
            self.nothing_matches(ui, Tab::Search);
        }
        // Only untracked results can be picked; drop the rest.
        let untracked: HashSet<&str> = (0..results.len()).filter(|&i| !tracked[i]).map(|i| results[i].name.as_str()).collect();
        self.sel_entries.retain(|n| untracked.contains(n.as_str()));
        let chosen: Vec<CatalogEntry> = shown.iter().filter(|&&i| self.sel_entries.contains(&results[i].name)).map(|&i| results[i].clone()).collect();
        let hidden = self.sel_entries.len() - chosen.len();
        ui.horizontal(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.label(look::muted(&c, "Select"));
            let eligible = shown.iter().filter(|&&i| !tracked[i]).count();
            let mut all_selected = eligible != 0 && chosen.len() == eligible;
            if ui.add_enabled_ui(eligible != 0, |ui| look::checkbox(ui, &c, &mut all_selected, "All")).inner.changed() {
                for key in shown.iter().filter(|&&i| !tracked[i]).map(|&i| results[i].name.clone()) {
                    if all_selected {
                        self.sel_entries.insert(key);
                    } else {
                        self.sel_entries.remove(&key);
                    }
                }
            }
            if look::mini(ui, true, "None").clicked() {
                self.sel_entries.clear();
            }
            let r = ui.label(look::muted(&c, view::selection_text(chosen.len(), hidden)));
            if hidden > 0 {
                r.on_hover_text("Hidden results stay selected, but Add selected only adds the ones shown");
            }
            ui.add_space(c.scale.pad);
            if look::primary(ui, &c, !chosen.is_empty(), "Add selected").clicked() {
                self.backend.add_entries(&chosen, platform);
                self.sel_entries.clear();
            }
        });
        ui.add_space(c.scale.gap);
        list_card(ui, &c, |ui| {
            let columns = if ui.available_width() >= c.scale.pane * 3.25 { 2 } else { 1 };
            let mut card = |ui: &mut egui::Ui, i: usize| {
                let entry = &results[i];
                let picked_now = self.sel_entries.contains(&entry.name);
                let frame = c.card(8.0)
                    .fill(if picked_now && c.style.key == "material" { c.selected }
                        else if picked_now { look::blend(c.accent, c.raised, 0.12) } else { c.raised })
                    .stroke(if picked_now { egui::Stroke::new(1.0, c.accent) } else { c.card_stroke() })
                    .inner_margin(egui::Margin::same(c.scale.gap as i8));
                let mut draw = |ui: &mut egui::Ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        let mut picked = tracked[i] || picked_now;
                        let r = ui.add_enabled_ui(!tracked[i], |ui| look::checkbox(ui, &c, &mut picked, "")).inner.on_hover_text(if tracked[i] { "Already tracked" } else { "Select" });
                        if r.changed() {
                            if picked {
                                self.sel_entries.insert(entry.name.clone());
                            } else {
                                self.sel_entries.remove(&entry.name);
                            }
                        }
                        let url = self.backend.entry_icon_url(entry);
                        self.icon(ui, url, &entry.name, c.scale.icon_large);
                        let text_w = (ui.available_width() - c.scale.control * 2.5).max(1.0);
                        ui.vertical(|ui| {
                            ui.set_width(text_w);
                            ui.set_max_width(text_w);
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                            ui.horizontal_wrapped(|ui| {
                                ui.add(egui::Label::new(row_name(&c, &entry.name)).truncate()).on_hover_text(&entry.name);
                                if entry.verified {
                                    ui.label(RichText::new("✔ verified").color(c.accent_text));
                                }
                            });
                            ui.label(row_support(&c, entry.author.as_deref().unwrap_or("")));
                            ui.label(&entry.description);
                            ui.label(row_support(&c, entry.categories.join(", ")));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let label = if tracked[i] { "Added" } else { "Add" };
                            let add = if c.style.key == "material" { look::primary(ui, &c, !tracked[i], label) }
                                else { ui.add_enabled(!tracked[i], egui::Button::new(label)) };
                            if add.clicked() {
                                self.backend.add_entry(entry, platform);
                            }
                        });
                    });
                };
                frame.show(ui, |ui| {
                    ui.set_min_height(c.scale.row);
                    draw(ui);
                });
            };
            for row in shown.chunks(columns) {
                ui.columns(columns, |slots| {
                    for (&i, slot) in row.iter().zip(slots) {
                        slot.push_id(i, |ui| card(ui, i));
                    }
                });
                ui.add_space(c.scale.gap);
            }
        });
    }

    fn installed_rows(&mut self, generation: u64) -> Vec<InstalledRow> {
        let want = (self.installed_query.clone(), generation);
        if self.installed_for.as_ref() != Some(&want) {
            self.installed_rows = self.backend.installed_rows(&self.installed_query);
            self.installed_for = Some(want);
        }
        self.installed_rows.clone()
    }

    pub(crate) fn installed_tab(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let c = self.c.clone();
        let all = self.installed_rows(snap.generation);
        let keys: Vec<Vec<&'static str>> = all.iter().map(view::installed_show_keys).collect();
        let base: Vec<usize> = (0..all.len()).filter(|&i| self.filter.matches(&all[i].tags.tags)).collect();
        let picked = view::show_picked(&snap.ui, "installed");
        let shown: Vec<usize> = base.iter().copied().filter(|&i| view::show_passes(&picked, &keys[i])).collect();
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            if ui.button("⟳ Rescan").clicked() {
                self.backend.refresh_installed();
            }
            match snap.finding {
                Some((done, total)) => {
                    if look::danger(ui, &c, true, &format!("Stop finding ({done}/{total})")).clicked() {
                        self.backend.stop_finding();
                    }
                }
                None => {
                    if ui.button("Find repos for all").on_hover_text("Looks up repos for programs without one: homepage links first, then GitHub search (10 a minute)").clicked() {
                        self.backend.find_repos_all();
                    }
                }
            }
            let r = look::field(ui, &c, &mut self.installed_query, "Filter installed programs…", c.scale.pad * 17.5, c.scale.control, true);
            look::search_icon(&mut self.icons, ui, &c, r.rect);
            ui.label(look::muted(&c, format!("{} programs", shown.len())));
            let add = if c.style.key == "material" { look::primary(ui, &c, true, "+ Add program") } else { ui.button("+ Add program") };
            if add.on_hover_text("Add a program the scan missed (portable apps, programs without an uninstall entry)").clicked() {
                self.manual_form = Some(ManualProgram::default());
            }
        });
        ui.add_space(c.scale.gap / 2.0);
        self.manual_form(ui);
        self.groups_bar(ui, snap);
        let info = view::tag_counts(all.iter().map(|r| &r.tags.tags));
        self.tag_filter_bar(ui, Tab::Installed, &info, false);
        let base_keys: Vec<Vec<&'static str>> = base.iter().map(|&i| keys[i].clone()).collect();
        let other = view::tag_filter_active(&self.filter) || !self.installed_query.is_empty();
        self.show_bar(ui, snap, Tab::Installed, &view::SHOW_INSTALLED, &base_keys, other);
        if shown.is_empty() {
            if !all.is_empty() || !picked.is_empty() || other {
                if !all.is_empty() || other {
                    self.nothing_matches(ui, Tab::Installed);
                }
            } else {
                let q = if self.installed_query.is_empty() { "" } else { " for that filter" };
                ui.label(look::muted(&c, format!("No installed programs found{q}. (Detection works on Windows; macOS and Linux are coming.)")));
            }
        }
        // Selection by program key; keys no longer listed are dropped.
        let known: HashSet<&str> = all.iter().map(|r| r.program.key.as_str()).collect();
        self.sel_progs.retain(|k| known.contains(k.as_str()));
        let chosen: Vec<String> = shown.iter().map(|&i| all[i].program.key.clone()).filter(|k| self.sel_progs.contains(k)).collect();
        let hidden = self.sel_progs.len() - chosen.len();
        let n = chosen.len();
        look::form_box(ui, &c, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.label(look::muted(&c, "Select"));
            let eligible = shown.len();
            let mut all_selected = eligible != 0 && n == eligible;
            if ui.add_enabled_ui(eligible != 0, |ui| look::checkbox(ui, &c, &mut all_selected, "All")).inner.changed() {
                for key in shown.iter().map(|&i| all[i].program.key.clone()) {
                    if all_selected {
                        self.sel_progs.insert(key);
                    } else {
                        self.sel_progs.remove(&key);
                    }
                }
            }
            if look::mini(ui, true, "None").clicked() {
                self.sel_progs.clear();
            }
            if look::mini(ui, true, "With a repo").clicked() {
                self.sel_progs = shown.iter().map(|&i| &all[i]).filter(|r| !r.suggestions.is_empty() || !r.tracked.is_empty()).map(|r| r.program.key.clone()).collect();
            }
            if look::mini(ui, true, "Untracked").clicked() {
                self.sel_progs = shown.iter().map(|&i| &all[i]).filter(|r| r.tracked.is_empty()).map(|r| r.program.key.clone()).collect();
            }
            let r = ui.label(look::muted(&c, view::selection_text(n, hidden)));
            if hidden > 0 {
                r.on_hover_text("Hidden rows stay selected, but actions only act on the ones shown");
            }
            right_group(ui, "installed-find", |ui| {
                if look::button(ui, n > 0 && snap.finding.is_none(), "Find repo for selected")
                    .on_hover_text("Homepage links first, then GitHub search (10 a minute). Stop it with the Stop button above.")
                    .clicked()
                {
                    self.backend.find_repos_with(Some(chosen.clone()), self.find_all);
                }
                look::checkbox(ui, &c, &mut self.find_all, "Include all")
                    .on_hover_text("Also look up programs that already have a repo, and Windows, driver and runtime components (skipped by default)");
            });
            ui.end_row();
            if look::button(ui, n > 0, "Track official repo for selected")
                .on_hover_text("Only installer links, catalog matches and repos marked likely official are tracked; the rest are skipped")
                .clicked()
            {
                self.backend.track_official_many(&chosen);
            }
        });
        let targets: Vec<TagTarget> = chosen.iter().map(|k| TagTarget::Program { key: k.clone() }).collect();
        self.bulk_tags(ui, &targets, "Guess again from the catalog and the name; tags you removed stay removed");
        });
        ui.add_space(c.scale.gap);
        let icon = c.scale.icon;
        list_card(ui, &c, |ui| {
            let w = ui.available_width().max(c.scale.pane * 3.25);
            ui.set_min_width(w);
            let (ck, ver) = (28.0, if w < 1000.0 { 90.0 } else { 120.0 });
            let gaps = ui.spacing().item_spacing.x * 4.0;
            // Columns fit the width; the buttons column narrows first (they wrap).
            let act = (w - ck - ver - gaps - 380.0).clamp(110.0, 250.0);
            let rest = (w - ck - ver - act - gaps).max(300.0);
            let (prog_w, repo_w) = (rest * 0.52, rest * 0.48);
            ui.horizontal(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                header_cell(ui, &c, ck, "");
                header_cell(ui, &c, prog_w, "Program");
                header_cell(ui, &c, ver, "Version");
                header_cell(ui, &c, repo_w, "Repos");
            });
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), egui::Stroke::new(1.0, c.line_strong));
            ui.add_space(c.scale.gap);
            for &i in &shown {
                let r = &all[i];
                let key = r.program.key.clone();
                let tracked = |url: &str| r.tracked.iter().any(|t| view::same_repo(&t.url, url));
                let row_id = format!("program:{key}");
                let mut heights = std::mem::take(&mut self.row_h);
                table_row(ui, &mut heights, &row_id, None, &c, |ui, h| {
                    let mut m: f32 = 0.0;
                    m = m.max(cell(ui, ck, h, false, |ui| {
                        let mut picked = self.sel_progs.contains(&key);
                        if look::checkbox(ui, &c, &mut picked, "").changed() {
                            if picked {
                                self.sel_progs.insert(key.clone());
                            } else {
                                self.sel_progs.remove(&key);
                            }
                        }
                    }));
                    m = m.max(cell(ui, prog_w, h, false, |ui| {
                        let icon_repo = r.tracked.first().map(|t| t.url.clone()).or_else(|| r.suggestion.as_ref().map(|s| s.url.clone()));
                        let url = icon_repo.and_then(|u| self.backend.repo_icon_url(&u));
                        self.icon(ui, url, &r.program.name, icon);
                        crate::vcenter(ui, &format!("{row_id}#prog"), |ui| {
                            ui.set_max_width(prog_w - icon - 12.0);
                            ui.horizontal(|ui| {
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                ui.label(row_name(&c, &r.program.name));
                                if r.manual {
                                    look::badge(ui, &c, look::Badge::Neutral, "manual");
                                }
                            });
                            ui.label(row_support(&c, r.program.publisher.as_deref().unwrap_or("")));
                            self.tag_chips(ui, &r.tags, TagTarget::Program { key: key.clone() }, &row_id, "Guess again from the catalog and the name; tags you removed stay removed");
                        });
                    }));
                    m = m.max(cell(ui, ver, h, false, |ui| {
                        ui.label(r.program.version.as_deref().unwrap_or("—"));
                    }));
                    m = m.max(cell(ui, repo_w, h, false, |ui| {
                        crate::vcenter(ui, &format!("{row_id}#repo"), |ui| {
                            ui.set_max_width(repo_w);
                            for t in &r.tracked {
                                ui.horizontal_wrapped(|ui| {
                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                    ui.label(RichText::new(if t.picked { "Linked" } else { "Matched by name" }).color(c.accent_text));
                                    ui.label(RichText::new(&t.url).size(c.scale.font_small));
                                    if look::danger(ui, &c, true, "Remove").on_hover_text("Stop tracking this repo").clicked() {
                                        self.backend.remove(&t.url, Os::current());
                                    }
                                });
                            }
                            if r.tracked.is_empty() {
                                match &r.suggestion {
                                    Some(s) => {
                                        ui.label(RichText::new(&s.url).size(c.scale.font_small));
                                        ui.label(look::small_muted(&c, view::origin_text(s.origin)));
                                    }
                                    None => {
                                        ui.label(look::small_muted(&c, if r.searched { "No repo found online" } else { "No repo found" }));
                                    }
                                }
                            }
                            if self.open_for.as_deref() == Some(&key) {
                                if r.suggestions.is_empty() {
                                    ui.label(look::muted(&c, if r.searched { "No candidates." } else { "No candidates yet: try Find repo." }));
                                }
                                for s in &r.suggestions {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                        ui.label(RichText::new(&s.url).size(c.scale.font_small));
                                        if s.likely_official {
                                            look::badge(ui, &c, look::Badge::Neutral, "likely official");
                                        }
                                        if !tracked(&s.url) && look::mini(ui, true, "Track").clicked() {
                                            self.backend.link_installed(&key, &s.url);
                                        }
                                    });
                                    let mut info = view::origin_text(s.origin).to_string();
                                    if let Some(n) = s.stars {
                                        info.push_str(&format!(" · ★ {n}"));
                                    }
                                    if let Some(d) = &s.description {
                                        info.push_str(&format!(" · {d}"));
                                    }
                                    ui.label(look::small_muted(&c, info));
                                }
                            }
                            if self.alt_for.as_deref() == Some(&key) {
                                ui.horizontal(|ui| {
                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                    let r2 = ui.add(egui::TextEdit::singleline(&mut self.alt_url).hint_text("https://github.com/owner/repo").desired_width(220.0));
                                    let enter = r2.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    let url = self.alt_url.trim().to_string();
                                    if (look::primary(ui, &c, !url.is_empty(), "Link").clicked() || enter) && !url.is_empty() {
                                        self.backend.link_installed(&key, &url);
                                        self.alt_for = None;
                                        self.alt_url.clear();
                                    }
                                    if ui.button("Cancel").clicked() {
                                        self.alt_for = None;
                                    }
                                });
                            }
                        });
                    }));
                    m = m.max(wrap_cell(ui, act, h, |ui| {
                        if let Some(s) = r.suggestion.as_ref().filter(|s| s.likely_official && !tracked(&s.url)) {
                            if look::primary(ui, &c, true, "Track official repo").clicked() {
                                self.backend.link_installed(&key, &s.url);
                            }
                        }
                        if ui.button(if r.searched { "Find again" } else { "Find repo" }).clicked() {
                            self.backend.find_repos(&key);
                            self.open_for = Some(key.clone());
                        }
                        if !r.suggestions.is_empty() {
                            let open = self.open_for.as_deref() == Some(&key);
                            if ui.button(format!("{} ({})", if open { "Hide" } else { "Candidates" }, r.suggestions.len())).clicked() {
                                self.open_for = if open { None } else { Some(key.clone()) };
                            }
                        }
                        if ui.button(if r.tracked.is_empty() { "Use another repo" } else { "Add another repo" }).clicked() {
                            self.alt_for = Some(key.clone());
                            self.alt_url.clear();
                        }
                        if r.manual {
                            if ui.button("Edit").clicked() {
                                self.manual_form = snap.manual.iter().find(|m| m.key == key).cloned();
                            }
                            if look::danger(ui, &c, true, "Remove program").clicked() {
                                self.backend.remove_manual(&key);
                            }
                        }
                    }));
                    m
                });
                self.row_h = heights;
            }
        });
    }

    /// The "Add program" / "Edit" form.
    fn manual_form(&mut self, ui: &mut egui::Ui) {
        let c = self.c.clone();
        let Some(mut m) = self.manual_form.take() else { return };
        let editing = !m.key.is_empty();
        let mut close = false;
        look::form_box(ui, &c, |ui| {
            ui.label(look::heading(&c, if editing { "Edit program" } else { "Add a program the scan missed" }));
            let mut path = m.path.clone().unwrap_or_default();
            let mut picked = None;
            ui.horizontal(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                ui.add(egui::TextEdit::singleline(&mut path).hint_text("Path to the .exe or folder").desired_width(380.0));
                if ui.button("Pick .exe…").clicked() {
                    picked = discoverium_platform::files::pick_exe().map(|p| (p, true));
                }
                if ui.button("Pick folder…").clicked() {
                    picked = discoverium_platform::files::pick_folder().map(|p| (p, false));
                }
            });
            if let Some((p, is_exe)) = picked {
                path = p.display().to_string();
                if is_exe {
                    let info = discoverium_platform::files::exe_info(&p);
                    if m.name.is_empty() {
                        m.name = info.name.unwrap_or_default();
                    }
                    if m.version.as_deref().unwrap_or("").is_empty() {
                        m.version = info.version;
                    }
                    if m.publisher.as_deref().unwrap_or("").is_empty() {
                        m.publisher = info.publisher;
                    }
                }
                if m.name.is_empty() {
                    m.name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                }
            }
            m.path = Some(path).filter(|p| !p.trim().is_empty());
            ui.horizontal(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                let text = |ui: &mut egui::Ui, v: &mut Option<String>, hint: &str| {
                    let mut s = v.clone().unwrap_or_default();
                    ui.add(egui::TextEdit::singleline(&mut s).hint_text(hint).desired_width(240.0));
                    *v = Some(s).filter(|s| !s.trim().is_empty());
                };
                ui.add(egui::TextEdit::singleline(&mut m.name).hint_text("Name").desired_width(200.0));
                text(ui, &mut m.version, "Version (read from the .exe when it has one)");
                text(ui, &mut m.publisher, "Publisher");
            });
            ui.horizontal(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                let ok = !m.name.trim().is_empty() || m.path.is_some();
                if look::primary(ui, &c, ok, if editing { "Save" } else { "Add" }).clicked() {
                    if editing {
                        self.backend.update_manual(ManualProgram { name: m.name.trim().to_string(), ..m.clone() });
                    } else {
                        self.backend.add_manual(&m.name, m.version.clone(), m.publisher.clone(), m.path.clone());
                    }
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
        if !close {
            self.manual_form = Some(m);
        }
        ui.add_space(c.scale.gap / 2.0);
    }
}


fn list_field(ui: &mut egui::Ui, c: &look::Colors, value: &mut String, hint: &'static str, width: f32) -> egui::Response {
    look::field(ui, c, value, hint, width.min(ui.available_width()), c.scale.control, false)
}

fn list_card(ui: &mut egui::Ui, c: &look::Colors, draw: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width();
    let height = ui.available_height().max(c.scale.row * 2.0);
    egui::ScrollArea::both().max_height(height).auto_shrink([false, false]).show(ui, |ui| {
        c.card(8.0).fill(c.raised).inner_margin(egui::Margin::same(c.scale.gap as i8)).show(ui, |ui| {
            ui.set_width((width - 2.0 * c.scale.gap - 2.0).max(1.0));
            ui.spacing_mut().item_spacing.y = 0.0;
            draw(ui);
            look::reveal_focus(ui);
        });
    });
}

fn row_name(c: &look::Colors, name: &str) -> RichText {
    look::heading(c, name).size(c.scale.font_title)
}

fn row_support(c: &look::Colors, text: impl Into<String>) -> RichText {
    look::small_muted(c, text)
}
