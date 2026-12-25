//! Discoverium Desktop: egui front-end prototype.
//!
//! Screens: tracked apps (with update badges), Search (with the platform
//! selector), Installed (programs on this PC with repo suggestions and
//! linking) and an app detail panel. Plus a tray icon on Windows/macOS.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::{HashMap, HashSet};

use discoverium_core::catalog::CatalogEntry;
use discoverium_core::installed::SuggestionOrigin;
use discoverium_core::model::App;
use discoverium_core::service::{entry_tags, has_update, Backend, InstalledRow, ManualProgram, Snapshot, Store, TagTarget};
use discoverium_core::tags::{Group, TagFilter, TagSet};
use discoverium_core::target::Os;
use discoverium_tray::{Tray, TrayAction};
use eframe::egui;

const ACCENT: egui::Color32 = egui::Color32::from_rgb(0x1f, 0xa1, 0x9a);

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Apps,
    Search,
    Installed,
}

/// The Installed screen's state.
#[derive(Default)]
struct InstalledView {
    query: String,
    only_with_repo: bool,
    /// Row whose candidate list is open.
    open_for: Option<String>,
    /// Row whose "add another repo" box is open, and its text.
    alt_for: Option<String>,
    alt_url: String,
    /// Rows cached for (query, backend generation).
    rows: Vec<InstalledRow>,
    rows_for: Option<(String, u64)>,
    /// Selected program keys.
    selected: HashSet<String>,
}

struct DiscoveriumApp {
    backend: Backend,
    tab: Tab,
    platform: Os,
    query: String,
    add_url: String,
    results: Vec<CatalogEntry>,
    selected: Option<(String, Os)>,
    tray: Option<Tray>,
    installed: InstalledView,
    /// Icon textures by URL (uploaded once).
    textures: HashMap<String, egui::TextureHandle>,
    /// Selected apps and Search results (by catalog entry name).
    sel_apps: HashSet<(String, Os)>,
    sel_entries: HashSet<String>,
    /// "Remove N apps?" is showing.
    confirm_remove: bool,
    /// Tag filter for Apps and Installed (groups set it), and for Search.
    filter: TagFilter,
    search_filter: TagFilter,
    /// Group being renamed (`Some(old)`) or saved (`None`), and its name.
    group_edit: Option<(Option<String>, String)>,
    /// Row whose "+ tag" box is open, and its text.
    tag_input_for: Option<String>,
    tag_text: String,
    /// Text of the bulk "Add/Remove tag" box.
    bulk_tag: String,
    /// "Add program" / "Edit" form (empty key: new).
    manual_form: Option<ManualProgram>,
}

fn os_label(os: Os) -> &'static str {
    match os {
        Os::Windows => "Windows",
        Os::Macos => "macOS",
        Os::Linux => "Linux",
        Os::Android => "Android",
    }
}

fn origin_text(o: SuggestionOrigin) -> &'static str {
    match o {
        SuggestionOrigin::Installer => "from the installer's links",
        SuggestionOrigin::Catalog => "from the catalog",
        SuggestionOrigin::Homepage => "linked from its homepage",
        SuggestionOrigin::Search => "GitHub search",
    }
}

fn same_repo(a: &str, b: &str) -> bool {
    a.trim_end_matches('/').eq_ignore_ascii_case(b.trim_end_matches('/'))
}

impl DiscoveriumApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let backend = Backend::new(Store::default_path());
        let ctx = cc.egui_ctx.clone();
        backend.set_on_change(move || ctx.request_repaint());
        backend.set_installed_provider(discoverium_platform::installed::provider());
        backend.set_file_version_reader(discoverium_platform::files::file_version_reader());
        let platform = backend.target().os;
        let results = backend.search(platform, "");
        let tray = discoverium_tray::create("Discoverium");
        // Wake the UI every few seconds so tray clicks are seen while idle.
        if tray.is_some() {
            let ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                ctx.request_repaint();
            });
        }
        DiscoveriumApp {
            backend,
            tab: Tab::Apps,
            platform,
            query: String::new(),
            add_url: String::new(),
            results,
            selected: None,
            tray,
            installed: InstalledView::default(),
            textures: HashMap::new(),
            sel_apps: HashSet::new(),
            sel_entries: HashSet::new(),
            confirm_remove: false,
            filter: TagFilter::default(),
            search_filter: TagFilter::default(),
            group_edit: None,
            tag_input_for: None,
            tag_text: String::new(),
            bulk_tag: String::new(),
            manual_form: None,
        }
    }

    /// The groups bar: saved tag filters, like browser bookmarks.
    fn groups_bar(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let active = snap
            .groups
            .iter()
            .find(|g| !self.filter.tags.is_empty() && g.tags == self.filter.tags && g.match_all == self.filter.match_all)
            .map(|g| g.name.clone());
        ui.horizontal_wrapped(|ui| {
            ui.weak("Groups");
            if snap.groups.is_empty() && self.group_edit.is_none() {
                ui.small(egui::RichText::new("none yet: pick tags below, then save them as a group").weak());
            }
            for g in &snap.groups {
                if let Some((Some(old), name)) = &mut self.group_edit {
                    if old == &g.name {
                        let r = ui.add(egui::TextEdit::singleline(name).desired_width(120.0));
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui.small_button("Save").clicked() || enter {
                            self.backend.rename_group(old, name);
                            self.group_edit = None;
                        } else if ui.small_button("Cancel").clicked() {
                            self.group_edit = None;
                        }
                        continue;
                    }
                }
                let on = active.as_deref() == Some(g.name.as_str());
                let mode = if g.match_all { "All" } else { "Any" };
                let tags: Vec<&str> = g.tags.iter().map(String::as_str).collect();
                if ui.selectable_label(on, format!("★ {}", g.name)).on_hover_text(format!("{mode} of: {}", tags.join(", "))).clicked() {
                    self.filter = if on { TagFilter::default() } else { TagFilter { tags: g.tags.clone(), match_all: g.match_all, untagged: g.untagged } };
                }
                if ui.small_button("✎").on_hover_text("Rename").clicked() {
                    self.group_edit = Some((Some(g.name.clone()), g.name.clone()));
                }
                if ui.small_button("✕").on_hover_text("Delete group").clicked() {
                    self.backend.delete_group(&g.name);
                }
            }
            match &mut self.group_edit {
                Some((None, name)) => {
                    let r = ui.add(egui::TextEdit::singleline(name).hint_text("Group name").desired_width(120.0));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.small_button("Save").clicked() || enter {
                        let g = Group { name: name.clone(), tags: self.filter.tags.clone(), match_all: self.filter.match_all, untagged: self.filter.untagged };
                        self.backend.save_group(g);
                        self.group_edit = None;
                    } else if ui.small_button("Cancel").clicked() {
                        self.group_edit = None;
                    }
                }
                Some(_) => {}
                None => {
                    if !self.filter.tags.is_empty() && active.is_none() && ui.small_button("+ Save filter as group").clicked() {
                        self.group_edit = Some((None, String::new()));
                    }
                }
            }
        });
    }

    /// Tag chips with counts that toggle `filter`, plus All/Any and Clear.
    fn tag_filter_bar(ui: &mut egui::Ui, counts: &[(String, usize)], filter: &mut TagFilter) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.weak("Tags");
            if counts.is_empty() {
                ui.small(egui::RichText::new("no tags yet").weak());
            }
            for (t, n) in counts {
                let on = filter.tags.contains(t);
                if ui.selectable_label(on, format!("{t} {n}")).clicked() {
                    if on {
                        filter.tags.remove(t);
                    } else {
                        filter.tags.insert(t.clone());
                    }
                    changed = true;
                }
            }
            if !filter.tags.is_empty() {
                let mode = if filter.match_all { "All of these" } else { "Any of these" };
                if ui.small_button(mode).on_hover_text("Items with all of the picked tags, or with any of them").clicked() {
                    filter.match_all = !filter.match_all;
                    changed = true;
                }
                if ui.small_button("Clear").clicked() {
                    filter.tags.clear();
                    changed = true;
                }
            }
        });
        changed
    }

    /// An item's tags as chips (guessed ones in italics) with × to remove,
    /// and "+" to add one.
    fn tag_chips(&mut self, ui: &mut egui::Ui, ts: &TagSet, target: TagTarget, row: &str) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            for t in &ts.tags {
                let auto = ts.is_auto(t);
                let text = if auto { egui::RichText::new(t).italics().weak() } else { egui::RichText::new(t).color(ACCENT) };
                ui.label(text.small()).on_hover_text(if auto { "guessed" } else { "added by you" });
                if ui.small_button("×").on_hover_text("Remove tag").clicked() {
                    self.backend.remove_tag(std::slice::from_ref(&target), t);
                }
            }
            if self.tag_input_for.as_deref() == Some(row) {
                let r = ui.add(egui::TextEdit::singleline(&mut self.tag_text).hint_text("tag").desired_width(90.0));
                if r.lost_focus() {
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.tag_text.trim().is_empty() {
                        self.backend.add_tag(std::slice::from_ref(&target), &self.tag_text);
                    }
                    self.tag_input_for = None;
                } else {
                    r.request_focus();
                }
            } else if ui.small_button("+").on_hover_text("Add a tag").clicked() {
                self.tag_input_for = Some(row.to_string());
                self.tag_text.clear();
            }
        });
    }

    /// "Tags: [___] Add / Remove / Guess for selected" in a selection bar.
    fn bulk_tags(&mut self, ui: &mut egui::Ui, targets: &[TagTarget]) {
        ui.horizontal(|ui| {
            ui.weak("Tags");
            ui.add(egui::TextEdit::singleline(&mut self.bulk_tag).hint_text("tag").desired_width(110.0));
            let n = targets.len();
            let has = !self.bulk_tag.trim().is_empty();
            if ui.add_enabled(n > 0 && has, egui::Button::new("Add tag to selected")).clicked() {
                self.backend.add_tag(targets, &self.bulk_tag);
            }
            if ui.add_enabled(n > 0 && has, egui::Button::new("Remove tag from selected")).clicked() {
                self.backend.remove_tag(targets, &self.bulk_tag);
            }
            if ui
                .add_enabled(n > 0, egui::Button::new("Guess tags for selected"))
                .on_hover_text("Guess again (apps also from GitHub topics, one call each); tags you removed stay removed")
                .clicked()
            {
                self.backend.guess_tags(targets);
            }
        });
    }

    /// The "Add program" / "Edit" form.
    fn manual_form(&mut self, ui: &mut egui::Ui) {
        let Some(m) = &mut self.manual_form else { return };
        let editing = !m.key.is_empty();
        let mut close = false;
        ui.group(|ui| {
            ui.strong(if editing { "Edit program" } else { "Add a program the scan missed" });
            let mut path = m.path.clone().unwrap_or_default();
            let mut picked = None;
            ui.horizontal(|ui| {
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
                let text = |ui: &mut egui::Ui, v: &mut Option<String>, hint: &str| {
                    let mut s = v.clone().unwrap_or_default();
                    ui.add(egui::TextEdit::singleline(&mut s).hint_text(hint).desired_width(200.0));
                    *v = Some(s).filter(|s| !s.trim().is_empty());
                };
                ui.add(egui::TextEdit::singleline(&mut m.name).hint_text("Name").desired_width(200.0));
                text(ui, &mut m.version, "Version (read from the .exe)");
                text(ui, &mut m.publisher, "Publisher");
            });
            ui.horizontal(|ui| {
                let ok = !m.name.trim().is_empty() || m.path.is_some();
                if ui.add_enabled(ok, egui::Button::new(if editing { "Save" } else { "Add" })).clicked() {
                    if editing {
                        self.backend.update_manual(m.clone());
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
        if close {
            self.manual_form = None;
        }
    }

    fn refresh_search(&mut self) {
        self.results = self.backend.search(self.platform, &self.query);
    }

    /// Draws the icon at `url` (or a letter tile while it loads or if there
    /// is none) in a `size`² square.
    fn icon(&mut self, ui: &mut egui::Ui, url: Option<String>, name: &str, size: f32) {
        let tex = url.and_then(|u| {
            if let Some(t) = self.textures.get(&u) {
                return Some(t.clone());
            }
            let icon = self.backend.icon(&u)?;
            let img = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
            let t = ui.ctx().load_texture(&u, img, egui::TextureOptions::LINEAR);
            self.textures.insert(u, t.clone());
            Some(t)
        });
        let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        let radius = size / 5.0;
        match tex {
            Some(t) => {
                egui::Image::new(egui::load::SizedTexture::new(t.id(), egui::vec2(size, size)))
                    .corner_radius(radius)
                    .paint_at(ui, rect);
            }
            None => {
                let p = ui.painter();
                p.rect_filled(rect, radius, ACCENT.gamma_multiply(0.2));
                let letter = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().to_string();
                p.text(rect.center(), egui::Align2::CENTER_CENTER, letter, egui::FontId::proportional(size * 0.5), ACCENT);
            }
        }
    }

    fn apps_tab(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        ui.horizontal(|ui| {
            if ui.button("⟳ Check all").clicked() {
                self.backend.check(None);
            }
            ui.separator();
            ui.label("Add by URL:");
            ui.add(egui::TextEdit::singleline(&mut self.add_url).hint_text("https://github.com/owner/repo"));
            if ui.button("Add").clicked() && !self.add_url.trim().is_empty() {
                self.backend.add_url(self.add_url.trim(), self.platform);
                self.add_url.clear();
            }
        });
        ui.separator();
        self.groups_bar(ui, snap);
        Self::tag_filter_bar(ui, &snap.tag_counts(), &mut self.filter);
        ui.separator();
        if snap.apps.is_empty() {
            ui.label("No apps tracked yet. Find some in Search or Installed, or add a GitHub URL above.");
            return;
        }
        // Drop selected apps that are gone.
        let ids: HashSet<(String, Os)> = snap.apps.iter().map(|a| (a.url.clone(), a.platform)).collect();
        self.sel_apps.retain(|k| ids.contains(k));
        let shown: Vec<&App> = snap.apps.iter().filter(|a| self.filter.matches(&snap.app_tags(a).tags)).collect();
        let shown_ids: HashSet<(String, Os)> = shown.iter().map(|a| (a.url.clone(), a.platform)).collect();
        let targets: Vec<TagTarget> = snap
            .apps
            .iter()
            .filter(|a| self.sel_apps.contains(&(a.url.clone(), a.platform)))
            .map(|a| TagTarget::App { url: a.url.clone(), os: a.platform })
            .collect();
        let chosen: Vec<(String, Os)> = snap.apps.iter().map(|a| (a.url.clone(), a.platform)).filter(|k| self.sel_apps.contains(k)).collect();
        let n = chosen.len();
        let updates = snap
            .apps
            .iter()
            .filter(|a| self.sel_apps.contains(&(a.url.clone(), a.platform)) && has_update(a) && a.latest_asset.is_some())
            .count();
        ui.horizontal(|ui| {
            if self.confirm_remove {
                ui.label(format!("Remove {n} apps from the list? Their files and installs stay."));
                if ui.button(egui::RichText::new("Remove").color(egui::Color32::LIGHT_RED)).clicked() {
                    self.backend.remove_many(&chosen);
                    self.sel_apps.clear();
                    self.confirm_remove = false;
                }
                if ui.button("Cancel").clicked() {
                    self.confirm_remove = false;
                }
                return;
            }
            ui.label("Select");
            if ui.small_button("All").clicked() {
                self.sel_apps = shown_ids.clone();
            }
            if ui.small_button("None").clicked() {
                self.sel_apps.clear();
            }
            if ui.small_button("With updates").clicked() {
                self.sel_apps = shown.iter().filter(|a| has_update(a)).map(|a| (a.url.clone(), a.platform)).collect();
            }
            ui.label(format!("{n} selected"));
            ui.separator();
            if ui.add_enabled(n > 0, egui::Button::new("Check selected")).clicked() {
                self.backend.check_many(Some(chosen.clone()));
            }
            if ui.add_enabled(updates > 0, egui::Button::new(format!("Update selected ({updates})"))).clicked() {
                self.backend.update_many(&chosen);
            }
            if ui.add_enabled(n > 0, egui::Button::new("Download selected")).clicked() {
                self.backend.download_many(&chosen);
            }
            if ui.add_enabled(n > 0, egui::Button::new("Remove selected")).clicked() {
                self.confirm_remove = true;
            }
        });
        if !self.confirm_remove {
            self.bulk_tags(ui, &targets);
        }
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("apps").striped(true).num_columns(7).show(ui, |ui| {
                ui.label("");
                ui.label("");
                ui.strong("App");
                ui.strong("Platform");
                ui.strong("Installed");
                ui.strong("Latest");
                ui.strong("");
                ui.end_row();
                for app in shown.iter().copied() {
                    let key = (app.url.clone(), app.platform);
                    let sel = self.selected.as_ref() == Some(&key);
                    let mut picked = self.sel_apps.contains(&key);
                    if ui.checkbox(&mut picked, "").changed() {
                        if picked {
                            self.sel_apps.insert(key.clone());
                        } else {
                            self.sel_apps.remove(&key);
                        }
                    }
                    let url = self.backend.repo_icon_url(&app.url);
                    self.icon(ui, url, &app.name, 32.0);
                    ui.vertical(|ui| {
                        ui.set_min_width(240.0);
                        if ui.selectable_label(sel, format!("{}\n{}", app.name, app.author)).clicked() {
                            self.selected = Some(key.clone());
                        }
                        let target = TagTarget::App { url: app.url.clone(), os: app.platform };
                        let row = format!("app:{}|{:?}", app.url, app.platform);
                        self.tag_chips(ui, &snap.app_tags(app), target, &row);
                    });
                    ui.label(os_label(app.platform));
                    ui.label(app.installed_version.as_deref().unwrap_or("—"));
                    if has_update(app) {
                        ui.colored_label(ACCENT, format!("{}  ⬆ update", app.latest_version));
                    } else {
                        ui.label(if app.latest_version.is_empty() { "…" } else { &app.latest_version });
                    }
                    ui.horizontal(|ui| {
                        if ui.small_button("Check").clicked() {
                            self.backend.check(Some(key.clone()));
                        }
                        if app.latest_asset.is_some() && ui.small_button("Download").clicked() {
                            self.backend.download(&app.url, app.platform);
                        }
                    });
                    ui.end_row();
                }
            });
        });
    }

    fn search_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Platform:");
            let before = self.platform;
            egui::ComboBox::from_id_salt("platform")
                .selected_text(os_label(self.platform))
                .show_ui(ui, |ui| {
                    for os in Os::all() {
                        ui.selectable_value(&mut self.platform, os, os_label(os));
                    }
                });
            let r = ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Search apps…").desired_width(280.0));
            if r.changed() || before != self.platform {
                self.refresh_search();
                self.sel_entries.clear();
            }
            ui.label(format!("{} apps", self.results.len()));
        });
        let platform = self.platform;
        // Tag filter over the current results.
        let tagged: Vec<(CatalogEntry, std::collections::BTreeSet<String>)> =
            self.results.iter().map(|e| (e.clone(), entry_tags(e))).collect();
        let mut counts: HashMap<String, usize> = HashMap::new();
        for t in tagged.iter().flat_map(|(_, t)| t) {
            *counts.entry(t.clone()).or_default() += 1;
        }
        let mut counts: Vec<(String, usize)> = counts.into_iter().collect();
        counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        if Self::tag_filter_bar(ui, &counts, &mut self.search_filter) {
            self.sel_entries.clear();
        }
        let shown: Vec<CatalogEntry> =
            tagged.into_iter().filter(|(_, t)| self.search_filter.matches(t)).map(|(e, _)| e).collect();
        // Only untracked results can be picked; drop the rest.
        let untracked: Vec<CatalogEntry> =
            shown.iter().filter(|e| !self.backend.is_tracked(e, platform)).cloned().collect();
        self.sel_entries.retain(|n| untracked.iter().any(|e| &e.name == n));
        ui.horizontal(|ui| {
            ui.label("Select");
            if ui.small_button("All").clicked() {
                self.sel_entries = untracked.iter().map(|e| e.name.clone()).collect();
            }
            if ui.small_button("None").clicked() {
                self.sel_entries.clear();
            }
            let n = self.sel_entries.len();
            ui.label(format!("{n} selected"));
            ui.separator();
            if ui.add_enabled(n > 0, egui::Button::new("Add selected")).clicked() {
                let chosen: Vec<CatalogEntry> = untracked.iter().filter(|e| self.sel_entries.contains(&e.name)).cloned().collect();
                self.backend.add_entries(&chosen, platform);
                self.sel_entries.clear();
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for entry in shown {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        let tracked = self.backend.is_tracked(&entry, platform);
                        let mut picked = tracked || self.sel_entries.contains(&entry.name);
                        let r = ui.add_enabled(!tracked, egui::Checkbox::without_text(&mut picked));
                        if r.changed() {
                            if picked {
                                self.sel_entries.insert(entry.name.clone());
                            } else {
                                self.sel_entries.remove(&entry.name);
                            }
                        }
                        let url = self.backend.entry_icon_url(&entry);
                        self.icon(ui, url, &entry.name, 48.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.strong(&entry.name);
                                if entry.verified {
                                    ui.small("✔ verified");
                                }
                                if entry.commercial {
                                    ui.small("commercial");
                                }
                            });
                            ui.small(entry.author.as_deref().unwrap_or(""));
                            ui.label(&entry.description);
                            let tags: Vec<String> = entry_tags(&entry).into_iter().collect();
                            ui.small(egui::RichText::new(tags.join(" · ")).color(ACCENT));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.backend.is_tracked(&entry, platform) {
                                ui.add_enabled(false, egui::Button::new("Added"));
                            } else if ui.button("Add").clicked() {
                                self.backend.add_entry(&entry, platform);
                            }
                        });
                    });
                });
            }
        });
    }

    fn installed_rows(&mut self, generation: u64) -> Vec<InstalledRow> {
        let want = (self.installed.query.clone(), generation);
        if self.installed.rows_for.as_ref() != Some(&want) {
            self.installed.rows = self.backend.installed_rows(&self.installed.query);
            self.installed.rows_for = Some(want);
        }
        let only = self.installed.only_with_repo;
        self.installed
            .rows
            .iter()
            .filter(|r| !only || !r.suggestions.is_empty() || !r.tracked.is_empty())
            .filter(|r| self.filter.matches(&r.tags.tags))
            .cloned()
            .collect()
    }

    fn installed_tab(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let rows = self.installed_rows(snap.generation);
        ui.horizontal(|ui| {
            if ui.button("⟳ Rescan").clicked() {
                self.backend.refresh_installed();
            }
            match snap.finding {
                Some((done, total)) => {
                    if ui.button(format!("Stop finding ({done}/{total})")).clicked() {
                        self.backend.stop_finding();
                    }
                }
                None => {
                    if ui
                        .button("Find repos for all")
                        .on_hover_text("Looks up repos for programs without one: homepage links first, then GitHub search (10 a minute)")
                        .clicked()
                    {
                        self.backend.find_repos_all();
                    }
                }
            }
            ui.add(egui::TextEdit::singleline(&mut self.installed.query).hint_text("Filter installed programs…").desired_width(260.0));
            ui.checkbox(&mut self.installed.only_with_repo, "With a repo");
            ui.label(format!("{} programs", rows.len()));
            if ui.button("+ Add program").on_hover_text("Add a program the scan missed (portable apps, programs without an uninstall entry)").clicked() {
                self.manual_form = Some(ManualProgram::default());
            }
        });
        self.manual_form(ui);
        self.groups_bar(ui, snap);
        Self::tag_filter_bar(ui, &snap.tag_counts(), &mut self.filter);
        // Selection, by program key; keys no longer installed are dropped.
        let sel = &mut self.installed.selected;
        sel.retain(|k| snap.installed.iter().any(|p| &p.key == k));
        let shown_sel = rows.iter().filter(|r| sel.contains(&r.program.key)).count();
        ui.horizontal(|ui| {
            ui.label("Select");
            if ui.small_button("All").clicked() {
                sel.extend(rows.iter().map(|r| r.program.key.clone()));
            }
            if ui.small_button("None").clicked() {
                sel.clear();
            }
            if ui.small_button("With a repo").clicked() {
                *sel = rows.iter().filter(|r| !r.suggestions.is_empty() || !r.tracked.is_empty()).map(|r| r.program.key.clone()).collect();
            }
            if ui.small_button("Untracked").clicked() {
                *sel = rows.iter().filter(|r| r.tracked.is_empty()).map(|r| r.program.key.clone()).collect();
            }
            let n = sel.len();
            ui.label(if shown_sel == n { format!("{n} selected") } else { format!("{n} selected ({shown_sel} shown)") });
            ui.separator();
            let keys: Vec<String> = sel.iter().cloned().collect();
            if ui
                .add_enabled(n > 0 && snap.finding.is_none(), egui::Button::new("Find repo for selected"))
                .on_hover_text("Homepage links first, then GitHub search (10 a minute). Stop it with the Stop button above.")
                .clicked()
            {
                self.backend.find_repos_many(Some(keys.clone()));
            }
            if ui
                .add_enabled(n > 0, egui::Button::new("Track official repo for selected"))
                .on_hover_text("Only installer links, catalog matches and repos marked likely official are tracked; the rest are skipped")
                .clicked()
            {
                self.backend.track_official_many(&keys);
            }
        });
        let targets: Vec<TagTarget> = self.installed.selected.iter().map(|k| TagTarget::Program { key: k.clone() }).collect();
        self.bulk_tags(ui, &targets);
        ui.separator();
        if rows.is_empty() {
            ui.label("No installed programs found. (Detection works on Windows; macOS and Linux are coming.)");
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for row in &rows {
                ui.push_id(&row.program.key, |ui| self.installed_row(ui, row));
                ui.separator();
            }
        });
    }

    fn installed_row(&mut self, ui: &mut egui::Ui, r: &InstalledRow) {
        let key = r.program.key.clone();
        let tracked = |url: &str| r.tracked.iter().any(|t| same_repo(&t.url, url));
        ui.horizontal_top(|ui| {
            let mut picked = self.installed.selected.contains(&key);
            if ui.checkbox(&mut picked, "").changed() {
                if picked {
                    self.installed.selected.insert(key.clone());
                } else {
                    self.installed.selected.remove(&key);
                }
            }
            let icon_repo = r.tracked.first().map(|t| t.url.clone()).or_else(|| r.suggestion.as_ref().map(|s| s.url.clone()));
            let url = icon_repo.and_then(|u| self.backend.repo_icon_url(&u));
            self.icon(ui, url, &r.program.name, 32.0);
            ui.vertical(|ui| {
                ui.set_width(260.0);
                ui.horizontal(|ui| {
                    ui.strong(&r.program.name);
                    if r.manual {
                        ui.small(egui::RichText::new("manual").color(egui::Color32::WHITE).background_color(ACCENT));
                    }
                });
                ui.small(r.program.publisher.as_deref().unwrap_or(""));
                self.tag_chips(ui, &r.tags, TagTarget::Program { key: key.clone() }, &format!("program:{key}"));
            });
            ui.vertical(|ui| {
                ui.set_width(110.0);
                ui.label(r.program.version.as_deref().unwrap_or("—"));
            });
            ui.vertical(|ui| {
                ui.set_width(ui.available_width().min(460.0).max(200.0));
                for t in &r.tracked {
                    ui.horizontal(|ui| {
                        ui.colored_label(ACCENT, if t.picked { "Linked" } else { "Matched by name" });
                        ui.small(&t.url);
                        if ui.small_button("Remove").on_hover_text("Stop tracking this repo").clicked() {
                            self.backend.remove(&t.url, Os::current());
                        }
                    });
                }
                if r.tracked.is_empty() {
                    match &r.suggestion {
                        Some(s) => {
                            ui.small(&s.url);
                            ui.small(egui::RichText::new(origin_text(s.origin)).weak());
                        }
                        None => {
                            ui.small(egui::RichText::new(if r.searched { "No repo found online" } else { "No repo found" }).weak());
                        }
                    }
                }
                if self.installed.open_for.as_deref() == Some(&key) {
                    ui.group(|ui| {
                        if r.suggestions.is_empty() {
                            ui.weak(if r.searched { "No candidates." } else { "No candidates yet: try Find repo." });
                        }
                        for s in &r.suggestions {
                            ui.horizontal_wrapped(|ui| {
                                ui.small(&s.url);
                                if s.likely_official {
                                    ui.colored_label(ACCENT, "likely official");
                                }
                                if !tracked(&s.url) && ui.small_button("Track").clicked() {
                                    self.backend.link_installed(&key, &s.url);
                                }
                            });
                            let mut info = origin_text(s.origin).to_string();
                            if let Some(n) = s.stars {
                                info.push_str(&format!(" · ★ {n}"));
                            }
                            if let Some(d) = &s.description {
                                info.push_str(&format!(" · {d}"));
                            }
                            ui.small(egui::RichText::new(info).weak());
                        }
                    });
                }
                if self.installed.alt_for.as_deref() == Some(&key) {
                    ui.horizontal(|ui| {
                        let r2 = ui.add(egui::TextEdit::singleline(&mut self.installed.alt_url).hint_text("https://github.com/owner/repo"));
                        let enter = r2.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let url = self.installed.alt_url.trim().to_string();
                        if (ui.add_enabled(!url.is_empty(), egui::Button::new("Link")).clicked() || enter) && !url.is_empty() {
                            self.backend.link_installed(&key, &url);
                            self.installed.alt_for = None;
                            self.installed.alt_url.clear();
                        }
                        if ui.button("Cancel").clicked() {
                            self.installed.alt_for = None;
                        }
                    });
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if r.manual {
                    if ui.button("Remove program").clicked() {
                        self.backend.remove_manual(&key);
                    }
                    if ui.button("Edit").clicked() {
                        self.manual_form = self.backend.snapshot().manual.into_iter().find(|m| m.key == key);
                    }
                }
                if ui.button("Guess tags").clicked() {
                    self.backend.guess_tags(&[TagTarget::Program { key: key.clone() }]);
                }
                let label = if r.tracked.is_empty() { "Use another repo" } else { "Add another repo" };
                if ui.button(label).clicked() {
                    self.installed.alt_for = Some(key.clone());
                    self.installed.alt_url.clear();
                }
                if !r.suggestions.is_empty() {
                    let open = self.installed.open_for.as_deref() == Some(&key);
                    let text = format!("{} ({})", if open { "Hide" } else { "Candidates" }, r.suggestions.len());
                    if ui.button(text).clicked() {
                        self.installed.open_for = if open { None } else { Some(key.clone()) };
                    }
                }
                if ui.button(if r.searched { "Find again" } else { "Find repo" }).clicked() {
                    self.backend.find_repos(&key);
                    self.installed.open_for = Some(key.clone());
                }
                if let Some(s) = r.suggestion.as_ref().filter(|s| s.likely_official && !tracked(&s.url)) {
                    if ui.add(egui::Button::new(egui::RichText::new("Track official repo").color(egui::Color32::WHITE)).fill(ACCENT)).clicked() {
                        self.backend.link_installed(&key, &s.url);
                    }
                }
            });
        });
    }

    fn detail_panel(&mut self, root: &mut egui::Ui, app: &App) {
        egui::Panel::right("detail").min_size(320.0).show(root, |ui| {
            ui.horizontal(|ui| {
                let url = self.backend.repo_icon_url(&app.url);
                self.icon(ui, url, &app.name, 64.0);
                ui.heading(&app.name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("✕").clicked() {
                        self.selected = None;
                    }
                });
            });
            ui.label(format!("by {}", app.author));
            ui.hyperlink(&app.url);
            ui.separator();
            egui::Grid::new("facts").num_columns(2).show(ui, |ui| {
                ui.label("Platform");
                ui.label(os_label(app.platform));
                ui.end_row();
                ui.label("Installed");
                ui.label(app.installed_version.as_deref().unwrap_or("not installed"));
                ui.end_row();
                ui.label("Latest");
                ui.label(&app.latest_version);
                ui.end_row();
                ui.label("Released");
                ui.label(app.release_date.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default());
                ui.end_row();
                ui.label("Download");
                match (&app.latest_asset, &app.latest_asset_info) {
                    (Some(a), Some(i)) => ui.label(format!("{}\n{:?} · {:?}", a.name, i.kind, i.arch)),
                    _ => ui.label("no file for this platform"),
                };
                ui.end_row();
            });
            ui.horizontal(|ui| {
                if app.latest_asset.is_some() && ui.button("⬇ Download").clicked() {
                    self.backend.download(&app.url, app.platform);
                }
                if ui.button("Check").clicked() {
                    self.backend.check(Some((app.url.clone(), app.platform)));
                }
                if ui
                    .button("Guess tags")
                    .on_hover_text("Guess again from the catalog and the repo's GitHub topics; tags you removed stay removed")
                    .clicked()
                {
                    self.backend.guess_tags(&[TagTarget::App { url: app.url.clone(), os: app.platform }]);
                }
                if ui.button("Remove").clicked() {
                    self.backend.remove(&app.url, app.platform);
                    self.selected = None;
                }
            });
            ui.separator();
            ui.strong("Changelog");
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.label(app.changelog.as_deref().unwrap_or("—"));
            });
        });
    }
}

impl eframe::App for DiscoveriumApp {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        if let Some(tray) = &self.tray {
            for action in tray.poll() {
                match action {
                    TrayAction::Open => ctx.send_viewport_cmd(egui::ViewportCommand::Focus),
                    TrayAction::Check => self.backend.check(None),
                    TrayAction::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                }
            }
        }
        let snap = self.backend.snapshot();
        egui::Panel::top("tabs").show(root, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Discoverium");
                ui.separator();
                ui.selectable_value(&mut self.tab, Tab::Apps, format!("Apps ({})", snap.apps.len()));
                ui.selectable_value(&mut self.tab, Tab::Search, "Search");
                ui.selectable_value(&mut self.tab, Tab::Installed, "Installed");
            });
        });
        egui::Panel::bottom("status").show(root, |ui| {
            ui.horizontal(|ui| {
                if snap.busy > 0 {
                    ui.spinner();
                }
                ui.label(&snap.status);
            });
        });
        let selected = self
            .selected
            .as_ref()
            .and_then(|(u, o)| snap.apps.iter().find(|a| &a.url == u && a.platform == *o).cloned());
        if let Some(app) = selected {
            self.detail_panel(root, &app);
        }
        egui::CentralPanel::default().show(root, |ui| match self.tab {
            Tab::Apps => self.apps_tab(ui, &snap),
            Tab::Search => self.search_tab(ui),
            Tab::Installed => self.installed_tab(ui, &snap),
        });
    }
}

fn main() -> eframe::Result {
    // One running copy per data folder; held until the app exits.
    let _instance = discoverium_platform::instance::single_instance_or_exit(&Store::default_path());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Discoverium (egui)")
            .with_inner_size([1100.0, 720.0]),
        ..Default::default()
    };
    eframe::run_native("Discoverium (egui)", options, Box::new(|cc| Ok(Box::new(DiscoveriumApp::new(cc)))))
}
