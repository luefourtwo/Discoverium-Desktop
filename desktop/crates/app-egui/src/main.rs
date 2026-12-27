//! Discoverium Desktop: egui front end.
//!
//! The same screens, labels and order as the Tauri build: Apps, Search,
//! Installed and Settings (categories on the left), the app detail panel,
//! plus a tray icon. Looks, Show filters, the tag row, selection text and
//! the Settings lists come from the core's `view` module, shared by all
//! four front ends.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod chrome;
mod detail;
mod glass;
mod lists;
mod look;
mod settings;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use discoverium_core::catalog::CatalogEntry;
use discoverium_core::service::{Backend, InstalledRow, ManualProgram, Snapshot, Store, TagTarget};
use discoverium_core::tags::{Group, TagFilter, TagSet};
use discoverium_core::target::Os;
use discoverium_core::view::{self, Look};
use discoverium_tray::{Tray, TrayAction};
use eframe::egui::{self, RichText};

use look::{Colors, Icons};

#[derive(PartialEq, Eq, Clone, Copy, Hash)]
pub enum Tab {
    Apps,
    Search,
    Installed,
    Settings,
}

impl Tab {
    fn key(self) -> &'static str {
        match self {
            Tab::Apps => "apps",
            Tab::Search => "search",
            Tab::Installed => "installed",
            Tab::Settings => "settings",
        }
    }
}

/// Messages under each token (and the proxy), set by Save/Remove/Test.
pub type Messages = Arc<Mutex<HashMap<String, (bool, String)>>>;

pub struct DiscoveriumApp {
    backend: Backend,
    tab: Tab,
    platform: Os,
    query: String,
    add_url: String,
    results: Vec<CatalogEntry>,
    results_for: Option<(String, Os, u64)>,
    /// App in the detail panel.
    selected: Option<(String, Os)>,
    /// Only while "Keep running in the tray" is on.
    tray: Option<Tray>,
    /// Set by the tray's Quit, so that close isn't turned into hide.
    quitting: bool,
    /// App icons by URL (uploaded once), and the Settings icons.
    textures: HashMap<String, egui::TextureHandle>,
    icons: Icons,
    /// Selections, kept by key across filters; keys that vanish are dropped.
    sel_apps: HashSet<(String, Os)>,
    sel_entries: HashSet<String>,
    sel_progs: HashSet<String>,
    confirm_remove: bool,
    /// Tag filter for Apps and Installed (groups set it), and for Search.
    filter: TagFilter,
    search_filter: TagFilter,
    /// Tabs whose long tag row is open.
    tags_expanded: HashSet<&'static str>,
    /// Group being renamed (`Some(old)`) or saved (`None`), and its name.
    group_edit: Option<(Option<String>, String)>,
    tag_input_for: Option<String>,
    tag_text: String,
    bulk_tag: String,
    manual_form: Option<ManualProgram>,
    // Installed.
    installed_query: String,
    installed_rows: Vec<InstalledRow>,
    installed_for: Option<(String, u64)>,
    open_for: Option<String>,
    alt_for: Option<String>,
    alt_url: String,
    find_all: bool,
    // Detail panel.
    versions_open: bool,
    confirm_version: Option<String>,
    open_notes: Option<String>,
    open_error: String,
    // Settings › Source-specific. Typed tokens stay in this window until saved.
    token_draft: HashMap<&'static str, String>,
    token_show: HashSet<&'static str>,
    token_msg: Messages,
    token_testing: Arc<std::sync::atomic::AtomicBool>,
    proxy_draft: Option<String>,
    settings_query: String,
    focus_add_url: bool,
    /// Row heights from the last frame, so cells can be centred.
    row_h: HashMap<String, f32>,
    look: Look,
    glass: glass::Glass,
    c: Colors,
}

impl DiscoveriumApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let backend = Backend::new(Store::default_path());
        let ctx = cc.egui_ctx.clone();
        backend.set_on_change(move || ctx.request_repaint());
        backend.set_installed_provider(discoverium_platform::installed::provider());
        backend.set_file_version_reader(discoverium_platform::files::file_version_reader());
        backend.set_launcher(discoverium_platform::files::launcher());
        backend.set_secret_store(discoverium_platform::secrets::store());
        let platform = backend.target().os;
        let first = current_look(&cc.egui_ctx, &backend.snapshot());
        look::install_fonts(&cc.egui_ctx, first.style);
        look::apply(&cc.egui_ctx, &first);
        DiscoveriumApp {
            backend,
            tab: Tab::Apps,
            platform,
            query: String::new(),
            add_url: String::new(),
            results: Vec::new(),
            results_for: None,
            selected: None,
            tray: None,
            quitting: false,
            textures: HashMap::new(),
            icons: Icons::default(),
            sel_apps: HashSet::new(),
            sel_entries: HashSet::new(),
            sel_progs: HashSet::new(),
            confirm_remove: false,
            filter: TagFilter::default(),
            search_filter: TagFilter::default(),
            tags_expanded: HashSet::new(),
            group_edit: None,
            tag_input_for: None,
            tag_text: String::new(),
            bulk_tag: String::new(),
            manual_form: None,
            installed_query: String::new(),
            installed_rows: Vec::new(),
            installed_for: None,
            open_for: None,
            alt_for: None,
            alt_url: String::new(),
            find_all: false,
            versions_open: false,
            confirm_version: None,
            open_notes: None,
            open_error: String::new(),
            token_draft: HashMap::new(),
            token_show: HashSet::new(),
            token_msg: Messages::default(),
            token_testing: Default::default(),
            proxy_draft: None,
            settings_query: String::new(),
            focus_add_url: false,
            row_h: HashMap::new(),
            c: Colors::of(&first),
            look: first,
            glass: glass::Glass::new(cc),
        }
    }

    /// Saves one look/UI setting (`Null` removes it).
    fn set_ui(&self, key: &str, value: serde_json::Value) {
        self.backend.set_ui([(key.to_string(), value)].into_iter().collect());
    }

    fn backdrop_fill(&self, color: egui::Color32, alpha: f32) -> egui::Color32 {
        if self.glass.active() {
            color.gamma_multiply(if self.c.style.key == "redmond" { 0.86 } else { alpha })
        } else {
            color
        }
    }

    fn go_settings(&mut self, section: &str) {
        self.tab = Tab::Settings;
        self.set_ui("settings_section", if section == "updates" { serde_json::Value::Null } else { section.into() });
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
                egui::Image::new(egui::load::SizedTexture::new(t.id(), egui::vec2(size, size))).corner_radius(radius).paint_at(ui, rect);
            }
            None => {
                let p = ui.painter();
                p.rect_filled(rect, radius, look::blend(self.c.accent, self.c.bg, 0.2));
                let letter = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().to_string();
                p.text(rect.center(), egui::Align2::CENTER_CENTER, letter, egui::FontId::proportional(size * 0.5), self.c.accent);
            }
        }
    }

    // ------------------------------------------------- shared bars ---

    /// The groups bar: saved tag filters, like browser bookmarks.
    fn groups_bar(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let c = self.c.clone();
        let active = group_for(&snap.groups, &self.filter);
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.label(look::muted(&c, "Groups"));
            for g in &snap.groups {
                if let Some((Some(old), name)) = &mut self.group_edit {
                    if old == &g.name {
                        let r = ui.add(egui::TextEdit::singleline(name).desired_width(120.0));
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if look::primary(ui, &c, true, "Save").clicked() || enter {
                            if !name.trim().is_empty() {
                                self.backend.rename_group(old, name);
                            }
                            self.group_edit = None;
                        } else if look::mini(ui, true, "Cancel").clicked() {
                            self.group_edit = None;
                        }
                        continue;
                    }
                }
                let on = active.as_deref() == Some(g.name.as_str());
                let mode = if g.match_all { "All" } else { "Any" };
                let tags: Vec<&str> = g.tags.iter().map(String::as_str).collect();
                if look::toggle(ui, &c, on, &format!("★ {}", g.name)).on_hover_text(format!("{mode} of: {}", tags.join(", "))).clicked() {
                    self.filter = if on { TagFilter::default() } else { TagFilter { tags: g.tags.clone(), match_all: g.match_all, untagged: g.untagged } };
                }
                if ui.small_button("✎").on_hover_text("Rename").clicked() {
                    self.group_edit = Some((Some(g.name.clone()), g.name.clone()));
                }
                if ui.small_button(egui::RichText::new("✕").color(c.danger_text)).on_hover_text("Delete group").clicked() {
                    self.backend.delete_group(&g.name);
                }
            }
            if snap.groups.is_empty() {
                ui.label(look::small_muted(&c, "none yet: pick tags below, then save them as a group"));
            }
            match &mut self.group_edit {
                Some((None, name)) => {
                    let r = ui.add(egui::TextEdit::singleline(name).hint_text("Group name").desired_width(120.0));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if look::primary(ui, &c, true, "Save").clicked() || enter {
                        if !name.trim().is_empty() {
                            let g = Group { name: name.clone(), tags: self.filter.tags.clone(), match_all: self.filter.match_all, untagged: self.filter.untagged };
                            self.backend.save_group(g);
                        }
                        self.group_edit = None;
                    } else if look::mini(ui, true, "Cancel").clicked() {
                        self.group_edit = None;
                    }
                }
                Some(_) => {}
                None => {
                    if view::tag_filter_active(&self.filter) && active.is_none() && look::mini(ui, true, "+ Save filter as group").clicked() {
                        self.group_edit = Some((None, String::new()));
                    }
                }
            }
        });
    }

    /// The tag row: All / None, tag chips with counts ("+N more" past 24),
    /// Untagged, Any/All of these, and how many are picked.
    fn tag_filter_bar(&mut self, ui: &mut egui::Ui, tab: Tab, info: &view::TagCounts, search: bool) -> bool {
        let c = self.c.clone();
        let expanded = self.tags_expanded.contains(tab.key());
        let mut f = if search { self.search_filter.clone() } else { self.filter.clone() };
        let before = f.clone();
        let mut toggle_expand = false;
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.label(look::muted(&c, "Tags"));
            if !info.counts.is_empty() || info.untagged > 0 {
                let all = view::tags_select_all(info);
                let mut all_picked = f.tags == all.tags && f.untagged == all.untagged && !f.match_all;
                if look::checkbox(ui, &c, &mut all_picked, "All")
                    .on_hover_text("Pick every tag here, including Untagged").changed()
                {
                    f = if all_picked { all } else { view::tags_select_none(&f) };
                }
                if look::mini(ui, view::tag_filter_active(&f), "None").on_hover_text("Clear the tag filter (Show and text filters stay)").clicked() {
                    f = view::tags_select_none(&f);
                }
            }
            let shown = view::visible_tags(info, &f, view::TAG_ROW_LIMIT, expanded);
            if shown.is_empty() {
                ui.label(look::small_muted(&c, "no tags yet"));
            }
            let shown_n = shown.len();
            for (t, n) in shown {
                let mut on = f.tags.contains(t);
                if look::tag_picker(ui, &c, &mut on, t, *n).changed() {
                    if on {
                        f.tags.insert(t.clone());
                    } else {
                        f.tags.remove(t);
                    }
                }
            }
            if info.counts.len() > view::TAG_ROW_LIMIT {
                let text = if expanded { "Fewer".to_string() } else { format!("+{} more", info.counts.len() - shown_n) };
                if look::mini(ui, true, &text).clicked() {
                    toggle_expand = true;
                }
            }
            if info.untagged > 0 {
                look::tag_picker(ui, &c, &mut f.untagged, "Untagged", info.untagged).on_hover_text("Items without any tag");
            }
            if f.tags.len() > 1 {
                let mode = if f.match_all { "All of these" } else { "Any of these" };
                if look::mini(ui, true, mode).on_hover_text("Switch between items with all of the picked tags and items with any of them").clicked() {
                    f.match_all = !f.match_all;
                }
            }
            if view::tag_filter_active(&f) {
                ui.label(look::small_muted(&c, format!("{} picked", f.tags.len() + usize::from(f.untagged))));
            }
        });
        if toggle_expand && !self.tags_expanded.remove(tab.key()) {
            self.tags_expanded.insert(tab.key());
        }
        let changed = f != before;
        if search {
            self.search_filter = f;
        } else {
            self.filter = f;
        }
        changed
    }

    /// The Show row: All, each chip with its count, Clear filters.
    fn show_bar(&mut self, ui: &mut egui::Ui, snap: &Snapshot, tab: Tab, chips: &[view::ShowChip], keys: &[Vec<&'static str>], other_filters: bool) {
        let c = self.c.clone();
        let picked = view::show_picked(&snap.ui, tab.key());
        let counts = view::show_counts(chips, keys.iter().map(Vec::as_slice));
        let key = format!("show_{}", tab.key());
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.label(look::muted(&c, "Show"));
            look::segmented(ui, &c, |ui| {
                let total = chips.len() + 1;
                if look::segment(ui, &c, picked.is_empty(), "All", keys.len(), 0, total).clicked() {
                    self.set_ui(&key, serde_json::Value::Null);
                }
                for (i, (chip, n)) in chips.iter().zip(counts).enumerate() {
                    let r = look::segment(ui, &c, picked.iter().any(|p| p == chip.key), chip.label, n, i + 1, total);
                    let r = if chip.tip.is_empty() { r } else { r.on_hover_text(chip.tip) };
                    if r.clicked() {
                        let next = view::show_toggle(&picked, chip.key);
                        self.set_ui(&key, if next.is_empty() { serde_json::Value::Null } else { serde_json::json!(next) });
                    }
                }
            });
            if (!picked.is_empty() || other_filters) && look::mini(ui, true, "Clear filters").on_hover_text("Show everything: clears Show, tag and text filters").clicked() {
                self.clear_filters(tab);
            }
        });
    }

    fn clear_filters(&mut self, tab: Tab) {
        self.set_ui(&format!("show_{}", tab.key()), serde_json::Value::Null);
        if tab == Tab::Search {
            self.search_filter = view::tags_select_none(&self.search_filter);
        } else {
            self.filter = view::tags_select_none(&self.filter);
        }
        if tab == Tab::Installed {
            self.installed_query.clear();
        }
    }

    fn nothing_matches(&mut self, ui: &mut egui::Ui, tab: Tab) {
        ui.add_space(self.c.scale.pad);
        ui.vertical_centered(|ui| {
            ui.label("Nothing matches these filters.");
            if ui.button("Clear filters").clicked() {
                self.clear_filters(tab);
            }
        });
        ui.add_space(self.c.scale.pad);
    }

    /// An item's tags as chips (guessed ones in italics) with × to remove,
    /// "+" to add one (Add / Cancel), and Guess tags.
    fn tag_chips(&mut self, ui: &mut egui::Ui, ts: &TagSet, target: TagTarget, row: &str, guess_tip: &str) {
        let c = self.c.clone();
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.spacing_mut().item_spacing.x = 4.0;
            for t in &ts.tags {
                let auto = ts.is_auto(t);
                // Painted behind the name and its ×, so the row still wraps.
                let bg = ui.painter().add(egui::Shape::Noop);
                ui.add_space(c.scale.gap / 2.0);
                let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, 1.0);
                let tag_size = c.scale.font_small;
                let (fill, fg) = c.tag_colors(t);
                let text = RichText::new(t).size(tag_size).color(fg);
                let text = if auto { text.italics() } else { text };
                let name = ui.label(text).on_hover_text(if auto { "guessed" } else { "added by you" });
                let x = ui.add(egui::Button::new(RichText::new("×").size(tag_size).color(c.muted)).small().frame(false)).on_hover_text("Remove tag");
                look::focus_ring(ui, &x, c.control_radius(), c.focus());
                if x.clicked() {
                    self.backend.remove_tag(std::slice::from_ref(&target), t);
                }
                ui.spacing_mut().item_spacing.x = gap;
                if (name.rect.center().y - x.rect.center().y).abs() < 8.0 {
                    let r = name.rect.union(x.rect);
                    let half_height = c.scale.control_small / 2.0;
                    let r = egui::Rect::from_min_max(egui::pos2(r.left() - 7.0, r.center().y - half_height), egui::pos2(r.right() + 1.0, r.center().y + half_height));
                    ui.painter().set(bg, egui::Shape::rect_filled(r, c.chip_radius(), fill));
                    if c.style.key != "liquid" && !c.color_use.status {
                        ui.painter().add(egui::Shape::rect_stroke(r, c.chip_radius(), egui::Stroke::new(1.0, c.border), egui::StrokeKind::Inside));
                    }
                }
            }
            if self.tag_input_for.as_deref() == Some(row) {
                let r = ui.add(egui::TextEdit::singleline(&mut self.tag_text).hint_text("New tag").desired_width(90.0));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.tag_input_for = None;
                } else {
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let has = !self.tag_text.trim().is_empty();
                    if (look::primary(ui, &c, has, "Add").clicked() || enter) && has {
                        self.backend.add_tag(std::slice::from_ref(&target), self.tag_text.trim());
                        self.tag_text.clear();
                        self.tag_input_for = None;
                    } else if look::mini(ui, true, "Cancel").clicked() {
                        self.tag_input_for = None;
                    } else if !r.has_focus() && !r.lost_focus() && self.tag_text.is_empty() {
                        r.request_focus();
                    }
                }
            } else if look::mini(ui, true, "+").on_hover_text("Add a tag").clicked() {
                self.tag_input_for = Some(row.to_string());
                self.tag_text.clear();
            }
            if look::mini(ui, true, "Guess tags").on_hover_text(guess_tip).clicked() {
                self.backend.guess_tags(std::slice::from_ref(&target));
            }
        });
    }

    /// "Tags [___] Add / Remove / Guess for selected" in a selection bar.
    fn bulk_tags(&mut self, ui: &mut egui::Ui, targets: &[TagTarget], guess_tip: &str) {
        let c = self.c.clone();
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.label(look::muted(&c, "Tags"));
            ui.add(egui::TextEdit::singleline(&mut self.bulk_tag).hint_text("tag").desired_width(110.0));
            let n = targets.len();
            let has = !self.bulk_tag.trim().is_empty();
            if look::mini(ui, n > 0 && has, "Add tag to selected").clicked() {
                self.backend.add_tag(targets, self.bulk_tag.trim());
            }
            if look::danger_mini(ui, &c, n > 0 && has, "Remove tag from selected").clicked() {
                self.backend.remove_tag(targets, self.bulk_tag.trim());
            }
            if look::mini(ui, n > 0, "Guess tags for selected").on_hover_text(guess_tip).clicked() {
                self.backend.guess_tags(targets);
            }
        });
    }
}

/// The saved group the filter is, if any (tags, any/all and untagged).
fn group_for(groups: &[Group], f: &TagFilter) -> Option<String> {
    if !view::tag_filter_active(f) {
        return None;
    }
    groups.iter().find(|g| g.tags == f.tags && g.match_all == f.match_all && g.untagged == f.untagged).map(|g| g.name.clone())
}

// ------------------------------------------------------------- rows ---

/// One table row: a click target behind its cells (buttons stay on top),
/// a highlight when `selected`, and cells centred on the row's height
/// (measured last frame).
pub fn table_row(
    ui: &mut egui::Ui,
    heights: &mut HashMap<String, f32>,
    id: &str,
    selected: Option<bool>,
    c: &Colors,
    cells: impl FnOnce(&mut egui::Ui, f32) -> f32,
) -> egui::Response {
    let minimum = c.scale.row;
    let h = heights.get(id).copied().unwrap_or(minimum).max(minimum);
    let sense = if selected.is_some() { egui::Sense::click() } else { egui::Sense::hover() };
    let selected = selected.unwrap_or(false);
    let r = ui.scope_builder(egui::UiBuilder::new().id_salt(id).sense(sense), |ui| {
        let bg = ui.painter().add(egui::Shape::Noop);
        BLOCKS.with(|b| b.borrow_mut().1 = 0.0);
        let cells_h = ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| cells(ui, h)).inner;
        let measured = cells_h.max(BLOCKS.with(|b| b.borrow().1));
        (bg, measured)
    });
    let (bg, measured) = r.inner;
    let rect = egui::Rect::from_min_max(
        egui::pos2(ui.max_rect().left(), r.response.rect.top()),
        egui::pos2(ui.max_rect().right().max(r.response.rect.right()), r.response.rect.bottom()),
    );
    let base = match (c.style.key, selected) {
        ("material", true) => c.selected,
        ("redmond", true) => look::blend(c.text, c.raised, 0.07),
        (_, true) => look::blend(c.accent, c.raised, 0.18),
        _ => c.raised,
    };
    ui.painter().set(bg, egui::Shape::rect_filled(rect, 0.0, look::state_fill(&r.response, c.text, base)));
    ui.painter().hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, c.line));
    look::focus_ring(ui, &r.response, c.style.radius, c.focus());
    let next = measured.max(minimum);
    if (next - h).abs() > 0.5 {
        heights.insert(id.to_string(), next);
        ui.ctx().request_repaint();
    }
    r.response
}

/// A fixed-width cell of a [`table_row`]; returns its content height.
pub fn cell(ui: &mut egui::Ui, w: f32, h: f32, right: bool, add: impl FnOnce(&mut egui::Ui)) -> f32 {
    let layout = if right { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    ui.allocate_ui_with_layout(egui::vec2(w, h), layout, |ui| {
        ui.set_min_size(egui::vec2(w, h));
        ui.set_max_width(w);
        let ch = ui.scope(add).response.rect.height();
        if ch >= h - 0.5 { 0.0 } else { ch }
    })
    .inner
}

/// A wrapping cell (buttons that may take two lines).
pub fn wrap_cell(ui: &mut egui::Ui, w: f32, h: f32, add: impl FnOnce(&mut egui::Ui)) -> f32 {
    ui.allocate_ui_with_layout(egui::vec2(w, h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_size(egui::vec2(w, h));
        ui.set_max_width(w);
        ui.scope(|ui| ui.horizontal_wrapped(add)).response.rect.height()
    })
    .inner
}

pub fn header_cell(ui: &mut egui::Ui, c: &Colors, w: f32, text: &str) {
    ui.allocate_ui_with_layout(egui::vec2(w, c.scale.control), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(w);
        ui.label(look::heading(c, text).color(c.muted).size(c.scale.font_small));
    });
}

// Determine the palette and scale for the current system and app settings.
fn current_look(ctx: &egui::Context, snap: &Snapshot) -> Look {
    let windows_dark = ctx.system_theme() != Some(egui::Theme::Light);
    view::look_env(&snap.ui, windows_dark, discoverium_platform::windows_transparency())
}

impl eframe::App for DiscoveriumApp {
    // Runs while the window is hidden too, so the tray keeps working.
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let snap = self.backend.snapshot();
        let lk = current_look(ctx, &snap);
        if self.look != lk {
            if self.look.style.fonts != lk.style.fonts {
                look::install_fonts(ctx, lk.style);
                ctx.request_repaint();
            }
            if self.look.scale != lk.scale {
                self.row_h.clear();
            }
            look::apply(ctx, &lk);
            self.c = Colors::of(&lk);
            self.look = lk;
        }
        self.glass.sync(ctx, frame, &self.look);
        // Changes to Windows Transparency effects may arrive without input.
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        let want = view::close_to_tray(&snap.ui);
        if want && self.tray.is_none() {
            let c = ctx.clone();
            self.tray = discoverium_tray::create("Discoverium", move || c.request_repaint());
        } else if !want && self.tray.is_some() {
            self.tray = None;
        }
        if let Some(tray) = &self.tray {
            for action in tray.poll() {
                match action {
                    TrayAction::Open => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                    TrayAction::Check => self.backend.check(None),
                    TrayAction::Quit => {
                        self.quitting = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
        // Closing quits, unless the tray setting is on: then it hides.
        if self.tray.is_some() && !self.quitting && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.glass.active() {
            [0.0; 4]
        } else {
            self.c.bg.to_normalized_gamma_f32()
        }
    }

    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // eframe creates the root UI before calling logic.
        root.reset_style();
        let snap = self.backend.snapshot();
        let c = self.c.clone();
        let scale = c.scale;
        egui::Panel::bottom("status")
            .frame(c.card(0.0).fill(c.bg).inner_margin(egui::Margin::symmetric(scale.pad as i8, (scale.gap / 2.0) as i8)).stroke(if c.style.key == "default" { egui::Stroke::new(1.0, c.line_strong) } else { egui::Stroke::new(1.0, egui::Color32::TRANSPARENT) }))
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    if snap.busy > 0 {
                        ui.spinner();
                    }
                    ui.label(look::small_muted(&c, &snap.status));
                });
            });
        self.chrome(root);
        let selected = self.selected.as_ref().and_then(|(u, o)| snap.apps.iter().find(|a| &a.url == u && a.platform == *o).cloned());
        if let Some(app) = selected {
            self.detail_panel(root, &snap, &app);
        }
        let margin = if self.tab == Tab::Settings {
            egui::Margin::ZERO
        } else {
            egui::Margin { top: 0, ..egui::Margin::same(scale.pad as i8) }
        };
        let main_fill = if self.tab == Tab::Settings {
            egui::Color32::TRANSPARENT
        } else {
            self.backdrop_fill(c.bg, 1.0)
        };
        let main_frame = egui::Frame::new().fill(main_fill);
        egui::CentralPanel::default().frame(main_frame.inner_margin(margin)).show(root, |ui| {
            // A child that is not allocated in the panel, so a wide row can't
            // make the panel (which remembers its size) wider than the window.
            let rect = ui.available_rect_before_wrap();
            let fab = c.style.key == "material" && self.tab == Tab::Apps;
            // The floating button sits over the list (as in Tauri), so the list is
            // the same size in every style.
            let content = rect;
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(content).layout(egui::Layout::top_down(egui::Align::Min)));
            inner.set_clip_rect(content.intersect(ui.clip_rect()));
            let draw = |this: &mut Self, ui: &mut egui::Ui| match this.tab {
                Tab::Apps => this.apps_tab(ui, &snap),
                Tab::Search => this.search_tab(ui, &snap),
                Tab::Installed => this.installed_tab(ui, &snap),
                Tab::Settings => this.settings_tab(ui, &snap),
            };
            if self.tab != Tab::Settings && content.height() < 9.0 * scale.row {
                egui::ScrollArea::vertical().id_salt(self.tab.key()).auto_shrink([false, false])
                    .show(&mut inner, |ui| {
                        draw(self, ui);
                        look::reveal_focus(ui);
                    });
            } else {
                draw(self, &mut inner);
                look::reveal_focus(&inner);
            }
            if fab {
                self.add_fab(ui, rect);
            }
            ui.allocate_rect(rect, egui::Sense::hover());
        });
    }
}

fn main() -> eframe::Result {
    // One running copy per data folder, held until the app exits. A second
    // launch asks this one to come forward.
    let instance = discoverium_platform::instance::single_instance_or_exit(&Store::default_path());
    let ctx_slot: Arc<Mutex<Option<egui::Context>>> = Arc::default();
    if let Some(lock) = &instance {
        let slot = ctx_slot.clone();
        let _ = lock.listen(move || {
            if let Some(ctx) = slot.lock().unwrap().clone() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                ctx.request_repaint();
            }
        });
    }
    let options = eframe::NativeOptions {
        // Enable transparency only after the renderer confirms surface alpha support.
        viewport: egui::ViewportBuilder::default().with_title("Discoverium (egui)").with_inner_size([1100.0, 720.0]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "Discoverium (egui)",
        options,
        Box::new(move |cc| {
            *ctx_slot.lock().unwrap() = Some(cc.egui_ctx.clone());
            Ok(Box::new(DiscoveriumApp::new(cc)))
        }),
    );
    drop(instance);
    result
}

/// Space that pushes buttons with these labels to the right edge of a
/// `w`-wide left-to-right cell (so keyboard order stays left to right).
pub fn push_right(ui: &mut egui::Ui, w: f32, labels: &[&str]) {
    let pad = ui.spacing().button_padding.x * 2.0;
    let gap = ui.spacing().item_spacing.x;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let total: f32 = labels.iter().map(|l| ui.painter().layout_no_wrap(l.to_string(), font.clone(), egui::Color32::WHITE).size().x + pad).sum::<f32>()
        + gap * labels.len().saturating_sub(1) as f32;
    ui.add_space((w - total - gap - 2.0).max(0.0));
}

/// A group of widgets pushed to the right end of a wrapping row, using its
/// width from the last frame; when it doesn't fit it starts the next line.
pub fn right_group(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    let key = ui.scope_id().with(id);
    let prev: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(0.0);
    let gap = ui.spacing().item_spacing.x;
    // In a wrapping row available_width() is the whole row, not what is
    // left of this line.
    let left = |ui: &egui::Ui| ui.max_rect().right() - ui.cursor().min.x;
    if prev + gap > left(ui) {
        ui.end_row();
    }
    let avail = left(ui);
    if prev > 0.0 {
        ui.add_space((avail - prev - gap - 1.0).max(0.0));
    }
    // The content width, which can be more than the room it was given.
    let w = ui.horizontal(|ui| {
        add(ui);
        ui.min_rect().width()
    })
    .inner;
    ui.data_mut(|d| d.insert_temp(key, w));
    if prev == 0.0 {
        ui.ctx().request_repaint();
    }
}

thread_local! {
    /// Block heights from the last frame (for [`vcenter`]), and the tallest
    /// block in the row being drawn.
    static BLOCKS: std::cell::RefCell<(HashMap<String, f32>, f32)> = Default::default();
}

/// A vertical block centred in the rest of its cell, using its height
/// from the last frame (egui lays out in one pass).
pub fn vcenter(ui: &mut egui::Ui, key: &str, add: impl FnOnce(&mut egui::Ui)) {
    let avail = ui.available_height();
    let prev = BLOCKS.with(|b| b.borrow().0.get(key).copied()).unwrap_or(avail);
    ui.vertical(|ui| {
        ui.add_space(((avail - prev) / 2.0).max(0.0));
        let h = ui.scope(add).response.rect.height();
        BLOCKS.with(|b| {
            let mut b = b.borrow_mut();
            if (b.0.get(key).copied().unwrap_or(-1.0) - h).abs() > 0.5 {
                b.0.insert(key.to_string(), h);
                ui.ctx().request_repaint();
            }
            b.1 = b.1.max(h);
        });
    });
}
