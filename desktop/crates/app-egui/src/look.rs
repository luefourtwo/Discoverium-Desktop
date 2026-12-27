//! Colors, spacing, fonts and the small widgets every screen uses, all
//! from the core's `view::look` (the same palettes Tauri's CSS has).

use std::collections::HashMap;
use std::sync::Arc;

use discoverium_core::view::{self, ColorUse, Look, Scale, StyleSpec};
use eframe::egui::class::{ClassName, HasClasses};

const SEARCH_FIELD: ClassName = ClassName::from_static("discoverium::search-field");
const SMALL_FIELD: ClassName = ClassName::from_static("discoverium::small-field");
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};

/// The look as egui colors.
#[derive(Clone)]
pub struct Colors {
    pub style: StyleSpec,
    pub color: &'static str,
    pub color_use: ColorUse,
    pub dark: bool,
    pub contrast: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub raised: Color32,
    pub btn: Color32,
    pub btn_hover: Color32,
    pub input: Color32,
    pub border: Color32,
    pub line: Color32,
    pub line_strong: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub heading: Color32,
    pub danger_border: Color32,
    pub danger_text: Color32,
    pub warn_bg: Color32,
    pub warn_text: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub accent_text: Color32,
    pub scale: Scale,
    pub rail: Color32,
    pub selected: Color32,
    pub on_selected: Color32,
    pub container: Color32,
    pub on_container: Color32,
    pub switch_off: Color32,
}

pub fn hex(s: &str) -> Color32 {
    let (r, g, b) = view::parse_hex(s).unwrap_or((255, 0, 255));
    Color32::from_rgb(r, g, b)
}

pub fn to_hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// `a` blended over `b` with `t` of `a`.
pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) * t + f32::from(y) * (1.0 - t)).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

impl Colors {
    pub fn of(l: &Look) -> Colors {
        let p = &l.palette;
        let mut colors = Colors {
            style: l.style,
            color: l.color,
            color_use: l.color_use,
            dark: p.dark,
            contrast: l.theme == "contrast",
            bg: hex(p.bg),
            surface: hex(p.surface),
            raised: hex(p.raised),
            btn: hex(p.btn),
            btn_hover: hex(p.btn_hover),
            input: hex(p.input),
            border: hex(p.border),
            line: hex(p.line),
            line_strong: hex(p.line_strong),
            text: hex(p.text),
            muted: hex(p.muted),
            heading: hex(p.heading),
            danger_border: hex(p.danger_border),
            danger_text: hex(p.danger_text),
            warn_bg: hex(p.warn_bg),
            warn_text: hex(p.warn_text),
            accent: hex(&l.accent),
            on_accent: hex(l.on_accent),
            accent_text: hex(&l.accent_text),
            scale: l.scale,
            rail: hex(p.surface),
            selected: hex(&l.accent),
            on_selected: hex(l.on_accent),
            container: hex(&l.accent),
            on_container: hex(l.on_accent),
            switch_off: hex(if p.dark { "#39393d" } else { "#e3e3e6" }),
        };
        if l.style.key == "liquid" && colors.line == colors.raised {
            colors.line = colors.line_strong;
        }
        if l.style.key == "material" {
            let r = &l.roles;
            colors.bg = hex(&r.surface);
            colors.surface = hex(&r.surface_low);
            colors.raised = colors.surface;
            colors.rail = hex(&r.surface_container);
            colors.selected = hex(&r.secondary_container);
            colors.on_selected = hex(&r.on_secondary_container);
            colors.container = hex(&r.primary_container);
            colors.on_container = hex(&r.on_primary_container);
            colors.btn = colors.selected;
            colors.btn_hover = colors.selected;
            colors.input = hex(&r.surface_high);
            colors.switch_off = hex(&r.surface_highest);
            colors.border = hex(&r.outline);
            colors.line = hex(&r.outline_variant);
            colors.line_strong = colors.line;
            colors.text = hex(&r.on_surface);
            colors.muted = hex(&r.on_surface_variant);
            colors.accent = hex(&r.primary);
            colors.on_accent = hex(&r.on_primary);
            colors.accent_text = colors.accent;
            colors.heading = colors.accent;
        }
        colors
    }
}

/// Load the first installed family, retaining Segoe UI and egui glyph fallbacks.
pub fn install_fonts(ctx: &egui::Context, spec: StyleSpec) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into()).join("Fonts");
    let user = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from)
        .map(|p| p.join("Microsoft/Windows/Fonts"));
    let mut add = |name: &str, file: &str| {
        if file.is_empty() {
            return None;
        }
        let bytes = user.iter().chain(std::iter::once(&dir)).find_map(|dir| {
            let path = dir.join(file);
            std::fs::read(&path).or_else(|_| std::fs::read(path.with_extension("otf"))).ok()
        })?;
        fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
        Some(name.to_owned())
    };
    let segoe = add("segoe", "segoeui.ttf");
    let symbol = add("segoe-symbol", "seguisym.ttf");
    let segoe_semibold = add("segoe-semibold", "seguisb.ttf");
    let segoe_bold = add("segoe-bold", "segoeuib.ttf");
    let (preferred, mut bold, mut heading) = spec.fonts.iter().find_map(|family| {
        let (regular, bold, medium, semibold) = match *family {
            "Roboto" => ("Roboto-Regular.ttf", "Roboto-Bold.ttf", "Roboto-Medium.ttf", ""),
            "SF Pro Text" => ("SF-Pro-Text-Regular.ttf", "SF-Pro-Text-Bold.ttf", "SF-Pro-Text-Medium.ttf", "SF-Pro-Text-Semibold.ttf"),
            "Segoe UI Variable Text" => ("SegUIVar.ttf", "", "", ""),
            "Segoe UI" => return segoe.clone().map(|face| {
                let heading = segoe_semibold.clone().or(Some(face));
                (None, segoe_bold.clone(), heading)
            }),
            _ => return None,
        };
        let face = add("preferred", regular)?;
        let bold_face = add("preferred-bold", bold);
        let heading = add("preferred-medium", medium);
        let heading = add("preferred-heading", semibold).or(heading).or_else(|| Some(face.clone()));
        Some((Some(face), bold_face, heading))
    }).unwrap_or_default();
    let mut title = if heading.as_deref() == Some("preferred-heading") { heading.clone() } else { segoe_semibold };
    let variable = preferred.as_ref().and_then(|face| fonts.font_data.get(face))
        .filter(|face| face.variation_axes().iter().any(|axis| axis.tag.into_bytes() == *b"wght"))
        .cloned();
    if let Some(variable) = variable {
        for (name, weight, slot) in [("variable-bold", 700u16, &mut bold), ("variable-heading", 600, &mut heading)] {
            let mut face = (*variable).clone();
            face.tweak.coords.push(b"wght", f32::from(weight));
            fonts.font_data.insert(name.into(), Arc::new(face));
            *slot = Some(name.into());
        }
        title = heading.clone();
    }
    let prop = fonts.families.entry(egui::FontFamily::Proportional).or_default();
    prop.splice(..0, preferred.into_iter().chain(segoe).chain(symbol));
    let fallback = prop.clone();
    fonts.families.insert(egui::FontFamily::Name("bold".into()), bold.or(segoe_bold).into_iter().chain(fallback.clone()).collect());
    fonts.families.insert(egui::FontFamily::Name("heading".into()), heading.into_iter().chain(fallback.clone()).collect());
    fonts.families.insert(egui::FontFamily::Name("page-title".into()), title.into_iter().chain(fallback).collect());
    ctx.set_fonts(fonts);
}

/// Bold text (Segoe UI Bold where there is one).
pub fn bold(t: impl Into<String>) -> RichText {
    RichText::new(t).family(egui::FontFamily::Name("bold".into()))
}

pub fn heading(_c: &Colors, text: impl Into<String>) -> RichText {
    RichText::new(text).family(egui::FontFamily::Name("heading".into()))
}

impl Colors {
    pub fn icon_tint(&self, category: &str) -> Color32 {
        match view::category_hue(category) {
            Some(hue) if self.color_use.icons => hex(&view::hue_color(hue, self.dark)),
            _ => self.muted,
        }
    }

    pub fn tag_colors(&self, tag: &str) -> (Color32, Color32) {
        if self.color_use.status {
            let hue = view::tag_hue(tag);
            return (hex(&view::hue_fill(hue, self.dark)), hex(&view::hue_color(hue, self.dark)));
        }
        (blend(self.text, self.raised, if self.style.key == "liquid" { 0.09 } else { 0.04 }), self.muted)
    }

    fn field_radius(&self, search: bool) -> f32 {
        match self.style.key {
            "material" if search => 255.0,
            "material" | "redmond" => 4.0,
            "liquid" => 6.0,
            _ => self.style.radius,
        }
    }

    pub fn card(&self, default_radius: f32) -> egui::Frame {
        let radius = match self.style.key {
            "material" | "liquid" => 12.0,
            "redmond" => 8.0,
            _ => default_radius,
        };
        let stroke = self.card_stroke();
        // Frame strokes contribute to layout, so reserve the same width in each style.
        egui::Frame::new().corner_radius(radius).stroke(stroke).shadow(self.shadow())
    }

    pub fn card_stroke(&self) -> Stroke {
        Stroke::new(1.0, if self.style.key == "redmond" { self.line } else { Color32::TRANSPARENT })
    }

    pub fn focus(&self) -> Color32 {
        if self.style.key == "redmond" { self.text } else { self.accent_text }
    }

    pub fn control_radius(&self) -> f32 {
        if self.style.pill_buttons { 255.0 } else if self.style.key == "liquid" { 6.0 } else { self.style.radius }
    }

    pub fn chip_radius(&self) -> f32 {
        match self.style.key {
            "liquid" => 255.0,
            "redmond" => 4.0,
            _ => self.style.radius_chip,
        }
    }

    fn shadow(&self) -> egui::Shadow {
        if self.style.shadow == 0.0 {
            egui::Shadow::NONE
        } else {
            egui::Shadow {
                offset: [0, 2],
                blur: self.style.shadow.round() as u8,
                spread: 0,
                color: Color32::from_black_alpha(52),
            }
        }
    }


}

fn bottom_edge(color: Color32) -> egui::Shadow {
    egui::Shadow { offset: [0, 1], blur: 0, spread: 0, color }
}

struct ButtonTheme(Colors);

impl egui::theme::StyleProvider<egui::widget_style::ButtonStyle> for ButtonTheme {
    fn style(&mut self, args: &egui::widget_style::StyleArgs<'_>) -> egui::widget_style::ButtonStyle {
        use egui::widget_style::{ButtonStyle, WidgetState};
        let mut button: ButtonStyle = egui::theme::DefaultStyle.style(args);
        let c = &self.0;
        let layout = &mut button.atom_layout;
        if !args.classes.has_class(&egui::Button::CLASS_NO_FRAME) {
            let small = args.classes.has_class(&egui::Button::CLASS_SMALL);
            layout.min_size.y = if small { c.scale.control_small } else { c.scale.control };
            let combo = args.classes.has_class(&egui::ComboBox::CLASS);
            let material_combo = combo && c.style.key == "material";
            layout.frame.corner_radius = if combo { c.field_radius(false) } else { c.control_radius() }.into();
            if material_combo {
                layout.frame.fill = Color32::TRANSPARENT;
                layout.text_style.color = c.text;
            }
            let stroke = if args.state == WidgetState::Active {
                Stroke::new(2.0, if material_combo { c.accent } else { c.focus() })
            } else if material_combo || c.style.button_border || c.style.key == "redmond" {
                Stroke::new(1.0, c.border)
            } else {
                Stroke::NONE
            };
            layout.frame = layout.frame.apply_stroke_and_expansion_without_layout_shift(stroke, 0.0);
            if c.style.key == "redmond" {
                layout.frame.shadow = bottom_edge(Color32::from_black_alpha(105));
            } else if combo && c.style.key == "liquid" {
                layout.frame.shadow = egui::Shadow {
                    offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(65),
                };
            }
            if !material_combo && c.style.hover_layer > 0.0 && matches!(args.state, WidgetState::Hovered | WidgetState::Active) {
                layout.frame.fill = blend(layout.text_style.color, layout.frame.fill, c.style.hover_layer);
            }
        }
        button
    }
}

struct TextEditTheme(Colors);

impl egui::theme::StyleProvider<egui::widget_style::TextEditStyle> for TextEditTheme {
    fn style(&mut self, args: &egui::widget_style::StyleArgs<'_>) -> egui::widget_style::TextEditStyle {
        use egui::widget_style::{TextEditStyle, WidgetState};
        let mut edit: TextEditStyle = egui::theme::DefaultStyle.style(args);
        let c = &self.0;
        let layout = &mut edit.atom_layout;
        let search = args.classes.has_class(&SEARCH_FIELD);
        let focused = args.state == WidgetState::Active;
        layout.frame.corner_radius = c.field_radius(search).into();
        layout.frame.fill = match c.style.key {
            "material" if !search => Color32::TRANSPARENT,
            _ => c.input,
        };
        let stroke = match (c.style.key, focused, search) {
            ("redmond", _, _) => Stroke::new(1.0, c.border),
            ("material", true, _) => Stroke::new(2.0, c.accent),
            (_, true, _) => Stroke::new(2.0, c.focus()),
            ("material", false, true) => Stroke::NONE,
            _ => Stroke::new(1.0, c.border),
        };
        layout.frame = layout.frame.apply_stroke_and_expansion_without_layout_shift(stroke, 0.0);
        if c.style.key == "redmond" {
            layout.frame.shadow = bottom_edge(if focused { c.accent } else { c.muted });
        }
        layout.min_size.y = if args.classes.has_class(&SMALL_FIELD) { c.scale.control_small } else { c.scale.control };
        layout.align2 = Some(egui::Align2::LEFT_CENTER);
        layout.text_style.color = c.text;
        edit
    }
}

pub fn nav_marker(ui: &egui::Ui, c: &Colors, rect: egui::Rect) {
    let width = c.scale.icon_small / 5.0;
    let marker = egui::Rect::from_center_size(
        egui::pos2(rect.left() + width / 2.0, rect.center().y),
        egui::vec2(width, c.scale.icon_small),
    );
    ui.painter().rect_filled(marker, 2.0, c.accent);
}

pub fn state_fill(r: &egui::Response, fg: Color32, base: Color32) -> Color32 {
    let opacity = if r.is_pointer_button_down_on() { 0.12 } else if r.hovered() { 0.08 } else { 0.0 };
    if base == Color32::TRANSPARENT {
        Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), (opacity * 255.0) as u8)
    } else {
        blend(fg, base, opacity)
    }
}

pub fn focus_ring(ui: &egui::Ui, r: &egui::Response, radius: f32, color: Color32) {
    focus_rect(ui, r, r.rect, radius, color);
}

pub fn focus_rect(ui: &egui::Ui, r: &egui::Response, rect: egui::Rect, radius: f32, color: Color32) {
    if r.has_focus() {
        ui.painter().rect_stroke(rect, radius, Stroke::new(2.0, color), egui::StrokeKind::Inside);
        if !ui.clip_rect().contains_rect(r.rect) {
            r.scroll_to_me(None);
        }
    }
}

/// Keep a newly focused control visible in a scrollable group.
pub fn reveal_focus(ui: &egui::Ui) {
    let focused = ui.memory(|memory| memory.focused()).and_then(|id| ui.ctx().read_response(id));
    if let Some(r) = focused.filter(|r| {
        r.gained_focus() && ui.min_rect().contains(r.rect.center()) && !ui.clip_rect().contains_rect(r.rect)
    }) {
        r.scroll_to_me(None);
    }
}

/// Set an explicit fill while allowing the button theme to tint it on hover.
pub fn filled(ui: &mut egui::Ui, c: &Colors, enabled: bool, button: egui::Button<'_>, fill: Color32, text: Color32) -> egui::Response {
    if c.style.hover_layer == 0.0 {
        return ui.add_enabled(enabled, button.fill(fill));
    }
    styled(ui, |ui| {
        let w = &mut ui.visuals_mut().widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            state.weak_bg_fill = fill;
            state.fg_stroke.color = text;
        }
        ui.add_enabled(enabled, button)
    })
}

/// Puts the look into egui's style.
pub fn apply(ctx: &egui::Context, l: &Look) {
    let c = Colors::of(l);
    let scale = l.scale;
    let mut v = if l.palette.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = c.bg;
    v.window_fill = popup_fill(&c);
    v.menu_corner_radius = popup_radius(&c).into();
    v.popup_shadow = c.shadow();
    v.window_shadow = c.shadow();
    v.window_stroke = Stroke::new(1.0, c.border);
    v.faint_bg_color = c.surface;
    v.extreme_bg_color = c.input;
    v.text_edit_bg_color = Some(c.input);
    v.hyperlink_color = c.accent_text;
    v.warn_fg_color = c.warn_text;
    v.error_fg_color = c.danger_text;
    v.weak_text_color = Some(c.muted);
    v.override_text_color = None;
    v.selection.bg_fill = c.accent;
    v.selection.stroke = Stroke::new(1.0, c.on_accent);
    let r = CornerRadius::from(c.control_radius());
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = c.surface;
    w.noninteractive.weak_bg_fill = c.surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0, c.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, c.text);
    let hover_base = if l.style.hover_layer > 0.0 { c.btn } else { c.btn_hover };
    for (s, fill) in [(&mut w.inactive, c.btn), (&mut w.hovered, hover_base), (&mut w.active, hover_base), (&mut w.open, c.btn_hover)] {
        s.bg_fill = fill;
        s.weak_bg_fill = fill;
        s.bg_stroke = Stroke::new(1.0, c.border);
        s.fg_stroke = Stroke::new(1.0, c.text);
        s.corner_radius = r;
        s.expansion = 0.0;
    }
    w.hovered.bg_stroke = Stroke::new(1.0, c.line_strong);
    if l.style.key == "material" {
        w.inactive.fg_stroke.color = c.on_selected;
        w.hovered.fg_stroke.color = c.on_selected;
        w.active.fg_stroke.color = c.on_selected;
        w.open.fg_stroke.color = c.on_selected;
    }
    if l.style.key != "default" {
        v.window_corner_radius = c.card(8.0).corner_radius;
    }
    w.active.bg_stroke = Stroke::new(2.0, c.focus());
    ctx.replace_widget_theme::<egui::widget_style::ButtonStyle>(ButtonTheme(c.clone()));
    ctx.replace_widget_theme::<egui::widget_style::TextEditStyle>(TextEditTheme(c));
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::Vec2::splat(scale.gap);
        s.spacing.button_padding = egui::vec2(scale.pad * 0.75, scale.gap / 2.0);
        s.spacing.interact_size.y = scale.control;
        s.spacing.combo_width = scale.pad * 8.0;
        s.spacing.menu_margin = egui::Margin::same((scale.gap / 2.0) as i8);
        s.spacing.icon_width = scale.icon_small;
        s.spacing.icon_width_inner = scale.icon_small / 2.0;
        s.spacing.icon_spacing = scale.gap;
        use egui::{FontFamily::Proportional, FontId, TextStyle};
        s.text_styles.insert(TextStyle::Body, FontId::new(scale.font_body, Proportional));
        s.text_styles.insert(TextStyle::Button, FontId::new(scale.font_body, Proportional));
        s.text_styles.insert(TextStyle::Small, FontId::new(scale.font_small, Proportional));
        s.text_styles.insert(TextStyle::Heading, FontId::new(scale.font_page, egui::FontFamily::Name("page-title".into())));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(scale.font_body));
    });
}

// ------------------------------------------------------------ widgets ---

/// Accent-filled button ("primary"); text black or white for contrast.
pub fn primary(ui: &mut egui::Ui, c: &Colors, enabled: bool, text: &str) -> egui::Response {
    styled(ui, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        let button = egui::Button::new(RichText::new(text).color(c.on_accent));
        let button = if c.style.key == "default" { button.stroke(Stroke::new(1.0, c.accent)) } else { button };
        filled(ui, c, enabled, button, c.accent, c.on_accent)
    })
}

pub fn danger(ui: &mut egui::Ui, c: &Colors, enabled: bool, text: &str) -> egui::Response {
    let (fill, fg) = if c.color_use.controls {
        (hex("#d13438"), Color32::WHITE)
    } else {
        (c.btn, c.danger_text)
    };
    let r = filled(ui, c, enabled, egui::Button::new(RichText::new(text).color(fg)), fill, fg);
    focus_ring(ui, &r, c.control_radius(), c.focus());
    r
}

/// A small button for a warning or dangerous action (remove a tag, ignore
/// for good): red text, or filled red with Interactive controls colored.
pub fn danger_mini(ui: &mut egui::Ui, c: &Colors, enabled: bool, text: &str) -> egui::Response {
    let (fill, fg) = if c.color_use.controls { (hex("#d13438"), Color32::WHITE) } else { (c.btn, c.danger_text) };
    styled(ui, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.add_enabled(enabled, egui::Button::new(RichText::new(text).small().color(fg)).small().fill(fill))
    })
}

pub fn button(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    styled(ui, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.add_enabled(enabled, egui::Button::new(text))
    })
}

pub fn mini(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    styled(ui, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.add_enabled(enabled, egui::Button::new(RichText::new(text).small()).small())
    })
}

/// A tab or toggle that is on: accent-filled like Tauri's `.active`.
pub fn toggle(ui: &mut egui::Ui, c: &Colors, on: bool, text: &str) -> egui::Response {
    if on {
        primary(ui, c, true, text)
    } else {
        ui.button(text)
    }
}

pub fn segmented<R>(ui: &mut egui::Ui, c: &Colors, draw: impl FnOnce(&mut egui::Ui) -> R) -> R {
    // The same margin and spacing in every style, so nothing moves when the
    // style changes; only Liquid fills the container.
    let mut frame = egui::Frame::new().inner_margin(egui::Margin::same((c.scale.gap / 4.0) as i8));
    if c.style.key == "liquid" {
        frame = frame.fill(blend(c.text, c.raised, 0.08)).corner_radius(9.0);
    }
    frame.show(ui, |ui| ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = c.scale.gap / 4.0;
        draw(ui)
    }).inner).inner
}

pub fn segment(ui: &mut egui::Ui, c: &Colors, on: bool, label: &str, count: usize, index: usize, total: usize) -> egui::Response {
    let material = c.style.key == "material";
    let (base, fg) = if on { (c.selected, c.on_selected) } else if material {
        (Color32::TRANSPARENT, c.muted)
    } else if c.style.key == "liquid" {
        (Color32::TRANSPARENT, c.muted)
    } else { (c.btn, c.text) };
    let mut job = egui::text::LayoutJob::default();
    let font = egui::FontId::proportional(c.scale.font_small);
    job.append(label, 0.0, egui::TextFormat::simple(font.clone(), fg));
    job.append(&count.to_string(), c.scale.gap / 2.0, egui::TextFormat::simple(font.clone(), if on { fg } else { c.muted }));
    let galley = ui.painter().layout_job(job);
    // Reserve space for the selected Material check in every style.
    let check_width = c.scale.icon_small + c.scale.gap / 2.0;
    let size = egui::vec2(galley.size().x + 2.0 * c.scale.gap + check_width, c.scale.control_small);
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    let stroke = if material || c.style.button_border {
        Stroke::new(1.0, if on { c.accent } else { c.border })
    } else { Stroke::NONE };
    let p = ui.painter();
    let radius = if material {
        let end = (c.scale.control_small / 2.0).round() as u8;
        let left = if index == 0 { end } else { 0 };
        let right = if index + 1 == total { end } else { 0 };
        CornerRadius { nw: left, sw: left, ne: right, se: right }
    } else if c.style.key == "liquid" {
        CornerRadius::same(6)
    } else {
        c.chip_radius().into()
    };
    p.rect(rect, radius, state_fill(&r, c.text, base), stroke, egui::StrokeKind::Inside);
    let text_x = if on && material { rect.left() + c.scale.gap + check_width } else { rect.center().x - galley.size().x / 2.0 };
    if on && material {
        p.text(egui::pos2(rect.left() + c.scale.gap, rect.center().y), egui::Align2::LEFT_CENTER, "✓", font, fg);
    }
    p.galley(egui::pos2(text_x, rect.center().y - galley.size().y / 2.0), galley, fg);
    focus_ring(ui, &r, c.chip_radius(), c.focus());
    r
}

pub fn tag_sample(ui: &mut egui::Ui, c: &Colors, tag: &str) {
    let (fill, fg) = c.tag_colors(tag);
    let galley = ui.painter().layout_no_wrap(tag.to_owned(), egui::FontId::proportional(c.scale.font_small), fg);
    let size = egui::vec2(galley.size().x + 2.0 * c.scale.gap, c.scale.control_small);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, c.chip_radius(), fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
}

#[derive(Clone, Copy)]
pub enum Badge {
    Neutral,
    Update,
    Current,
    Failed,
}

pub fn badge(ui: &mut egui::Ui, c: &Colors, kind: Badge, text: &str) -> egui::Response {
    let (fill, fg) = match (c.color_use.status, kind) {
        (true, Badge::Update) => (c.accent, c.on_accent),
        (true, Badge::Current) => (hex("#2e9d4f"), Color32::WHITE),
        (true, Badge::Failed) => (hex("#d13438"), Color32::WHITE),
        _ => (blend(c.text, c.raised, 0.12), c.muted),
    };
    // Painted, so it keeps its own height in centred rows.
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(c.scale.font_small), fg);
    let size = galley.size() + egui::vec2(c.scale.pad, c.scale.gap / 4.0);
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, c.chip_radius(), fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    r
}

/// The warning box (Update health, held, rollback).
pub fn warn_box<R>(ui: &mut egui::Ui, c: &Colors, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    c.card(8.0)
        .fill(c.warn_bg)
        .stroke(Stroke::new(1.0, c.warn_text))
        .inner_margin(egui::Margin::same(c.scale.pad as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.visuals_mut().override_text_color = Some(c.warn_text);
            add(ui)
        })
        .inner
}

/// A plain box ("form").
pub fn form_box<R>(ui: &mut egui::Ui, c: &Colors, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    c.card(8.0)
        .fill(if c.style.key == "default" { c.surface } else { c.raised })
        .stroke(if c.style.key == "default" { Stroke::new(1.0, c.line) } else { c.card_stroke() })
        .inner_margin(egui::Margin::same(c.scale.pad as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn muted(c: &Colors, t: impl Into<String>) -> RichText {
    RichText::new(t).color(c.muted)
}

pub fn small_muted(c: &Colors, t: impl Into<String>) -> RichText {
    RichText::new(t).size(c.scale.font_small).color(c.muted)
}

/// An on/off settings control. The label and track share one click target.
pub fn setting_toggle(ui: &mut egui::Ui, c: &Colors, on: &mut bool, text: &str, label: &str) -> egui::Response {
    let s = c.scale;
    let track_size = egui::vec2(s.switch_w, s.switch_h);
    let width = ui.available_width();
    let galley = ui.painter().layout(text.to_owned(), egui::FontId::proportional(s.font_body), c.text,
        (width - track_size.x - s.gap - 2.0 * s.pad).max(1.0));
    let height = s.row.max(galley.size().y + 2.0 * s.gap);
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, label));
    let center = egui::pos2(rect.right() - s.pad - track_size.x / 2.0, rect.center().y);
    paint_switch(ui, c, egui::Rect::from_center_size(center, track_size), *on);
    let p = ui.painter();
    p.galley(egui::pos2(rect.left() + s.pad, rect.center().y - galley.size().y / 2.0), galley, c.text);
    focus_ring(ui, &response, c.style.radius, c.focus());
    response
}

pub fn paint_switch(ui: &egui::Ui, c: &Colors, track: egui::Rect, on: bool) {
    let red = c.color_use.controls;
    let white = Color32::WHITE;
    let muted = if red { c.danger_text } else { c.muted };
    let (fill, edge, thumb, inset, trim) = match (c.style.key, on) {
        ("liquid", true) => {
            let green = if c.contrast { c.accent } else { hex(if c.dark { "#30d158" } else { "#34c759" }) };
            (green, Stroke::NONE, white, 2.0, 4.0)
        }
        ("liquid", false) => {
            let fill = if red { hex(if c.dark { "#ff453a" } else { "#ff3b30" }) } else { c.switch_off };
            (fill, Stroke::NONE, white, 2.0, 4.0)
        }
        ("material", true) => (c.accent, Stroke::NONE, c.on_accent, 2.0, 4.0),
        ("material", false) => {
            let (fill, edge, thumb) = match (red, c.dark) {
                (true, true) => (hex("#8c1d18"), hex("#f2b8b5"), c.danger_text),
                (true, false) => (hex("#f9dedc"), hex("#b3261e"), c.danger_text),
                _ => (c.switch_off, c.border, c.border),
            };
            (fill, Stroke::new(2.0, edge), thumb, 4.0, 12.0)
        }
        ("redmond", false) => (Color32::TRANSPARENT, Stroke::new(1.0, muted), muted, 4.0, 12.0),
        ("redmond", true) => (c.accent, Stroke::NONE, c.on_accent, 4.0, 8.0),
        (_, true) => (c.accent, Stroke::new(1.0, c.accent), c.on_accent, 3.0, 8.0),
        (_, false) => (if red { blend(c.danger_text, c.btn, 0.35) } else { c.btn },
            Stroke::new(1.0, if red { c.danger_border } else { c.border }), muted, 3.0, 8.0),
    };
    let p = ui.painter();
    p.rect(track, track.height() / 2.0, fill, edge, egui::StrokeKind::Inside);
    let radius = (track.height() - trim).max(1.0) / 2.0;
    let x = if on { track.right() - inset - radius } else { track.left() + inset + radius };
    let center = egui::pos2(x, track.center().y);
    if c.style.key == "liquid" {
        let knob = egui::Rect::from_center_size(center, egui::Vec2::splat(radius * 2.0));
        let shadow = egui::Shadow { offset: [0, 1], blur: 4, spread: 0, color: Color32::from_black_alpha(90) };
        p.add(shadow.as_shape(knob, CornerRadius::from(radius)));
    }
    p.circle_filled(center, radius, thumb);
    if c.style.key == "material" && on {
        paint_check(ui, egui::Rect::from_center_size(center, egui::Vec2::splat(radius * 1.6)), c.accent);
    }
}

const CHECKBOX_SIZE: f32 = 18.0;

pub fn checkbox(ui: &mut egui::Ui, c: &Colors, on: &mut bool, label: &str) -> egui::Response {
    selection_box(ui, c, on, label, None)
}

pub fn tag_picker(ui: &mut egui::Ui, c: &Colors, on: &mut bool, tag: &str, count: usize) -> egui::Response {
    selection_box(ui, c, on, tag, Some(count))
}

fn selection_box(ui: &mut egui::Ui, c: &Colors, on: &mut bool, label: &str, count: Option<usize>) -> egui::Response {
    let size = CHECKBOX_SIZE;
    let (fill, fg) = count.map_or((Color32::TRANSPARENT, c.text), |_| c.tag_colors(label));
    let font = egui::FontId::proportional(if count.is_some() { c.scale.font_small } else { c.scale.font_body });
    let title = count.map_or_else(|| label.to_owned(), |n| format!("{label}  {n}"));
    let galley = ui.painter().layout_no_wrap(title.clone(), font, fg);
    let pad = if count.is_some() { c.scale.gap / 2.0 } else { 0.0 };
    let width = if label.is_empty() { size } else { size + c.scale.gap + galley.size().x + 2.0 * pad };
    let height = if count.is_some() { c.scale.control_small.max(size) } else { size.max(galley.size().y) };
    let (rect, mut r) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, &title));
    let box_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + pad + size / 2.0, rect.center().y), egui::Vec2::splat(size),
    );
    let p = ui.painter();
    if count.is_some() {
        p.rect_filled(rect, c.chip_radius(), state_fill(&r, fg, fill));
    }
    paint_checkbox(ui, c, box_rect, *on);
    if !label.is_empty() {
        p.galley(egui::pos2(box_rect.right() + c.scale.gap, rect.center().y - galley.size().y / 2.0), galley, fg);
    }
    focus_rect(ui, &r, rect.expand(if label.is_empty() { 2.0 } else { 0.0 }), 4.0, c.focus());
    r
}

fn paint_checkbox(ui: &egui::Ui, c: &Colors, rect: egui::Rect, on: bool) {
    let (radius, width, off_fill) = match c.style.key {
        "material" => (2.0, 2.0, Color32::TRANSPARENT),
        "liquid" => (5.0, 0.0, c.text.gamma_multiply(0.14)),
        "redmond" => (4.0, 1.0, c.text.gamma_multiply(0.04)),
        _ => (4.0, 1.5, c.input),
    };
    let stroke = Stroke::new(width, if on { c.accent } else { c.muted });
    ui.painter().rect(rect, radius, if on { c.accent } else { off_fill }, stroke, egui::StrokeKind::Inside);
    if on {
        paint_check(ui, rect, c.on_accent);
    }
}

pub fn paint_check(ui: &egui::Ui, rect: egui::Rect, color: Color32) {
    let center = rect.center();
    let unit = rect.width() / 5.0;
    ui.painter().add(egui::Shape::line(
        vec![center + egui::vec2(-unit, 0.0), center + egui::vec2(-unit / 3.0, unit * 0.65),
            center + egui::vec2(unit, -unit * 0.75)],
        Stroke::new(2.0, color),
    ));
}

/// A single-line field sized from the shared scale.
pub fn field(ui: &mut egui::Ui, c: &Colors, value: &mut String, hint: &str, width: f32, height: f32, search_icon: bool) -> egui::Response {
    let s = c.scale;
    let left = s.gap + if search_icon { s.icon_small + s.gap } else { 0.0 };
    let width = width.min(ui.available_width());
    let field = egui::TextEdit::singleline(value)
        .hint_text(hint).desired_width(width.max(1.0))
        .min_size(egui::vec2(0.0, height))
        .margin(egui::Margin { left: left as i8, right: s.gap as i8, top: 0, bottom: 0 })
        .align(egui::Align2::LEFT_CENTER);
    let field = if search_icon { field.with_class(SEARCH_FIELD) } else { field };
    ui.add(if height == s.control_small { field.with_class(SMALL_FIELD) } else { field })
}

fn popup_fill(c: &Colors) -> Color32 {
    match c.style.key {
        "material" => c.input,
        "liquid" => blend(c.text, c.raised, 0.07),
        "redmond" => c.btn,
        _ => c.raised,
    }
}

fn popup_radius(c: &Colors) -> f32 {
    match c.style.key {
        "material" => 4.0,
        "liquid" => 12.0,
        "redmond" => 8.0,
        _ => c.style.radius,
    }
}

pub fn dropdown<'a>(c: &Colors, id: impl egui::AsIdSalt, text: impl egui::IntoAtoms<'a>) -> egui::ComboBox<'a> {
    let style = c.style.key;
    let icon = c.muted;
    let size = c.scale.icon_small;
    let fill = popup_fill(c);
    let radius = popup_radius(c);
    egui::ComboBox::from_id_salt(id).selected_text(text).truncate()
        .icon(move |ui, rect, _, _| {
            let center = rect.center();
            let x = size * if matches!(style, "redmond" | "liquid") { 0.21 } else { 0.28 };
            let y = size * 0.13;
            let points = |offset: f32, direction: f32| vec![
                center + egui::vec2(-x, offset - y * direction),
                center + egui::vec2(0.0, offset + y * direction),
                center + egui::vec2(x, offset - y * direction),
            ];
            if style == "material" {
                ui.painter().add(egui::Shape::convex_polygon(points(0.0, 1.0), icon, Stroke::NONE));
            } else {
                let stroke = Stroke::new(if style == "redmond" { 1.2 } else { 1.5 }, icon);
                let off = if style == "liquid" { y * 1.5 } else { 0.0 };
                ui.painter().add(egui::Shape::line(points(off, 1.0), stroke));
                if style == "liquid" {
                    ui.painter().add(egui::Shape::line(points(-off, -1.0), stroke));
                }
            }
        })
        .popup_style(egui::style::StyleModifier::new(move |s| {
            s.visuals.window_fill = fill;
            s.visuals.menu_corner_radius = radius.into();
        }))
}

pub fn search_icon(icons: &mut Icons, ui: &egui::Ui, c: &Colors, rect: egui::Rect) {
    let s = c.scale;
    let center = egui::pos2(rect.left() + s.gap + s.icon_small / 2.0, rect.center().y);
    icons.paint(ui, "search", egui::Rect::from_center_size(center, egui::Vec2::splat(s.icon_small)), c.muted);
}

/// A link-styled button (no frame).
pub fn link(ui: &mut egui::Ui, c: &Colors, text: &str) -> egui::Response {
    let r = ui.add(egui::Button::new(RichText::new(text).color(c.accent_text).underline()).small().frame(false));
    focus_ring(ui, &r, c.control_radius(), c.focus());
    r
}

// -------------------------------------------------------------- icons ---

/// The Settings icons (Material Icons, from the core's path data), drawn
/// once in white and tinted when painted.
#[derive(Default)]
pub struct Icons {
    tex: HashMap<&'static str, egui::TextureHandle>,
}

impl Icons {
    pub fn get(&mut self, ctx: &egui::Context, name: &'static str) -> Option<egui::TextureHandle> {
        if let Some(t) = self.tex.get(name) {
            return Some(t.clone());
        }
        let svg = view::icon_svg(name, "#ffffff");
        let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).ok()?;
        const PX: u32 = 48;
        let mut pm = resvg::tiny_skia::Pixmap::new(PX, PX)?;
        let s = PX as f32 / 24.0;
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(s, s), &mut pm.as_mut());
        let img = egui::ColorImage::from_rgba_premultiplied([PX as usize, PX as usize], pm.data());
        let t = ctx.load_texture(format!("icon-{name}"), img, egui::TextureOptions::LINEAR);
        self.tex.insert(name, t.clone());
        Some(t)
    }

    /// Paints `name` in `color` into `rect`.
    pub fn paint(&mut self, ui: &egui::Ui, name: &'static str, rect: egui::Rect, color: Color32) {
        if let Some(t) = self.get(ui.ctx(), name) {
            egui::Image::new(egui::load::SizedTexture::new(t.id(), rect.size())).tint(color).paint_at(ui, rect);
        }
    }
}

/// Runs `add` with style changes that end with it. Unlike `ui.scope`, the
/// widgets stay in `ui`'s own layout, so wrapping rows still wrap.
pub fn styled<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let saved = ui.style().clone();
    let r = add(ui);
    ui.set_style(saved);
    r
}
