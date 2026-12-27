use super::*;
use iced::theme::palette::{Extended, Pair, Palette};
use iced::widget::{text_input as input, tooltip, Button, TextInput};

pub fn color(hex: &str) -> Color {
    let (r, g, b) = shared::parse_hex(hex).expect("validated palette colour");
    Color::from_rgb8(r, g, b)
}

pub fn theme(look: &shared::Look) -> Theme {
    let p = &look.palette;
    Theme::custom_with_fn(
        look.theme,
        Palette {
            background: color(p.bg),
            text: color(p.text),
            primary: color(&look.accent),
            success: color(&look.accent_text),
            warning: color(p.warn_text),
            danger: color(p.danger_border),
        },
        |palette| {
            let mut extended = Extended::generate(palette);
            extended.is_dark = p.dark;
            extended.background.weak = Pair {
                color: color(p.surface),
                text: color(p.text),
            };
            extended.background.strong = Pair {
                color: color(p.raised),
                text: color(p.text),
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
                text: color(look.on_accent),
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
    control_skin(s, kind, button_radius(s.look.style))
}

pub fn chip_skin(
    s: &State,
    kind: ButtonKind,
) -> impl Fn(&Theme, button_style::Status) -> button_style::Style + 'static {
    control_skin(s, kind, s.look.style.radius_chip)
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
    let width = u32::from(spec.button_border || matches!(kind, ButtonKind::Danger));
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

pub fn button<'a>(s: &State, content: impl Into<Element<'a, Message>>) -> Button<'a, Message> {
    let density = s.look.density;
    iced::widget::button(content)
        .padding(control_padding(
            s,
            [density.btn_pad_y, density.btn_pad_x],
            12.0,
        ))
        .style(button_skin(s, ButtonKind::Normal))
}

pub fn mini<'a>(s: &State, label: impl text_widget::IntoFragment<'a>) -> Button<'a, Message> {
    button(s, text(s, label).size(12)).padding(control_padding(s, [3, 8], 12.0))
}

pub fn checkbox<'a>(s: &State, checked: bool) -> iced::widget::Checkbox<'a, Message> {
    use iced::widget::checkbox::{Status, Style};
    let p = &s.look.palette;
    let (fill, hover, line, accent, muted) = (
        color(p.btn),
        color(p.btn_hover),
        color(p.muted).scale_alpha(0.85),
        color(&s.look.accent),
        color(p.muted),
    );
    iced::widget::checkbox(checked)
        .size(16)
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
        })
}

pub fn linked_text<'a>(
    s: &State,
    note: impl text_widget::IntoFragment<'a>,
    label: &'a str,
    url: String,
    size: f32,
) -> Element<'a, Message> {
    use iced::widget::{rich_text, span};
    rich_text![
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
    .into()
}

pub fn selection_box<'a>(
    s: &State,
    contents: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let surface = color(s.look.palette.surface);
    let line = color(s.look.palette.line);
    let skin = card_skin(s, 8.0);
    container(contents)
        .width(Fill)
        .padding([6, 8])
        .style(move |_| {
            skin.background(surface)
                .border(skin.border.width(1).color(line))
        })
        .into()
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
    let p = &s.look.palette;
    let density = s.look.density;
    let bg = color(p.input);
    let line = color(p.border);
    let fg = color(p.text);
    let muted = color(p.muted);
    let accent = color(&s.look.accent);
    let radius = s.look.style.radius;
    input(placeholder, value)
        .font(s.font)
        .size(density.font)
        .padding(control_padding(
            s,
            [density.btn_pad_y, density.btn_pad_x],
            12.0,
        ))
        .style(move |_, status| {
            let focused = matches!(status, input::Status::Focused { .. });
            input::Style {
                background: bg.into(),
                border: border::rounded(radius)
                    .width(1)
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
) -> iced::widget::PickList<'a, T, L, V, Message>
where
    T: ToString + PartialEq + Clone + 'a,
    L: std::borrow::Borrow<[T]> + 'a,
    V: std::borrow::Borrow<T> + 'a,
{
    use iced::widget::pick_list::{self, Status};

    let spec = s.look.style;
    iced::widget::pick_list(options, selected, on_selected)
        .font(s.font)
        .padding(control_padding(
            s,
            button_style::DEFAULT_PADDING,
            shared::NORMAL.font,
        ))
        .style(move |theme, status| {
            let mut style = pick_list::default(theme, status);
            if spec.key != "default" {
                style.border.radius = spec.radius.into();
                if let (Status::Hovered, iced::Background::Color(fill)) = (status, style.background)
                {
                    style.background = tint(fill, style.text_color, spec.hover_layer).into();
                }
            }
            style
        })
}

pub fn muted<'a>(s: &State, label: impl text_widget::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(s, label)
        .size(s.look.density.font - 1.0)
        .color(color(s.look.palette.muted))
}

pub fn panel<'a>(
    s: &State,
    body: impl Into<Element<'a, Message>>,
    warning: bool,
) -> Element<'a, Message> {
    let p = &s.look.palette;
    let bg = color(if warning { p.warn_bg } else { p.raised });
    let fg = color(if warning { p.warn_text } else { p.text });
    let line = color(p.line);
    let skin = card_skin(s, 6.0);
    container(body)
        .padding(s.look.density.cell_pad)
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
        tooltip(body, text(s, label).size(12), tooltip::Position::Bottom)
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
    container(text(s, label).size(11).color(fg))
        .padding([1, 5])
        .style(move |_| {
            container::Style::default()
                .background(bg)
                .border(border::rounded(radius).width(u32::from(warning)).color(fg))
        })
        .into()
}

pub fn text<'a>(s: &State, label: impl text_widget::IntoFragment<'a>) -> iced::widget::Text<'a> {
    iced::widget::text(label).font(s.font)
}

pub fn bold<'a>(s: &State, label: impl text_widget::IntoFragment<'a>) -> iced::widget::Text<'a> {
    let weight = match s.look.style.heading_weight {
        500 => iced::font::Weight::Medium,
        600 => iced::font::Weight::Semibold,
        _ => iced::font::Weight::Bold,
    };
    text(s, label).font(iced::Font { weight, ..s.font })
}

pub const DEFAULT_FONT: iced::Font = if cfg!(windows) {
    iced::Font::with_name("Segoe UI")
} else {
    iced::Font::DEFAULT
};

pub fn notes_font(s: &State) -> iced::Font {
    if s.look.style.key == "default" {
        iced::Font::MONOSPACE
    } else {
        s.font
    }
}

pub fn style_font(spec: shared::StyleSpec) -> iced::Font {
    use iced_graphics::text::{cosmic_text::fontdb, font_system};

    let mut fonts = font_system().write().expect("iced font system");
    let db = fonts.raw().db();
    spec.fonts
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
        (s.look.style.control_height - line_height - (padding.top + padding.bottom)).max(0.0) / 2.0;
    iced::Padding {
        top: padding.top + extra,
        bottom: padding.bottom + extra,
        ..padding
    }
}

pub fn button_radius(spec: shared::StyleSpec) -> f32 {
    // Iced clamps quad corner radii to half the shorter side.
    if spec.pill_buttons {
        f32::MAX
    } else {
        spec.radius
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
    let radius = if spec.key == "default" {
        default_radius
    } else {
        spec.radius_card
    };
    container::Style {
        border: border::rounded(radius),
        shadow: iced::Shadow {
            color: Color::BLACK.scale_alpha(if spec.shadow > 0.0 { 0.20 } else { 0.0 }),
            offset: iced::Vector::new(0.0, spec.shadow / 3.0),
            blur_radius: spec.shadow,
        },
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
    let alpha = s.look.style.chrome_alpha;
    if alpha < 1.0 {
        container::Style::default().background(color(s.look.palette.surface).scale_alpha(alpha))
    } else {
        container::Style::default()
    }
}

pub fn setting_toggle<'a>(
    s: &State,
    checked: bool,
    change: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    use iced::widget::{toggler, toggler::Status};

    if !s.look.style.switches {
        return checkbox(s, checked).on_toggle(change).into();
    }

    let accent = color(&s.look.accent);
    let on_accent = color(s.look.on_accent);
    let track = color(s.look.palette.btn);
    let outline = color(s.look.palette.muted);
    let thumb = color(s.look.palette.text);
    let hover_layer = s.look.style.hover_layer;
    toggler(checked)
        .size(20)
        .width(Length::Shrink)
        .on_toggle(change)
        .style(move |_, status| {
            let (fill, foreground) = if checked {
                (accent, on_accent)
            } else {
                (track, thumb)
            };
            let hovered = matches!(status, Status::Hovered { .. });
            toggler::Style {
                background: if hovered {
                    tint(fill, foreground, hover_layer)
                } else {
                    fill
                }
                .into(),
                foreground: foreground.into(),
                background_border_width: if checked { 0.0 } else { 1.0 },
                background_border_color: outline,
                foreground_border_width: 0.0,
                foreground_border_color: Color::TRANSPARENT,
                text_color: None,
                border_radius: None,
                padding_ratio: 0.15,
            }
        })
        .into()
}

pub fn spinner(s: &State) -> Element<'static, Message> {
    let glyphs = ["◴", "◷", "◶", "◵"];
    text(s, glyphs[s.frame % glyphs.len()])
        .color(color(&s.look.accent_text))
        .into()
}
