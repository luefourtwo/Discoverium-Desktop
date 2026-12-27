
use eframe::egui::{self, Align2, Color32, Frame, Margin, Rect, Sense, Ui, vec2};

use crate::{DiscoveriumApp, Tab, look};

const PAGES: [(Tab, &str); 3] = [
    (Tab::Apps, "Apps"), (Tab::Search, "Search"), (Tab::Installed, "Installed"),
];

impl DiscoveriumApp {
    pub(crate) fn chrome(&mut self, root: &mut Ui) {
        let c = self.c.clone();
        let s = c.scale;
        egui::Panel::left("navigation")
            .exact_size(s.rail)
            .frame(Frame::new().fill(self.backdrop_fill(c.rail, c.style.chrome_alpha)))
            .show(root, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(s.pad);
                for (tab, label) in PAGES {
                    if self.rail_item(ui, tab, label).clicked() {
                        self.tab = tab;
                    }
                    ui.add_space(s.gap * 2.0);
                }
                ui.add_space((ui.available_height() - rail_item_height(&c) - s.pad).max(0.0));
                if self.rail_item(ui, Tab::Settings, "Settings").clicked() && self.tab != Tab::Settings {
                    self.go_settings("updates");
                }
            });
        let title_fill = if c.color_use.header { look::blend(c.accent, c.bg, 0.18) } else { c.bg };
        egui::Panel::top("title")
            .exact_size(s.bar)
            .frame(Frame::new().fill(title_fill).inner_margin(Margin::symmetric(s.pad as i8, 0)))
            .show(root, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(egui::RichText::new("Discoverium").heading().color(c.text));
                });
            });
    }

    fn rail_item(&mut self, ui: &mut Ui, tab: Tab, label: &str) -> egui::Response {
        let c = &self.c;
        let s = c.scale;
        let active = self.tab == tab;
        let (rect, r) = ui.allocate_exact_size(vec2(s.rail, rail_item_height(c)), Sense::click());
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, label));
        let indicator = Rect::from_center_size(
            rect.center_top() + vec2(0.0, s.rail_indicator_h / 2.0),
            vec2(s.rail_indicator_w, s.rail_indicator_h),
        );
        let (base, fg) = match (c.style.key, active) {
            (_, false) => (Color32::TRANSPARENT, c.muted),
            ("material", true) => (c.selected, c.on_selected),
            ("redmond", true) => (c.text.gamma_multiply(0.07), c.accent_text),
            ("liquid", true) => (look::blend(c.accent, c.rail, 0.26), c.text),
            _ => (c.accent.gamma_multiply(0.22), c.accent_text),
        };
        let radius = match c.style.key { "material" => 255.0, "redmond" => 4.0, "liquid" => 10.0, _ => 8.0 };
        let fill = if active { base } else { look::state_fill(&r, c.text, base) };
        ui.painter().rect_filled(indicator, radius, fill);
        if active && c.style.key == "redmond" {
            look::nav_marker(ui, c, indicator);
        }
        self.icons.paint(ui, tab.key(), Rect::from_center_size(indicator.center(), egui::Vec2::splat(s.icon)), c.icon_tint(tab.key()));
        let galley = egui::WidgetText::from(look::heading(c, label).size(s.font_small).color(if active { c.text } else { c.muted }))
            .into_galley(ui, Some(egui::TextWrapMode::Extend), s.rail, egui::TextStyle::Small);
        ui.painter().galley(rect.center_top() + vec2(-galley.size().x / 2.0, s.rail_indicator_h + s.gap / 2.0), galley, fg);
        look::focus_rect(ui, &r, indicator, radius, c.focus());
        r
    }

    pub(crate) fn add_fab(&mut self, ui: &mut Ui, content: Rect) {
        let c = &self.c;
        let s = c.scale;
        let size = vec2(s.pad * 8.0, s.row);
        let rect = Rect::from_min_size(content.right_bottom() - size, size);
        let r = ui.interact(rect, ui.make_persistent_id("add-app-fab"), Sense::click());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add app"));
        let shadow = egui::Shadow { offset: [0, 2], blur: 6, spread: 0, color: Color32::from_black_alpha(60) };
        ui.painter().add(shadow.as_shape(rect, egui::CornerRadius::same(16)));
        ui.painter().rect_filled(rect, 16.0, look::state_fill(&r, c.on_container, c.container));
        let center = egui::pos2(rect.left() + s.pad + s.icon / 2.0, rect.center().y);
        self.icons.paint(ui, "add", Rect::from_center_size(center, egui::Vec2::splat(s.icon)), c.on_container);
        ui.painter().text(center + vec2(s.icon / 2.0 + s.gap, 0.0), Align2::LEFT_CENTER, "Add app",
            egui::FontId::proportional(s.font_body), c.on_container);
        look::focus_ring(ui, &r, 16.0, c.focus());
        if r.on_hover_text("Add an app from its project URL").clicked() {
            self.focus_add_url = true;
            ui.ctx().request_repaint();
        }
    }
}

fn rail_item_height(c: &look::Colors) -> f32 {
    let s = c.scale;
    s.rail_indicator_h + s.font_small + s.gap
}
