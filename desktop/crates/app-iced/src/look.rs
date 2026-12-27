use super::*;
use crate::controls::Button;
use iced::theme::palette::{Extended, Pair, Palette};
use iced::widget::{text_input as input, tooltip, TextInput};

pub fn color(hex: &str) -> Color {
    let (r, g, b) = shared::parse_hex(hex).expect("validated palette colour");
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
        ButtonKind::Danger => paint(
            Color::TRANSPARENT,
            color(p.danger_text),
            f32::MAX,
            Some(color(&r.outline)),
        ),
    };
    let key = s.look.style.key;
    move |theme, status| {
        if key == "material" {
            material_skin(theme, status)
        } else {
            let mut style = base(theme, status);
            if key == "liquid" {
                style.border = border::rounded(6);
            }
            style
        }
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
    let (fill, hover, line, accent, muted) = (
        color(p.btn),
        color(p.btn_hover),
        color(p.muted).scale_alpha(0.85),
        color(&s.look.accent),
        color(p.muted),
    );
    let inner = iced::widget::checkbox(checked)
        .size(s.look.scale.icon_small)
        .text_size(s.look.scale.font_body)
        .spacing(s.look.scale.gap)
        .font(s.font)
        .style(move |_, status| {
            let background = match status {
                Status::Disabled { is_checked: true } => muted,
                Status::Active { is_checked: true } | Status::Hovered { is_checked: true } => {
                    accent
                }
                Status::Hovered { is_checked: false } => hover,
                _ => fill,
            };
            Style {
                background: background.into(),
                icon_color: Color::WHITE,
                border: border::rounded(3).width(1).color(line),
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
    scaled_input(s, placeholder, value, s.look.scale.control)
}

pub fn small_input<'a>(s: &State, placeholder: &str, value: &str) -> TextInput<'a, Message> {
    scaled_input(s, placeholder, value, s.look.scale.control_small)
}

fn scaled_input<'a>(
    s: &State,
    placeholder: &str,
    value: &str,
    height: f32,
) -> TextInput<'a, Message> {
    let p = &s.look.palette;
    let r = &s.look.roles;
    let m = material(s);
    let liquid = liquid(s);
    let bg = color(if m { &r.surface_high } else { p.input });
    let line = color(p.border);
    let fg = color(if m { &r.on_surface } else { p.text });
    let muted = color(if m { &r.on_surface_variant } else { p.muted });
    let accent = controls::focus_color(s);
    let radius = if m {
        28.0
    } else if liquid {
        6.0
    } else {
        s.look.style.radius
    };
    input(placeholder, value)
        .font(s.font)
        .size(s.look.scale.font_body)
        .padding([
            ((height - s.look.scale.font_body * 1.3) / 2.0).max(0.0),
            s.look.scale.gap,
        ])
        .line_height(text_widget::LineHeight::Relative(1.3))
        .style(move |_, status| {
            let focused = matches!(status, input::Status::Focused { .. });
            input::Style {
                background: bg.into(),
                border: border::rounded(radius)
                    .width(if focused {
                        2
                    } else if m {
                        0
                    } else {
                        1
                    })
                    .color(if focused { accent } else { line }),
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

    let spec = s.look.style;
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
    let m = material(s);
    let liquid = liquid(s);
    let fill = color(if m {
        &s.look.roles.surface_high
    } else {
        s.look.palette.input
    });
    let ink = color(if m {
        &s.look.roles.on_surface
    } else {
        s.look.palette.text
    });
    let control = iced::widget::pick_list(options, selected, on_selected)
        .font(s.font)
        .text_size(s.look.scale.font_body)
        .padding(control_padding(
            s,
            [0.0, s.look.scale.gap],
            s.look.scale.font_body,
        ))
        .style(move |theme, status| {
            let mut style = pick_list::default(theme, status);
            style.border = border::rounded(button_radius(spec))
                .width(u32::from(!m && !liquid))
                .color(theme.extended_palette().secondary.strong.color);
            style.text_color = ink;
            let layer = if status == Status::Hovered { 0.08 } else { 0.0 };
            style.background = tint(fill, ink, layer).into();
            style
        })
        .into();
    controls::step_control(control, controls::focus_color(s), before, after)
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
        .style(box_skin(s))
        .into()
    }
}

pub fn badge<'a>(
    s: &State,
    label: impl text_widget::IntoFragment<'a>,
    warning: bool,
) -> Element<'a, Message> {
    let p = &s.look.palette;
    let bg = color(if warning { p.warn_bg } else { &s.look.accent });
    let fg = color(if warning {
        p.warn_text
    } else {
        s.look.on_accent
    });
    let radius = s.look.style.radius_chip;
    container(text(s, label).size(s.look.scale.font_small).color(fg))
        .padding([s.look.scale.gap / 8.0, s.look.scale.gap / 2.0])
        .style(move |_| {
            container::Style::default()
                .background(bg)
                .border(border::rounded(radius).width(u32::from(warning)).color(fg))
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
    let card = card_skin(s, 2.0);
    move |theme| container::Style {
        border: card.border,
        shadow: card.shadow,
        ..container::rounded_box(theme)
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
        _ => 8.0,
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
        _ => (
            color(&s.look.accent).scale_alpha(0.22),
            s.look.accent_text.as_str(),
        ),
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
        .width(3)
        .height(16)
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
    let scale = s.look.scale;
    if !s.look.style.switches {
        return container(checkbox(s, checked).on_toggle(change))
            .align_right(scale.switch_w)
            .center_y(scale.switch_h)
            .into();
    }
    let r = &s.look.roles;
    let accent = color(&s.look.accent);
    let muted = color(s.look.palette.muted);
    let (fill, thumb, outline, inset, reduction) = match (s.look.style.key, checked) {
        ("material", true) => (color(&r.primary), color(&r.on_primary), None, 3.0, 6.0),
        ("material", false) => (
            color(&r.surface_highest),
            color(&r.outline),
            Some(color(&r.outline)),
            5.0,
            12.0,
        ),
        ("liquid", true) => (accent, Color::WHITE, None, 2.0, 4.0),
        ("liquid", false) => (
            color(if s.look.palette.dark {
                "#39393d"
            } else {
                "#e3e3e6"
            }),
            Color::WHITE,
            None,
            2.0,
            4.0,
        ),
        (_, true) => (accent, color(s.look.on_accent), None, 4.0, 8.0),
        (_, false) => (Color::TRANSPARENT, muted, Some(muted), 4.0, 10.0),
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
    let circle = container(space::horizontal())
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
        .padding(0)
        .style(paint(fill, thumb, scale.switch_h / 2.0, outline))
        .on_press(change(!checked))
        .into()
}

pub fn spinner(s: &State) -> Element<'static, Message> {
    let glyphs = ["◴", "◷", "◶", "◵"];
    text(s, glyphs[s.frame % glyphs.len()])
        .color(color(&s.look.accent_text))
        .into()
}
