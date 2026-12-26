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
    move |_, status| {
        let bg = match status {
            Status::Hovered => hover,
            Status::Pressed => pressed,
            _ => normal,
        };
        let opacity = if status == Status::Disabled { 0.5 } else { 1.0 };
        button_style::Style {
            background: Some(bg.scale_alpha(opacity).into()),
            text_color: fg.scale_alpha(opacity),
            border: border::rounded(radius)
                .width(1)
                .color(outline.scale_alpha(opacity)),
            ..button_style::Style::default()
        }
    }
}

pub fn button<'a>(s: &State, content: impl Into<Element<'a, Message>>) -> Button<'a, Message> {
    let density = s.look.density;
    iced::widget::button(content)
        .padding([density.btn_pad_y, density.btn_pad_x])
        .style(button_skin(s, ButtonKind::Normal, 6.0))
}

pub fn mini<'a>(s: &State, label: impl text::IntoFragment<'a>) -> Button<'a, Message> {
    button(s, text(label).size(12)).padding([3, 8])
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
    note: impl text::IntoFragment<'a>,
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
    .wrapping(text::Wrapping::WordOrGlyph)
    .on_link_click(Message::OpenUrl)
    .into()
}

pub fn selection_box<'a>(
    s: &State,
    contents: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let surface = color(s.look.palette.surface);
    let line = color(s.look.palette.line);
    container(contents)
        .width(Fill)
        .padding([6, 8])
        .style(move |_| {
            container::Style::default()
                .background(surface)
                .border(border::rounded(8).width(1).color(line))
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
    input(placeholder, value)
        .size(density.font)
        .padding([density.btn_pad_y, density.btn_pad_x])
        .style(move |_, status| {
            let focused = matches!(status, input::Status::Focused { .. });
            input::Style {
                background: bg.into(),
                border: border::rounded(6)
                    .width(1)
                    .color(if focused { accent } else { line }),
                icon: muted,
                placeholder: muted,
                value: fg,
                selection: accent.scale_alpha(0.35),
            }
        })
}

pub fn muted<'a>(s: &State, label: impl text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(label)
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
    container(body)
        .padding(s.look.density.cell_pad)
        .width(Fill)
        .style(move |_| {
            container::Style::default()
                .background(bg)
                .color(fg)
                .border(border::rounded(6).width(1).color(line))
        })
        .into()
}

pub fn tip<'a>(
    body: impl Into<Element<'a, Message>>,
    label: impl text::IntoFragment<'a>,
) -> Element<'a, Message> {
    let label = label.into_fragment();
    if label.is_empty() {
        body.into()
    } else {
        tooltip(body, text(label).size(12), tooltip::Position::Bottom)
            .style(container::rounded_box)
            .into()
    }
}

pub fn badge<'a>(
    s: &State,
    label: impl text::IntoFragment<'a>,
    warning: bool,
) -> Element<'a, Message> {
    let p = &s.look.palette;
    let bg = color(if warning { p.warn_bg } else { &s.look.accent });
    let fg = color(if warning {
        p.warn_text
    } else {
        s.look.on_accent
    });
    container(text(label).size(11).color(fg))
        .padding([1, 5])
        .style(move |_| {
            container::Style::default()
                .background(bg)
                .border(border::rounded(10).width(u32::from(warning)).color(fg))
        })
        .into()
}

pub fn bold<'a>(label: impl text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(label).font(iced::Font {
        weight: iced::font::Weight::Bold,
        ..FONT
    })
}

pub const FONT: iced::Font = if cfg!(windows) {
    iced::Font::with_name("Segoe UI")
} else {
    iced::Font::DEFAULT
};

pub fn spinner(s: &State) -> Element<'static, Message> {
    let glyphs = ["◴", "◷", "◶", "◵"];
    text(glyphs[s.frame % glyphs.len()])
        .color(color(&s.look.accent_text))
        .into()
}
