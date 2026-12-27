//! Colours, spacing, fonts and the small widgets every screen uses, all
//! from the core's `view::look` (the same palettes Tauri's CSS has).

use std::collections::HashMap;
use std::sync::Arc;

use discoverium_core::view::{self, Look, Scale, StyleSpec};
use eframe::egui::class::{ClassName, HasClasses};

const SMALL_FIELD: ClassName = ClassName::from_static("discoverium::small-field");
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};

/// The look as egui colours.
#[derive(Clone)]
pub struct Colors {
    pub style: StyleSpec,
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
        if self.style.key == "liquid" { 255.0 } else { self.style.radius_chip }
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
            layout.frame.corner_radius = c.control_radius().into();
            let stroke = if args.state == WidgetState::Active {
                Stroke::new(2.0, c.focus())
            } else if !c.style.button_border {
                Stroke::NONE
            } else {
                layout.frame.stroke
            };
            layout.frame = layout.frame.apply_stroke_and_expansion_without_layout_shift(stroke, 0.0);
            if c.style.hover_layer > 0.0 && matches!(args.state, WidgetState::Hovered | WidgetState::Active) {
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
        layout.frame.corner_radius = c.control_radius().into();
        let stroke = if args.state == WidgetState::Active {
            Stroke::new(2.0, c.focus())
        } else if c.style.key == "material" {
            Stroke::NONE
        } else {
            Stroke::new(1.0, c.border)
        };
        layout.frame = layout.frame.apply_stroke_and_expansion_without_layout_shift(stroke, 0.0);
        layout.min_size.y = if args.classes.has_class(&SMALL_FIELD) { c.scale.control_small } else { c.scale.control };
        layout.align2 = Some(egui::Align2::LEFT_CENTER);
        layout.text_style.color = c.text;
        edit
    }
}

pub fn nav_marker(ui: &egui::Ui, c: &Colors, rect: egui::Rect) {
    let marker = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 1.5, rect.center().y),
        egui::vec2(3.0, 16.0),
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
    v.window_fill = c.surface;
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
        v.menu_corner_radius = v.window_corner_radius;
        v.window_shadow = c.shadow();
        v.popup_shadow = c.shadow();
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
    styled(ui, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        let button = egui::Button::new(RichText::new(text).color(c.danger_text)).stroke(Stroke::new(1.0, c.danger_border));
        if c.style.key == "material" {
            let r = filled(ui, c, enabled, button.stroke(Stroke::new(1.0, c.border)), c.bg, c.danger_text);
            focus_ring(ui, &r, c.control_radius(), c.focus());
            r
        } else if c.style.hover_layer > 0.0 {
            filled(ui, c, enabled, button.stroke(Stroke::NONE), c.btn, c.danger_text)
        } else {
            ui.add_enabled(enabled, button)
        }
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

/// A rounded chip ("tag"): label plus an optional muted count.
pub fn chip(ui: &mut egui::Ui, c: &Colors, on: bool, label: &str, count: Option<usize>) -> egui::Response {
    let material = c.style.key == "material";
    let (base, fg) = if on { (c.selected, c.on_selected) } else if material {
        (Color32::TRANSPARENT, c.muted)
    } else if c.style.key == "liquid" {
        (c.text.gamma_multiply(0.09), c.muted)
    } else { (c.btn, c.text) };
    let mut job = egui::text::LayoutJob::default();
    let font = egui::FontId::proportional(c.scale.font_small);
    let mut fmt = egui::TextFormat::simple(font.clone(), fg);
    fmt.italics = label == "Untagged";
    job.append(label, 0.0, fmt);
    if let Some(n) = count {
        job.append(&n.to_string(), c.scale.gap / 2.0, egui::TextFormat::simple(font.clone(), if on { fg } else { c.muted }));
    }
    let galley = ui.painter().layout_job(job);
    // Reserve space for the selected Material check in every style.
    let check_width = c.scale.icon_small + c.scale.gap / 2.0;
    let size = egui::vec2(galley.size().x + 2.0 * c.scale.gap + check_width, c.scale.control_small);
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    let stroke = if (material && !on) || c.style.button_border {
        Stroke::new(1.0, if on { c.accent } else { c.border })
    } else { Stroke::NONE };
    let p = ui.painter();
    p.rect(rect, c.chip_radius(), state_fill(&r, c.text, base), stroke, egui::StrokeKind::Inside);
    let text_x = if on && material { rect.left() + c.scale.gap + check_width } else { rect.center().x - galley.size().x / 2.0 };
    if on && material {
        p.text(egui::pos2(rect.left() + c.scale.gap, rect.center().y), egui::Align2::LEFT_CENTER, "✓", font, fg);
    }
    p.galley(egui::pos2(text_x, rect.center().y - galley.size().y / 2.0), galley, fg);
    focus_ring(ui, &r, c.chip_radius(), c.focus());
    r
}

/// A pill ("badge"): accent, or the warning colours when `warn`.
pub fn badge(ui: &mut egui::Ui, c: &Colors, warn: bool, text: &str) -> egui::Response {
    let (fill, fg, stroke) = if warn { (c.warn_bg, c.warn_text, Stroke::new(1.0, c.warn_text)) }
        else if c.style.key == "material" { (c.container, c.on_container, Stroke::NONE) }
        else { (c.accent, c.on_accent, Stroke::NONE) };
    // Painted, so it keeps its own height in centred rows.
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(c.scale.font_small), fg);
    let size = galley.size() + egui::vec2(c.scale.pad, c.scale.gap / 4.0);
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect(rect, c.chip_radius(), fill, stroke, egui::StrokeKind::Inside);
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
    let height = s.row.max(48.0).max(galley.size().y + 2.0 * s.gap);
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let role = if c.style.switches { egui::Role::Switch } else { egui::Role::CheckBox };
    response.widget_info(|| egui::WidgetInfo::selected(role, ui.is_enabled(), *on, label));
    let center = egui::pos2(rect.right() - s.pad - track_size.x / 2.0, rect.center().y);
    let p = ui.painter();
    if c.style.switches {
        let track = egui::Rect::from_center_size(center, track_size);
        let material = c.style.key == "material";
        let liquid = c.style.key == "liquid";
        let off_border = if material { c.border } else { c.muted };
        let (fill, border, thumb) = if *on {
            (c.accent, Stroke::NONE, if liquid { Color32::WHITE } else { c.on_accent })
        } else if liquid {
            (c.switch_off, Stroke::NONE, Color32::WHITE)
        } else {
            (if material { c.switch_off } else { Color32::TRANSPARENT }, Stroke::new(1.0, off_border), off_border)
        };
        p.rect(track, s.switch_h / 2.0, fill, border, egui::StrokeKind::Inside);
        let x = (s.switch_w - s.switch_h) / 2.0;
        let center = center + egui::vec2(if *on { x } else { -x }, 0.0);
        let radius = s.switch_h * if *on || liquid { 0.32 } else { 0.23 };
        if liquid {
            p.circle_filled(center + egui::vec2(0.0, 1.0), radius + 1.0, Color32::from_black_alpha(80));
        }
        p.circle_filled(center, radius, thumb);
    } else {
        let box_rect = egui::Rect::from_center_size(center, egui::Vec2::splat(s.icon_small));
        p.rect(box_rect, 3.0, if *on { c.accent } else { c.input }, Stroke::new(1.0, c.border), egui::StrokeKind::Inside);
        if *on {
            paint_check(ui, box_rect, c.on_accent);
        }
    }
    p.galley(egui::pos2(rect.left() + s.pad, rect.center().y - galley.size().y / 2.0), galley, c.text);
    focus_ring(ui, &response, c.style.radius, c.focus());
    response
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
    let field = egui::TextEdit::singleline(value)
        .hint_text(hint).desired_width(width.max(1.0))
        .min_size(egui::vec2(0.0, height))
        .margin(egui::Margin { left: left as i8, right: s.gap as i8, top: 0, bottom: 0 })
        .align(egui::Align2::LEFT_CENTER);
    ui.add(if height == s.control_small { field.with_class(SMALL_FIELD) } else { field })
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
