//! Discoverium Desktop: egui front-end prototype.
//!
//! Screens: tracked apps (with update badges), Search (with the platform
//! selector) and an app detail panel. Plus a tray icon on Windows/macOS.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use discoverium_core::catalog::CatalogEntry;
use discoverium_core::model::App;
use discoverium_core::service::{has_update, Backend, Snapshot, Store};
use discoverium_core::target::Os;
use discoverium_tray::{Tray, TrayAction};
use eframe::egui;

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Apps,
    Search,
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
}

fn os_label(os: Os) -> &'static str {
    match os {
        Os::Windows => "Windows",
        Os::Macos => "macOS",
        Os::Linux => "Linux",
        Os::Android => "Android",
    }
}

impl DiscoveriumApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let backend = Backend::new(Store::default_path());
        let ctx = cc.egui_ctx.clone();
        backend.set_on_change(move || ctx.request_repaint());
        if let Ok(list) = discoverium_platform::installed::list() {
            backend.update_apps(|apps| {
                discoverium_platform::installed::apply_detected(apps, &list);
            });
        }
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
        }
    }

    fn refresh_search(&mut self) {
        self.results = self.backend.search(self.platform, &self.query);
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
        if snap.apps.is_empty() {
            ui.label("No apps tracked yet. Find some in Search, or add a GitHub URL above.");
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("apps").striped(true).num_columns(5).show(ui, |ui| {
                ui.strong("App");
                ui.strong("Platform");
                ui.strong("Installed");
                ui.strong("Latest");
                ui.strong("");
                ui.end_row();
                for app in &snap.apps {
                    let key = (app.url.clone(), app.platform);
                    let sel = self.selected.as_ref() == Some(&key);
                    if ui
                        .selectable_label(sel, format!("{}\n{}", app.name, app.author))
                        .clicked()
                    {
                        self.selected = Some(key.clone());
                    }
                    ui.label(os_label(app.platform));
                    ui.label(app.installed_version.as_deref().unwrap_or("—"));
                    if has_update(app) {
                        ui.colored_label(egui::Color32::from_rgb(0x1f, 0xa1, 0x9a), format!("{}  ⬆ update", app.latest_version));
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
            }
            ui.label(format!("{} apps", self.results.len()));
        });
        ui.separator();
        let platform = self.platform;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for entry in self.results.clone() {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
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
                            ui.small(entry.categories.join(", "));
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

    fn detail_panel(&mut self, root: &mut egui::Ui, app: &App) {
        egui::Panel::right("detail").min_size(320.0).show(root, |ui| {
            ui.horizontal(|ui| {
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
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Discoverium (egui)")
            .with_inner_size([1100.0, 720.0]),
        ..Default::default()
    };
    eframe::run_native("Discoverium (egui)", options, Box::new(|cc| Ok(Box::new(DiscoveriumApp::new(cc)))))
}
