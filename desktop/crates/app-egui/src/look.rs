//! Colours, spacing, fonts and the small widgets every screen uses, all
//! from the core's `view::look` (the same palettes Tauri's CSS has).

use std::collections::HashMap;
use std::sync::Arc;

use discoverium_core::view::{self, Look, StyleSpec};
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
    pub icon: f32,
    pub small: f32,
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
        Colors {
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
            icon: l.density.icon,
            small: 12.0,
        }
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
    let segoe_bold = add("segoe-bold", "segoeuib.ttf");
    let (preferred, mut bold, mut heading) = spec.fonts.iter().find_map(|family| {
        let (regular, bold, medium, semibold) = match *family {
            "Roboto" => ("Roboto-Regular.ttf", "Roboto-Bold.ttf", "Roboto-Medium.ttf", ""),
            "SF Pro Text" => ("SF-Pro-Text-Regular.ttf", "SF-Pro-Text-Bold.ttf", "SF-Pro-Text-Medium.ttf", "SF-Pro-Text-Semibold.ttf"),
            "Segoe UI Variable Text" => ("SegUIVar.ttf", "", "", ""),
            "Segoe UI" => return segoe.clone().map(|face| {
                let heading = match spec.heading_weight {
                    500 => Some(face),
                    600 => add("segoe-semibold", "seguisb.ttf"),
                    _ => segoe_bold.clone(),
                };
                (None, segoe_bold.clone(), heading)
            }),
            _ => return None,
        };
        let face = add("preferred", regular)?;
        let bold_face = add("preferred-bold", bold);
        let weight = match spec.heading_weight { 500 => medium, 600 => semibold, _ => bold };
        let heading = add("preferred-heading", weight)
            .or_else(|| Some(face.clone()));
        Some((Some(face), bold_face, heading))
    }).unwrap_or_default();
    let variable = preferred.as_ref().and_then(|face| fonts.font_data.get(face))
        .filter(|face| face.variation_axes().iter().any(|axis| axis.tag.into_bytes() == *b"wght"))
        .cloned();
    if let Some(variable) = variable {
        for (name, weight, slot) in [("variable-bold", 700, &mut bold), ("variable-heading", spec.heading_weight, &mut heading)] {
            let mut face = (*variable).clone();
            face.tweak.coords.push(b"wght", f32::from(weight));
            fonts.font_data.insert(name.into(), Arc::new(face));
            *slot = Some(name.into());
        }
    }
    let prop = fonts.families.entry(egui::FontFamily::Proportional).or_default();
    prop.splice(..0, preferred.into_iter().chain(segoe).chain(symbol));
    let fallback = prop.clone();
    fonts.families.insert(egui::FontFamily::Name("bold".into()), bold.or(segoe_bold).into_iter().chain(fallback.clone()).collect());
    fonts.families.insert(egui::FontFamily::Name("heading".into()), heading.into_iter().chain(fallback).collect());
    ctx.set_fonts(fonts);
}

/// Bold text (Segoe UI Bold where there is one).
pub fn bold(t: impl Into<String>) -> RichText {
    RichText::new(t).family(egui::FontFamily::Name("bold".into()))
}

pub fn heading(c: &Colors, text: impl Into<String>) -> RichText {
    if c.style.key == "default" {
        bold(text)
    } else {
        RichText::new(text).family(egui::FontFamily::Name("heading".into()))
    }
}

impl Colors {
    pub fn card(&self, default_radius: f32) -> egui::Frame {
        let radius = if self.style.key == "default" { default_radius } else { self.style.radius_card };
        egui::Frame::new().corner_radius(radius).shadow(self.shadow())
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

    pub fn chrome(&self) -> Color32 {
        self.surface.gamma_multiply(self.style.chrome_alpha)
    }
}

struct ButtonTheme(StyleSpec);

impl egui::theme::StyleProvider<egui::widget_style::ButtonStyle> for ButtonTheme {
    fn style(&mut self, args: &egui::widget_style::StyleArgs<'_>) -> egui::widget_style::ButtonStyle {
        use egui::widget_style::{ButtonStyle, WidgetState};
        let mut button: ButtonStyle = egui::theme::DefaultStyle.style(args);
        let spec = self.0;
        if spec.key != "default" {
            let layout = &mut button.atom_layout;
            layout.min_size.y = layout.min_size.y.max(spec.control_height);
            // The tessellator clamps radii to half the shorter painted side.
            layout.frame.corner_radius = if spec.pill_buttons { CornerRadius::same(u8::MAX) } else { spec.radius.into() };
            if !spec.button_border {
                layout.frame.stroke = Stroke::NONE;
            }
            if spec.hover_layer > 0.0 && matches!(args.state, WidgetState::Hovered | WidgetState::Active)
                && layout.frame.fill != Color32::TRANSPARENT
            {
                layout.frame.fill = blend(layout.text_style.color, layout.frame.fill, spec.hover_layer);
            }
        }
        button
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
    let d = l.density;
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
    let r = CornerRadius::from(l.style.radius);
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
    if l.style.key != "default" {
        v.window_corner_radius = l.style.radius_card.into();
        v.menu_corner_radius = l.style.radius_card.into();
        v.window_shadow = c.shadow();
        v.popup_shadow = c.shadow();
    }
    ctx.replace_widget_theme::<egui::widget_style::ButtonStyle>(ButtonTheme(l.style));
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(d.gap * 0.75, d.gap * 0.75);
        s.spacing.button_padding = egui::vec2(d.btn_pad_x, d.btn_pad_y);
        s.spacing.interact_size.y = (d.font + 2.0 * d.btn_pad_y).max(l.style.control_height);
        use egui::{FontFamily::Proportional, FontId, TextStyle};
        s.text_styles.insert(TextStyle::Body, FontId::new(d.font, Proportional));
        s.text_styles.insert(TextStyle::Button, FontId::new(d.font, Proportional));
        s.text_styles.insert(TextStyle::Small, FontId::new(12.0, Proportional));
        s.text_styles.insert(TextStyle::Heading, FontId::new(20.0, if l.style.key == "default" { Proportional } else { egui::FontFamily::Name("heading".into()) }));
    });
}

// ------------------------------------------------------------ widgets ---

/// Accent-filled button ("primary"); text black or white for contrast.
pub fn primary(ui: &mut egui::Ui, c: &Colors, enabled: bool, text: &str) -> egui::Response {
    styled(ui, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        filled(ui, c, enabled, egui::Button::new(RichText::new(text).color(c.on_accent)).stroke(Stroke::new(1.0, c.accent)), c.accent, c.on_accent)
    })
}

pub fn danger(ui: &mut egui::Ui, c: &Colors, enabled: bool, text: &str) -> egui::Response {
    styled(ui, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        let button = egui::Button::new(RichText::new(text).color(c.danger_text)).stroke(Stroke::new(1.0, c.danger_border));
        if c.style.hover_layer > 0.0 {
            filled(ui, c, enabled, button, c.btn, c.danger_text)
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

/// A small button ("mini" in Tauri): 12 px text, tighter padding.
pub fn mini(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    styled(ui, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.spacing_mut().button_padding = egui::vec2(8.0, 2.0);
        ui.add_enabled(enabled, egui::Button::new(RichText::new(text).size(12.0)))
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
    let mut job = egui::text::LayoutJob::default();
    let font = egui::FontId::proportional(12.0);
    let fg = if on { c.on_accent } else { c.text };
    // "Untagged" is the odd one out: italic, like Tauri.
    let mut fmt = egui::TextFormat::simple(font.clone(), fg);
    fmt.italics = label == "Untagged";
    job.append(label, 0.0, fmt);
    if let Some(n) = count {
        let muted = if on { fg.gamma_multiply(0.8) } else { c.muted };
        job.append(&n.to_string(), 4.0, egui::TextFormat::simple(egui::FontId::proportional(11.0), muted));
    }
    styled(ui, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.spacing_mut().button_padding = egui::vec2(8.0, 1.0);
        let b = egui::Button::new(job).corner_radius(c.style.radius_chip).stroke(Stroke::new(1.0, if on { c.accent } else { c.border }));
        filled(ui, c, true, b, if on { c.accent } else { c.btn }, fg)
    })
}

/// A pill ("badge"): accent, or the warning colours when `warn`.
pub fn badge(ui: &mut egui::Ui, c: &Colors, warn: bool, text: &str) -> egui::Response {
    let (fill, fg, stroke) = if warn { (c.warn_bg, c.warn_text, Stroke::new(1.0, c.warn_text)) } else { (c.accent, c.on_accent, Stroke::NONE) };
    // Painted, so it keeps its own height in centred rows.
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(11.0), fg);
    let size = galley.size() + egui::vec2(16.0, 2.0);
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect(rect, c.style.radius_chip, fill, stroke, egui::StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    r
}

/// The warning box (Update health, held, rollback).
pub fn warn_box<R>(ui: &mut egui::Ui, c: &Colors, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    c.card(8.0)
        .fill(c.warn_bg)
        .stroke(Stroke::new(1.0, c.warn_text))
        .inner_margin(egui::Margin::symmetric(10, 8))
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
        .fill(c.surface)
        .stroke(Stroke::new(1.0, c.line))
        .inner_margin(egui::Margin::same(10))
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
    RichText::new(t).size(12.0).color(c.muted)
}

/// An on/off settings control. The label and track share one click target.
pub fn setting_toggle(ui: &mut egui::Ui, c: &Colors, on: &mut bool, text: &str, label: &str) -> egui::Response {
    if !c.style.switches {
        return ui.checkbox(on, text);
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let gap = if text.is_empty() { 0.0 } else { 8.0 };
    let galley = ui.painter().layout(text.to_owned(), font, c.text, (ui.available_width() - 36.0 - gap).max(1.0));
    let size = egui::vec2(36.0 + gap + galley.size().x, c.style.control_height.max(22.0).max(galley.size().y));
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, label));
    let track = egui::Rect::from_center_size(egui::pos2(rect.left() + 18.0, rect.center().y), egui::vec2(36.0, 20.0));
    let fill = if *on { c.accent } else { c.input };
    let thumb = if *on { c.on_accent } else { c.muted };
    let fill = if response.hovered() { blend(thumb, fill, c.style.hover_layer) } else { fill };
    let outline = if response.has_focus() { c.accent_text } else { c.border };
    ui.painter().rect(track, 10.0, fill, Stroke::new(1.0, outline), egui::StrokeKind::Inside);
    let x = if *on { track.right() - 10.0 } else { track.left() + 10.0 };
    ui.painter().circle_filled(egui::pos2(x, track.center().y), 7.0, thumb);
    ui.painter().galley(egui::pos2(track.right() + gap, rect.center().y - galley.size().y / 2.0), galley, c.text);
    response
}

/// A link-styled button (no frame).
pub fn link(ui: &mut egui::Ui, c: &Colors, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(c.accent_text).underline()).frame(false))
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
