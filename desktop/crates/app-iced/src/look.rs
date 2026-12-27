use super::*;
use crate::controls::Button;
use iced::theme::palette::{Extended, Pair, Palette};
use iced::widget::{text_input as input, tooltip, TextInput};

pub fn color(hex: &str) -> Color {
    let (r, g, b) = shared::parse_hex(hex).expect("validated palette color");
    Color::from_rgb8(r, g, b)
}

pub fn theme(look: &shared::Look) -> Theme {
    let p = &look.palette;
    let r = &look.roles;
    let m = look.style.key == "material";
    Theme::custom_with_fn(
        look.theme,
        Palette {
            background: color(if m { &r.surface } else { p.bg }),
            text: color(if m { &r.on_surface } else { p.text }),
            primary: color(if m { &r.primary } else { &look.accent }),
            success: color(&look.accent_text),
            warning: color(p.warn_text),
            danger: color(p.danger_border),
        },
        |palette| {
            let mut extended = Extended::generate(palette);
            extended.is_dark = p.dark;
            extended.background.weak = Pair {
                color: color(if m { &r.surface_container } else { p.surface }),
                text: palette.text,
            };
            extended.background.strong = Pair {
                color: color(if m { &r.surface_low } else { p.raised }),
                text: palette.text,
            };
            extended.secondary.base = Pair {
                color: color(p.btn),
                text: color(p.text),
            };
            extended.secondary.strong = Pair {
                color: color(p.btn_hover),
                text: color(p.text),
            };
            extended.primary.base = Pair {
                color: palette.primary,
                text: color(if m { &r.on_primary } else { look.on_accent }),
            };
            extended.primary.strong = extended.primary.base;
            extended.danger.base = Pair {
                color: color(p.btn),
                text: color(p.danger_text),
            };
            extended.danger.strong = Pair {
                color: color(p.btn_hover),
                text: color(p.danger_text),
            };
            extended
        },
    )
}

#[derive(Clone, Copy)]
pub enum ButtonKind {
    Normal,
    Primary,
    Danger,
}

pub fn button_skin(
    s: &State,
    kind: ButtonKind,
) -> impl Fn(&Theme, button_style::Status) -> button_style::Style + 'static {
    let base = control_skin(s, kind, button_radius(s.look.style));
    let r = &s.look.roles;
    let p = &s.look.palette;
    let material_skin = match kind {
        ButtonKind::Normal => paint(
            color(&r.secondary_container),
            color(&r.on_secondary_container),
            f32::MAX,
            None,
        ),
        ButtonKind::Primary => paint(color(&r.primary), color(&r.on_primary), f32::MAX, None),
        ButtonKind::Danger => paint(Color::TRANSPARENT, color(p.danger_text), f32::MAX, None),
    };
    let key = s.look.style.key;
    let danger_fill = s.look.color_use.controls;
    let danger = paint(
        if danger_fill {
            color("#d13438")
        } else {
            Color::TRANSPARENT
        },
        if danger_fill {
            Color::WHITE
        } else {
            color(p.danger_text)
        },
        button_radius(s.look.style),
        None,
    );
    let redmond_line = color(p.line_strong);
    move |theme, status| {
        let is_danger = matches!(kind, ButtonKind::Danger);
        let mut style = if is_danger {
            let danger_status = if !danger_fill && status != button_style::Status::Disabled {
                button_style::Status::Active
            } else {
                status
            };
            danger(theme, danger_status)
        } else if key == "material" {
            material_skin(theme, status)
        } else {
            base(theme, status)
        };
        if key == "liquid" {
            style.border = border::rounded(6);
        } else if key == "redmond" {
            if is_danger {
                let line = if danger_fill {
                    color("#d13438")
                } else {
                    redmond_line
                };
                style.border = border::rounded(4).width(1).color(line);
            }
            style.shadow = iced::Shadow {
                color: Color::BLACK.scale_alpha(0.3),
                offset: iced::Vector::new(0.0, 1.0),
                blur_radius: 0.0,
            };
        }
        style
    }
}

pub fn material(s: &State) -> bool {
    s.look.style.key == "material"
}

pub fn liquid(s: &State) -> bool {
    s.look.style.key == "liquid"
}

pub fn paint(
    fill: Color,
    ink: Color,
    radius: f32,
    outline: Option<Color>,
) -> impl Fn(&Theme, button_style::Status) -> button_style::Style + 'static {
    move |_, status| {
        use button_style::Status;
        let layer = match status {
            Status::Hovered => 0.08,
            Status::Pressed => 0.12,
            _ => 0.0,
        };
        let opacity = if status == Status::Disabled {
            0.38
        } else {
            1.0
        };
        let bg = if fill.a == 0.0 {
            ink.scale_alpha(layer)
        } else {
            tint(fill, ink, layer)
        };
        button_style::Style {
            background: Some(bg.scale_alpha(opacity).into()),
            text_color: ink.scale_alpha(opacity),
            border: border::rounded(radius)
                .width(u32::from(outline.is_some()))
                .color(outline.unwrap_or(Color::TRANSPARENT).scale_alpha(opacity)),
            ..Default::default()
        }
    }
}

pub fn card_fill(s: &State) -> Color {
    color(if material(s) {
        &s.look.roles.surface_low
    } else {
        s.look.palette.raised
    })
}

pub fn card<'a>(
    s: &State,
    body: impl Into<Element<'a, Message>>,
) -> container::Container<'a, Message> {
    let fill = card_fill(s);
    let skin = card_skin(s, 8.0);
    container(body)
        .width(Fill)
        .clip(true)
        .style(move |_| skin.background(fill))
}

pub fn hairline(s: &State, inset: u16) -> iced::widget::Rule<'static, Theme> {
    let color = color(if material(s) {
        &s.look.roles.outline_variant
    } else {
        s.look.palette.line
    });
    rule::horizontal(1).style(move |_| rule::Style {
        color,
        radius: 0.into(),
        fill_mode: rule::FillMode::Padded(inset),
        snap: true,
    })
}

pub fn chip_skin(
    s: &State,
    kind: ButtonKind,
) -> impl Fn(&Theme, button_style::Status) -> button_style::Style + 'static {
    let base = control_skin(s, kind, s.look.style.radius_chip);
    let r = &s.look.roles;
    let p = &s.look.palette;
    let selected = matches!(kind, ButtonKind::Primary);
    let m = material(s);
    let liquid = liquid(s);
    let skin = if m {
        if selected {
            paint(
                color(&r.secondary_container),
                color(&r.on_secondary_container),
                8.0,
                None,
            )
        } else {
            paint(
                Color::TRANSPARENT,
                color(&r.on_surface),
                8.0,
                Some(color(&r.outline)),
            )
        }
    } else if selected {
        paint(
            color(&s.look.accent),
            color(s.look.on_accent),
            f32::MAX,
            None,
        )
    } else {
        paint(
            color(p.text).scale_alpha(0.09),
            color(p.muted),
            f32::MAX,
            None,
        )
    };
    move |theme, status| {
        if m || liquid {
            skin(theme, status)
        } else {
            base(theme, status)
        }
    }
}

fn control_skin(
    s: &State,
    kind: ButtonKind,
    radius: f32,
) -> impl Fn(&Theme, button_style::Status) -> button_style::Style + 'static {
    use button_style::Status;
    let p = &s.look.palette;
    let (normal, hover, pressed, fg, outline) = match kind {
        ButtonKind::Normal => (
            color(p.btn),
            color(p.btn_hover),
            color(p.raised),
            color(p.text),
            color(p.border),
        ),
        ButtonKind::Danger => (
            color(p.btn),
            color(p.btn_hover),
            color(p.raised),
            color(p.danger_text),
            color(p.danger_border),
        ),
        ButtonKind::Primary => {
            let accent = color(&s.look.accent);
            (
                accent,
                color(&shared::mix(&s.look.accent, s.look.on_accent, 0.08)),
                color(&shared::mix(&s.look.accent, s.look.on_accent, 0.15)),
                color(s.look.on_accent),
                accent,
            )
        }
    };
    let spec = s.look.style;
    let width = u32::from(spec.button_border);
    let outline = if spec.key == "redmond" && matches!(kind, ButtonKind::Normal) {
        color(p.line_strong)
    } else {
        outline
    };
    move |_, status| {
        let bg = match status {
            Status::Hovered if spec.hover_layer > 0.0 => tint(normal, fg, spec.hover_layer),
            Status::Hovered => hover,
            Status::Pressed => pressed,
            _ => normal,
        };
        let opacity = if status == Status::Disabled { 0.5 } else { 1.0 };
        button_style::Style {
            background: Some(bg.scale_alpha(opacity).into()),
            text_color: fg.scale_alpha(opacity),
            border: border::rounded(radius)
                .width(width)
                .color(outline.scale_alpha(opacity)),
            ..button_style::Style::default()
        }
    }
}

pub fn button<'a>(s: &State, content: impl Into<Element<'a, Message>>) -> Button<'a> {
    Button::new(s, content)
        .height(s.look.scale.control)
        .padding(control_padding(
            s,
            [0.0, s.look.scale.pad - s.look.scale.gap / 4.0],
            s.look.scale.font_body,
        ))
        .style(button_skin(s, ButtonKind::Normal))
}

pub fn mini<'a>(s: &State, label: impl text_widget::IntoFragment<'a>) -> Button<'a> {
    button(
        s,
        container(text(s, label).size(s.look.scale.font_small))
            .center_y(s.look.scale.control_small),
    )
    .height(s.look.scale.control_small)
    .padding([0.0, s.look.scale.gap])
}

pub fn checkbox<'a>(s: &State, checked: bool) -> controls::Checkbox<'a> {
    use iced::widget::checkbox::{Status, Style};
    let p = &s.look.palette;
    let accent = color(&s.look.accent);
    let ink = color(s.look.on_accent);
    let muted = color(p.muted);
    let (fill, radius, stroke) = match s.look.style.key {
        "material" => (Color::TRANSPARENT, 2, 2.0),
        "liquid" => (color(p.text).scale_alpha(0.14), 5, 0.0),
        "redmond" => (color(p.text).scale_alpha(0.04), 4, 1.0),
        _ => (color(p.input), 4, 1.5),
    };
    let inner = iced::widget::checkbox(checked)
        .size(18)
        .text_size(s.look.scale.font_body)
        .spacing(s.look.scale.gap)
        .font(s.font)
        .style(move |_, status| {
            let (checked, opacity, hover) = match status {
                Status::Active { is_checked } => (is_checked, 1.0, 0.0),
                Status::Hovered { is_checked } => (is_checked, 1.0, 0.12),
                Status::Disabled { is_checked } => (is_checked, 0.5, 0.0),
            };
            Style {
                background: tint(if checked { accent } else { fill }, muted, hover)
                    .scale_alpha(opacity)
                    .into(),
                icon_color: ink.scale_alpha(opacity),
                border: border::rounded(radius)
                    .width(stroke)
                    .color(if checked { accent } else { muted }.scale_alpha(opacity)),
                text_color: None,
            }
        });
    controls::Checkbox::new(s, checked, inner)
}

pub fn linked_text<'a>(
    s: &State,
    note: impl text_widget::IntoFragment<'a>,
    label: &'a str,
    url: String,
    size: f32,
) -> Element<'a, Message> {
    use iced::widget::{rich_text, span};
    let activate = Message::OpenUrl(url.clone());
    let link = rich_text![
        span(note).color(color(s.look.palette.muted)),
        span(label)
            .color(color(&s.look.accent_text))
            .underline(true)
            .link(url),
    ]
    .size(size)
    .font(s.font)
    .wrapping(text_widget::Wrapping::WordOrGlyph)
    .on_link_click(Message::OpenUrl)
    .into();
    controls::focusable(link, controls::focus_color(s), activate)
}

pub fn selection_box<'a>(
    s: &State,
    contents: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    card(s, contents).padding(s.look.scale.gap).into()
}

pub fn divider(s: &State) -> iced::widget::Rule<'static, Theme> {
    let line = color(s.look.palette.line_strong);
    rule::horizontal(1).style(move |_| rule::Style {
        color: line,
        radius: 0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    })
}

pub fn text_input<'a>(s: &State, placeholder: &str, value: &str) -> TextInput<'a, Message> {
    scaled_input(s, placeholder, value, s.look.scale.control, false)
}

pub fn small_input<'a>(s: &State, placeholder: &str, value: &str) -> TextInput<'a, Message> {
    scaled_input(s, placeholder, value, s.look.scale.control_small, false)
}

pub fn search_input<'a>(
    s: &State,
    placeholder: &str,
    value: &str,
    small: bool,
) -> TextInput<'a, Message> {
    let scale = s.look.scale;
    let height = if small {
        scale.control_small
    } else {
        scale.control
    };
    scaled_input(s, placeholder, value, height, true).icon(input::Icon {
        font: s.font,
        code_point: '⌕',
        size: Some(iced::Pixels(scale.icon_small)),
        spacing: scale.gap,
        side: input::Side::Left,
    })
}

fn lower_edge(fill: Color, edge: Color, height: f32) -> iced::Background {
    let stop = 1.0 - 3.0 / height;
    iced::gradient::Linear::new(iced::Radians::PI)
        .add_stop(0.0, fill)
        .add_stop(stop - 0.01, fill)
        .add_stop(stop, edge)
        .add_stop(1.0, edge)
        .into()
}

fn scaled_input<'a>(
    s: &State,
    placeholder: &str,
    value: &str,
    height: f32,
    search: bool,
) -> TextInput<'a, Message> {
    let p = &s.look.palette;
    let r = &s.look.roles;
    let key = s.look.style.key;
    let bg = color(p.input);
    let fg = color(p.text);
    let muted = color(p.muted);
    let accent = color(&s.look.accent);
    let (fill, line, radius, stroke) = match (key, search) {
        ("material", true) => (color(&r.surface_high), color(&r.outline), f32::MAX, 0),
        ("material", false) => (Color::TRANSPARENT, color(&r.outline), 4.0, 1),
        ("liquid", true) => (bg, color(p.border), 8.0, 0),
        ("liquid", false) => (bg, color(p.border), 6.0, 0),
        ("redmond", _) => (bg, color(p.line_strong), 4.0, 1),
        _ => (bg, color(p.border), s.look.style.radius, 1),
    };
    input(placeholder, value)
        .font(s.font)
        .size(s.look.scale.font_body)
        .padding([
            (height - s.look.scale.font_body * 1.3) / 2.0,
            s.look.scale.gap,
        ])
        .line_height(text_widget::LineHeight::Relative(1.3))
        .style(move |_, status| {
            let focused = matches!(status, input::Status::Focused { .. });
            let ring = focused && key != "redmond";
            input::Style {
                background: if focused && key == "redmond" {
                    lower_edge(fill, accent, height)
                } else {
                    fill.into()
                },
                border: border::rounded(radius)
                    .width(if ring { 2 } else { stroke })
                    .color(if ring { accent } else { line }),
                icon: muted,
                placeholder: muted,
                value: fg,
                selection: accent.scale_alpha(0.35),
            }
        })
}

pub fn pick_list<'a, T, L, V>(
    s: &State,
    options: L,
    selected: Option<V>,
    on_selected: impl Fn(T) -> Message + 'a,
) -> Element<'a, Message>
where
    T: ToString + PartialEq + Clone + 'a,
    L: std::borrow::Borrow<[T]> + 'a,
    V: std::borrow::Borrow<T> + 'a,
{
    use iced::widget::pick_list::{self, Status};

    let choices = options.borrow();
    let current = selected
        .as_ref()
        .and_then(|value| choices.iter().position(|choice| choice == value.borrow()));
    let before = current
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| choices.get(i))
        .or_else(|| choices.last())
        .cloned()
        .map(&on_selected);
    let after = choices
        .get(current.map_or(0, |i| i + 1))
        .or_else(|| choices.first())
        .cloned()
        .map(&on_selected);
    let key = s.look.style.key;
    let p = &s.look.palette;
    let r = &s.look.roles;
    let (fill, line, radius, stroke, arrow, menu_fill) = match key {
        "material" => (
            Color::TRANSPARENT,
            color(&r.outline),
            4.0,
            1,
            "dropdown-triangle",
            color(&r.surface_high),
        ),
        "liquid" => (
            color(p.btn),
            Color::TRANSPARENT,
            6.0,
            0,
            "dropdown-double",
            color(p.raised),
        ),
        "redmond" => (
            color(p.btn),
            color(p.line_strong),
            4.0,
            1,
            "dropdown-narrow",
            color(p.raised),
        ),
        _ => (
            color(p.input),
            color(p.border),
            s.look.style.radius,
            1,
            "dropdown-chevron",
            color(p.raised),
        ),
    };
    let ink = color(p.text);
    let accent = controls::focus_color(s);
    let scale = s.look.scale;
    let mut padding = control_padding(s, [0.0, scale.gap], scale.font_body);
    padding.right += scale.icon_small + scale.gap;
    let control = iced::widget::pick_list(options, selected, on_selected)
        .font(s.font)
        .text_size(scale.font_body)
        .padding(padding)
        .handle(pick_list::Handle::None)
        .style(move |theme, status| {
            let mut style = pick_list::default(theme, status);
            let open = matches!(status, Status::Opened { .. });
            let highlighted = open || status == Status::Hovered;
            style.border = border::rounded(radius)
                .width(if open && key == "material" { 2 } else { stroke })
                .color(if open && key == "material" {
                    accent
                } else {
                    line
                });
            style.text_color = ink;
            style.background = if highlighted && fill.a == 0.0 {
                ink.scale_alpha(0.05).into()
            } else {
                tint(fill, ink, if highlighted { 0.08 } else { 0.0 }).into()
            };
            style
        })
        .menu_style(move |theme| iced::widget::overlay::menu::Style {
            background: menu_fill.into(),
            border: border::rounded(if key == "liquid" { 8.0 } else { radius })
                .width(stroke)
                .color(line),
            text_color: ink,
            selected_text_color: ink,
            selected_background: tint(menu_fill, accent, 0.22).into(),
            ..iced::widget::overlay::menu::default(theme)
        });
    let arrow = container(settings::glyph(s, arrow, p.muted, scale.icon_small as u32))
        .align_right(Fill)
        .center_y(Fill)
        .padding([0.0, scale.gap]);
    let control = iced::widget::stack![control, arrow];
    controls::step_control_with_radius(control.into(), accent, radius, before, after)
}

pub fn muted<'a>(s: &State, label: impl text_widget::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(s, label)
        .size(s.look.scale.font_small)
        .color(color(if material(s) {
            &s.look.roles.on_surface_variant
        } else {
            s.look.palette.muted
        }))
}

pub fn panel<'a>(
    s: &State,
    body: impl Into<Element<'a, Message>>,
    warning: bool,
) -> Element<'a, Message> {
    if !warning {
        return card(s, body).padding(s.look.scale.pad).into();
    }
    let p = &s.look.palette;
    let bg = color(if warning { p.warn_bg } else { p.raised });
    let fg = color(if warning { p.warn_text } else { p.text });
    let line = color(p.line);
    let skin = card_skin(s, 6.0);
    container(body)
        .padding(s.look.scale.pad)
        .width(Fill)
        .style(move |_| {
            skin.background(bg)
                .color(fg)
                .border(skin.border.width(1).color(line))
        })
        .into()
}

pub fn tip<'a>(
    s: &State,
    body: impl Into<Element<'a, Message>>,
    label: impl text_widget::IntoFragment<'a>,
) -> Element<'a, Message> {
    let label = label.into_fragment();
    if label.is_empty() {
        body.into()
    } else {
        tooltip(
            body,
            text(s, label).size(s.look.scale.font_small),
            tooltip::Position::Bottom,
        )
        .padding(s.look.scale.gap)
        .gap(s.look.scale.gap / 2.0)
        .style(box_skin(s))
        .into()
    }
}

#[derive(Clone, Copy)]
pub enum BadgeKind {
    Update,
    Current,
    Failed,
    Neutral,
}

pub fn badge<'a>(
    s: &State,
    label: impl text_widget::IntoFragment<'a>,
    warning: bool,
) -> Element<'a, Message> {
    status_badge(
        s,
        label,
        if warning {
            BadgeKind::Failed
        } else {
            BadgeKind::Neutral
        },
    )
}

fn badge_colors(s: &State, kind: BadgeKind) -> (Color, Color) {
    if s.look.color_use.status {
        match kind {
            BadgeKind::Update => return (color(&s.look.accent), color(s.look.on_accent)),
            BadgeKind::Current => return (color("#2e9d4f"), Color::WHITE),
            BadgeKind::Failed => return (color("#d13438"), Color::WHITE),
            BadgeKind::Neutral => {}
        }
    }
    (
        color(s.look.palette.text).scale_alpha(0.12),
        color(s.look.palette.muted),
    )
}

pub fn badge_skin(
    s: &State,
    kind: BadgeKind,
) -> impl Fn(&Theme, button_style::Status) -> button_style::Style + 'static {
    let (fill, ink) = badge_colors(s, kind);
    paint(fill, ink, s.look.style.radius_chip, None)
}

pub fn status_badge<'a>(
    s: &State,
    label: impl text_widget::IntoFragment<'a>,
    kind: BadgeKind,
) -> Element<'a, Message> {
    let (bg, fg) = badge_colors(s, kind);
    let radius = s.look.style.radius_chip;
    container(text(s, label).size(s.look.scale.font_small).color(fg))
        .padding([s.look.scale.gap / 8.0, s.look.scale.gap / 2.0])
        .style(move |_| {
            container::Style::default()
                .background(bg)
                .border(border::rounded(radius))
        })
        .into()
}

pub fn text<'a>(s: &State, label: impl text_widget::IntoFragment<'a>) -> iced::widget::Text<'a> {
    iced::widget::text(label)
        .font(s.font)
        .size(s.look.scale.font_body)
}

pub fn bold<'a>(s: &State, label: impl text_widget::IntoFragment<'a>) -> iced::widget::Text<'a> {
    semibold(s, label)
}

pub fn semibold<'a>(
    s: &State,
    label: impl text_widget::IntoFragment<'a>,
) -> iced::widget::Text<'a> {
    text(s, label).font(iced::Font {
        weight: iced::font::Weight::Semibold,
        ..s.font
    })
}

pub fn notes_font() -> iced::Font {
    iced::Font::MONOSPACE
}

pub fn style_font() -> iced::Font {
    use iced_graphics::text::{cosmic_text::fontdb, font_system};

    let mut fonts = font_system().write().expect("iced font system");
    let db = fonts.raw().db();
    ["Segoe UI Variable Text", "Segoe UI"]
        .iter()
        .find(|family| {
            db.query(&fontdb::Query {
                families: &[fontdb::Family::Name(family)],
                ..fontdb::Query::default()
            })
            .is_some()
        })
        .map_or(iced::Font::DEFAULT, |family| iced::Font::with_name(family))
}

pub fn control_padding(
    s: &State,
    padding: impl Into<iced::Padding>,
    text_size: f32,
) -> iced::Padding {
    let padding = padding.into();
    let line_height = text_widget::LineHeight::default()
        .to_absolute(iced::Pixels(text_size))
        .0;
    let extra =
        (s.look.scale.control - line_height - (padding.top + padding.bottom)).max(0.0) / 2.0;
    iced::Padding {
        top: padding.top + extra,
        bottom: padding.bottom + extra,
        ..padding
    }
}

pub fn button_radius(spec: shared::StyleSpec) -> f32 {
    // Iced clamps quad corner radii to half the shorter side.
    match spec.key {
        "material" => f32::MAX,
        "liquid" => 6.0,
        _ => spec.radius,
    }
}

pub fn tint(fill: Color, text: Color, alpha: f32) -> Color {
    Color {
        r: fill.r + (text.r - fill.r) * alpha,
        g: fill.g + (text.g - fill.g) * alpha,
        b: fill.b + (text.b - fill.b) * alpha,
        a: fill.a,
    }
}

pub fn flat_button_skin(
    s: &State,
) -> impl Fn(&Theme, button_style::Status) -> button_style::Style + 'static {
    let spec = s.look.style;
    let hover = color(s.look.palette.btn_hover);
    move |theme, status| {
        let mut style = button_style::text(theme, status);
        if spec.key != "default" {
            style.border.radius = button_radius(spec).into();
            if status == button_style::Status::Hovered {
                style.background = Some(tint(hover, style.text_color, spec.hover_layer).into());
            }
        }
        style
    }
}

pub fn card_skin(s: &State, default_radius: f32) -> container::Style {
    let spec = s.look.style;
    let radius = match spec.key {
        "default" => default_radius,
        "material" => 12.0,
        _ => spec.radius_card,
    };
    let stroke = if spec.key == "redmond" { 1 } else { 0 };
    container::Style {
        border: border::rounded(radius)
            .width(stroke)
            .color(color(s.look.palette.line)),
        ..container::Style::default()
    }
}

pub fn box_skin(s: &State) -> impl Fn(&Theme) -> container::Style + 'static {
    let card = card_skin(s, 4.0);
    let fill = card_fill(s);
    let ink = color(s.look.palette.text);
    let shadow = if liquid(s) {
        iced::Shadow {
            color: Color::BLACK.scale_alpha(0.3),
            offset: iced::Vector::new(0.0, 1.0),
            blur_radius: 4.0,
        }
    } else {
        card.shadow
    };
    move |_| card.background(fill).color(ink).shadow(shadow)
}

pub fn category_ink(s: &State, id: &str) -> std::borrow::Cow<'static, str> {
    if let Some(hue) = shared::category_hue(id).filter(|_| s.look.color_use.icons) {
        shared::hue_color(hue, s.look.palette.dark).into()
    } else {
        s.look.palette.muted.into()
    }
}

pub fn tag_skin(s: &State, tag: &str) -> (container::Style, Color) {
    let p = &s.look.palette;
    let (radius, stroke) = match s.look.style.key {
        "material" => (8.0, 1),
        "liquid" => (f32::MAX, 0),
        _ => (s.look.style.radius_chip, 1),
    };
    let (fill, ink, line) = if s.look.color_use.status {
        let hue = shared::tag_hue(tag);
        (
            color(&shared::hue_fill(hue, p.dark)),
            color(&shared::hue_color(hue, p.dark)),
            Color::TRANSPARENT,
        )
    } else {
        (
            color(p.text).scale_alpha(0.09),
            color(p.muted),
            color(if material(s) {
                &s.look.roles.outline
            } else {
                p.border
            }),
        )
    };
    (
        container::Style::default()
            .background(fill)
            .border(border::rounded(radius).width(stroke).color(line)),
        ink,
    )
}

pub fn tag_sample<'a>(s: &State, tag: &'a str) -> Element<'a, Message> {
    let (skin, ink) = tag_skin(s, tag);
    container(text(s, tag).size(s.look.scale.font_small).color(ink))
        .center_y(s.look.scale.control_small)
        .padding([0.0, s.look.scale.gap])
        .style(move |_| skin)
        .into()
}

pub fn header_skin(s: &State) -> container::Style {
    if s.look.color_use.header {
        let base = if material(s) {
            &s.look.roles.surface
        } else {
            s.look.palette.bg
        };
        container::Style::default().background(tint(color(base), color(&s.look.accent), 0.18))
    } else {
        container::Style::default()
    }
}

pub fn chrome_skin(s: &State) -> container::Style {
    let p = &s.look.palette;
    let fill = if material(s) {
        color(&s.look.roles.surface_container)
    } else {
        color(p.surface).scale_alpha(s.look.style.chrome_alpha)
    };
    container::Style::default().background(fill)
}

pub fn nav_indicator(s: &State, active: bool) -> (Color, &str, f32) {
    let p = &s.look.palette;
    let r = &s.look.roles;
    let radius = match s.look.style.key {
        "material" => f32::MAX,
        "redmond" => 4.0,
        "liquid" => 8.0,
        _ => s.look.style.radius,
    };
    if !active {
        return (Color::TRANSPARENT, p.muted, radius);
    }
    let (fill, ink) = match s.look.style.key {
        "material" => (
            color(&r.secondary_container),
            r.on_secondary_container.as_str(),
        ),
        "redmond" => (color(p.text).scale_alpha(0.07), s.look.accent_text.as_str()),
        "liquid" => (
            color(&s.look.accent).scale_alpha(0.22),
            s.look.accent_text.as_str(),
        ),
        _ => (color(p.btn_hover), s.look.accent_text.as_str()),
    };
    (fill, ink, radius)
}

pub fn nav_marker<'a>(s: &State, body: Element<'a, Message>, active: bool) -> Element<'a, Message> {
    let body = container(body).center(Fill);
    if s.look.style.key != "redmond" || !active {
        return body.into();
    }
    let accent = color(&s.look.accent);
    let pill = container(space::horizontal())
        .width(s.look.scale.gap * 0.375)
        .height(s.look.scale.icon_small)
        .style(move |_| {
            container::Style::default()
                .background(accent)
                .border(border::rounded(2))
        });
    iced::widget::stack![body, container(pill).width(Fill).center_y(Fill)].into()
}

pub fn chip_check(s: &State, selected: bool) -> Element<'static, Message> {
    if material(s) && selected {
        settings::glyph(
            s,
            "check",
            &s.look.roles.on_secondary_container,
            s.look.scale.icon_small as u32,
        )
    } else {
        space::horizontal()
            .width(if selected {
                s.look.scale.icon_small
            } else {
                0.0
            })
            .into()
    }
}

pub fn setting_toggle<'a>(
    s: &State,
    checked: bool,
    change: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    switch(s, checked, Some(change(!checked)))
}

pub fn switch<'a>(s: &State, checked: bool, action: Option<Message>) -> Element<'a, Message> {
    let scale = s.look.scale;
    let r = &s.look.roles;
    let p = &s.look.palette;
    let accent = color(&s.look.accent);
    let muted = color(p.muted);
    let red = s.look.color_use.controls;
    let danger = color(p.danger_text);
    let (fill, thumb, outline, stroke, inset, reduction) = match (s.look.style.key, checked) {
        ("material", true) => (
            color(&r.primary),
            color(&r.on_primary),
            color(&r.primary),
            2,
            2.0,
            4.0,
        ),
        ("material", false) => {
            let error = color(if p.dark { "#f2b8b5" } else { "#b3261e" });
            let fill = if red {
                if p.dark {
                    "#8c1d18"
                } else {
                    "#f9dedc"
                }
            } else {
                &r.surface_highest
            };
            let ink = if red { error } else { color(&r.outline) };
            (color(fill), ink, ink, 2, 5.0, 12.0)
        }
        ("liquid", true) => (
            if s.look.theme == "contrast" {
                accent
            } else {
                color(if p.dark { "#30d158" } else { "#34c759" })
            },
            Color::WHITE,
            Color::TRANSPARENT,
            0,
            2.0,
            4.0,
        ),
        ("liquid", false) => (
            color(match (red, p.dark) {
                (true, true) => "#ff453a",
                (true, false) => "#ff3b30",
                (false, true) => "#39393d",
                (false, false) => "#e3e3e6",
            }),
            Color::WHITE,
            Color::TRANSPARENT,
            0,
            2.0,
            4.0,
        ),
        (_, true) => (accent, color(s.look.on_accent), accent, 1, 4.0, 8.0),
        ("redmond", false) => {
            let ink = if red { danger } else { muted };
            (Color::TRANSPARENT, ink, ink, 1, 4.0, 10.0)
        }
        (_, false) => (
            if red {
                tint(color(p.btn), danger, 0.35)
            } else {
                color(p.btn)
            },
            if red { danger } else { muted },
            color(if red { p.danger_border } else { p.border }),
            1,
            4.0,
            8.0,
        ),
    };
    let diameter = scale.switch_h - reduction;
    let shadow = if liquid(s) {
        iced::Shadow {
            color: Color::BLACK.scale_alpha(0.35),
            offset: iced::Vector::new(0.0, 1.0),
            blur_radius: 3.0,
        }
    } else {
        iced::Shadow::default()
    };
    let mark: Element<_> = if material(s) && checked {
        settings::glyph(s, "check", &r.primary, (scale.icon_small * 0.75) as u32)
    } else {
        space::horizontal().into()
    };
    let circle = container(mark)
        .align_x(iced::Center)
        .align_y(iced::Center)
        .width(diameter)
        .height(diameter)
        .style(move |_| container::Style {
            shadow,
            ..container::Style::default()
                .background(thumb)
                .border(border::rounded(diameter / 2.0))
        });
    let thumb_position = container(circle)
        .width(Fill)
        .height(Fill)
        .padding([0.0, inset])
        .align_x(if checked { iced::Right } else { iced::Left })
        .align_y(iced::Center);
    button(s, thumb_position)
        .width(scale.switch_w)
        .height(scale.switch_h)
        .focus_radius(scale.switch_h / 2.0)
        .padding(0)
        .style(move |_, status| button_style::Style {
            background: Some(
                tint(
                    fill,
                    thumb,
                    if status == button_style::Status::Hovered {
                        0.08
                    } else {
                        0.0
                    },
                )
                .into(),
            ),
            border: border::rounded(scale.switch_h / 2.0)
                .width(stroke)
                .color(outline),
            ..Default::default()
        })
        .on_press_maybe(action)
        .into()
}

pub fn spinner(s: &State) -> Element<'static, Message> {
    let glyphs = ["◴", "◷", "◶", "◵"];
    text(s, glyphs[s.frame % glyphs.len()])
        .color(color(&s.look.accent_text))
        .into()
}
