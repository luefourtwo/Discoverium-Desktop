//! What every front end shows the same way: themes and colors, Show
//! filters, the tag row, selection text, Settings categories and their
//! icons. One implementation, used by Slint and Tauri (Tauri
//! gets these through commands and the snapshot), so the four can't drift.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::model::App;
use crate::tags::TagFilter;

// ---------------------------------------------------------------- look ---

/// One theme's colors, as "#rrggbb".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Palette {
    pub dark: bool,
    pub bg: &'static str,
    pub surface: &'static str,
    pub raised: &'static str,
    pub btn: &'static str,
    pub btn_hover: &'static str,
    pub input: &'static str,
    pub border: &'static str,
    pub line: &'static str,
    pub line_strong: &'static str,
    pub text: &'static str,
    pub muted: &'static str,
    pub heading: &'static str,
    pub danger_border: &'static str,
    pub danger_text: &'static str,
    pub warn_bg: &'static str,
    pub warn_text: &'static str,
    /// The theme's own accent, used until the user picks one.
    pub accent: &'static str,
}

/// A theme as Settings › Appearance lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ThemeInfo {
    /// Saved as `theme` in the look settings.
    pub key: &'static str,
    pub name: &'static str,
    pub note: &'static str,
}

pub const THEMES: [ThemeInfo; 6] = [
    ThemeInfo { key: "system", name: "Follow Windows", note: "Dark or Light, as Windows is set" },
    ThemeInfo { key: "dark", name: "Dark", note: "" },
    ThemeInfo { key: "light", name: "Light", note: "" },
    ThemeInfo { key: "oled", name: "OLED black", note: "True black background" },
    ThemeInfo { key: "contrast", name: "High contrast", note: "White on black, strong outlines" },
    ThemeInfo { key: "warm", name: "Warm", note: "Brown and amber, easier at night" },
];

pub const ACCENT_PRESETS: [&str; 9] = ["#1fa19a", "#3b82f6", "#8b5cf6", "#e0457b", "#e5484d", "#f08c2e", "#d08a3c", "#3fae5a", "#ffd400"];

const DARK: Palette = Palette {
    dark: true,
    bg: "#1c1d21",
    surface: "#202227",
    raised: "#24262b",
    btn: "#2b2d33",
    btn_hover: "#34373e",
    input: "#15161a",
    border: "#3a3d45",
    line: "#2a2c31",
    line_strong: "#2e3036",
    text: "#e6e6e6",
    muted: "#8b9096",
    heading: "#9aa0a6",
    danger_border: "#8a3b3b",
    danger_text: "#f19b9b",
    warn_bg: "#3a3220",
    warn_text: "#f2d48a",
    accent: "#1fa19a",
};
const LIGHT: Palette = Palette {
    dark: false,
    bg: "#f6f7f9",
    surface: "#ffffff",
    raised: "#eef0f3",
    btn: "#ffffff",
    btn_hover: "#e6e9ee",
    input: "#ffffff",
    border: "#c3c9d2",
    line: "#e1e4e8",
    line_strong: "#d3d8df",
    text: "#1d2025",
    muted: "#5b626c",
    heading: "#4a515b",
    danger_border: "#c24848",
    danger_text: "#a82424",
    warn_bg: "#fff4d6",
    warn_text: "#6b4e00",
    accent: "#0f7f79",
};
const OLED: Palette = Palette {
    dark: true,
    bg: "#000000",
    surface: "#070707",
    raised: "#101010",
    btn: "#141414",
    btn_hover: "#222222",
    input: "#000000",
    border: "#2e2e2e",
    line: "#191919",
    line_strong: "#222222",
    text: "#e8e8e8",
    muted: "#8c8c8c",
    heading: "#9c9c9c",
    danger_border: "#8a3b3b",
    danger_text: "#f19b9b",
    warn_bg: "#2a2410",
    warn_text: "#f2d48a",
    accent: "#1fa19a",
};
const CONTRAST: Palette = Palette {
    dark: true,
    bg: "#000000",
    surface: "#000000",
    raised: "#1c1c1c",
    btn: "#000000",
    btn_hover: "#333333",
    input: "#000000",
    border: "#ffffff",
    line: "#8a8a8a",
    line_strong: "#ffffff",
    text: "#ffffff",
    muted: "#d6d6d6",
    heading: "#ffffff",
    danger_border: "#ff6b6b",
    danger_text: "#ff9a9a",
    warn_bg: "#000000",
    warn_text: "#ffd400",
    accent: "#ffd400",
};
const WARM: Palette = Palette {
    dark: true,
    bg: "#221d18",
    surface: "#28221c",
    raised: "#2f2821",
    btn: "#352d25",
    btn_hover: "#40362c",
    input: "#1a1612",
    border: "#4d4236",
    line: "#352d25",
    line_strong: "#3d342b",
    text: "#efe4d6",
    muted: "#a8998a",
    heading: "#b9a995",
    danger_border: "#9a4a3a",
    danger_text: "#f0a08a",
    warn_bg: "#3d2f1c",
    warn_text: "#f3cf93",
    accent: "#d08a3c",
};

/// The theme actually shown: "system" (or none) follows Windows.
pub fn resolve_theme(theme: Option<&str>, windows_dark: bool) -> &'static str {
    match theme.unwrap_or("system") {
        "dark" => "dark",
        "light" => "light",
        "oled" => "oled",
        "contrast" => "contrast",
        "warm" => "warm",
        _ if windows_dark => "dark",
        _ => "light",
    }
}

pub fn palette(resolved: &str) -> &'static Palette {
    match resolved {
        "light" => &LIGHT,
        "oled" => &OLED,
        "contrast" => &CONTRAST,
        "warm" => &WARM,
        _ => &DARK,
    }
}

/// Everything a front end needs to paint, from the saved look settings.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Look {
    /// The resolved theme key ("dark", "light", …).
    pub theme: &'static str,
    pub palette: Palette,
    pub accent: String,
    /// Black or white, whichever reads better on the accent.
    pub on_accent: &'static str,
    /// Accent for text on the background (darkened on Light).
    pub accent_text: String,
    pub compact: bool,
    pub density: Density,
    /// Shapes, colors' use and translucency: Default, Material, Liquid or Redmond.
    pub style: StyleSpec,
    /// Sizes: the same for every style (Compact has its own).
    pub scale: Scale,
    /// Color mode: "minimal", "vibrant" or "custom".
    pub color: &'static str,
    /// Which elements use color (all off under High contrast).
    pub color_use: ColorUse,
    /// Material 3 color roles (from the accent under Material).
    pub roles: Roles,
}

/// Spacing in logical pixels, normal or compact.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Density {
    pub gap: f32,
    pub btn_pad_x: f32,
    pub btn_pad_y: f32,
    pub cell_pad: f32,
    pub main_pad_x: f32,
    pub main_pad_y: f32,
    pub font: f32,
    pub icon: f32,
}

pub const NORMAL: Density = Density { gap: 8.0, btn_pad_x: 12.0, btn_pad_y: 6.0, cell_pad: 8.0, main_pad_x: 16.0, main_pad_y: 12.0, font: 14.0, icon: 32.0 };
pub const COMPACT: Density = Density { gap: 5.0, btn_pad_x: 8.0, btn_pad_y: 3.0, cell_pad: 5.0, main_pad_x: 10.0, main_pad_y: 8.0, font: 13.0, icon: 24.0 };

pub fn look(ui: &BTreeMap<String, serde_json::Value>, windows_dark: bool) -> Look {
    look_env(ui, windows_dark, true)
}

/// As [`look`], with Windows' "Transparency effects" setting: when it is
/// off, translucent styles use solid fills.
pub fn look_env(ui: &BTreeMap<String, serde_json::Value>, windows_dark: bool, transparency: bool) -> Look {
    let theme = resolve_theme(ui.get("theme").and_then(|v| v.as_str()), windows_dark);
    let style_key = style_key(ui);
    let saved_accent = ui
        .get("accent")
        .and_then(|v| v.as_str())
        .filter(|a| parse_hex(a).is_some())
        .map(str::to_lowercase);
    let base = palette(theme);
    let accent = saved_accent.clone().unwrap_or_else(|| style_accent(style_key, theme).unwrap_or(base.accent).to_string());
    let palette = styled_palette(base, theme, style_key, &accent);
    let material = style_key == "material" && (theme == "dark" || theme == "light");
    // Material: the accent is the source color; buttons use its primary tone.
    let accent = if material { palette.accent.to_string() } else { accent };
    let compact = ui.get("compact").and_then(|v| v.as_bool()).unwrap_or(false);
    let accent_text = if !palette.dark { mix(&accent, "#000000", 0.30) } else { accent.clone() };
    let mut style = style_spec(style_key);
    // High contrast and "Transparency effects" off: no see-through parts.
    if theme == "contrast" || !transparency {
        style.chrome_alpha = 1.0;
        style.backdrop = "none";
    }
    let density = style_density(style_key, compact);
    let scale = if compact { SCALE_COMPACT } else { SCALE };
    let color_use = if theme == "contrast" { ColorUse::default() } else { color_use(ui) };
    let color = color_mode(ui);
    let roles = if material { m3_scheme(saved_accent.as_deref().unwrap_or(&accent), palette.dark) } else { roles_from(&palette, &accent, on_accent(&accent)) };
    let on = if material { intern(roles.on_primary.clone()) } else { on_accent(&accent) };
    let accent_text = if material { roles.primary.clone() } else { accent_text };
    Look { theme, on_accent: on, accent_text, palette, accent, compact, density, style, scale, color, color_use, roles }
}

// --------------------------------------------------------------- style ---

/// A style as Settings › Appearance lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct StyleInfo {
    /// Saved as `style` in the look settings.
    pub key: &'static str,
    pub name: &'static str,
    pub note: &'static str,
}

pub const STYLES: [StyleInfo; 4] = [
    StyleInfo { key: "default", name: "Default", note: "Discoverium's own look" },
    StyleInfo { key: "material", name: "Material", note: "Tonal colors from the accent, pill buttons, rounded cards" },
    StyleInfo { key: "liquid", name: "Liquid", note: "Translucent sidebar, grouped rounded sections, soft grays" },
    StyleInfo { key: "redmond", name: "Redmond", note: "Windows 10 and 11: Mica where available, square-ish controls" },
];

/// Settings › Appearance › Color: how much color the look uses, with any
/// style and theme. Sizes are the same in all three.
pub const COLORS: [StyleInfo; 3] = [
    StyleInfo { key: "minimal", name: "Minimal", note: "No extra color: gray icons, quiet badges and tags" },
    StyleInfo { key: "vibrant", name: "Vibrant", note: "Color on every element below" },
    StyleInfo { key: "custom", name: "Custom", note: "Choose each element below" },
];
pub const COLOR_HEADING: &str = "Color";
pub const COLOR_USE_HEADING: &str = "Use color on";
pub const PREVIEW_HEADING: &str = "Preview";

/// The elements that can use color, as (saved key, name, note). Saved
/// only under Custom; Minimal is all off and Vibrant all on.
pub const COLOR_ELEMENTS: [(&str, &str, &str); 4] = [
    ("color_controls", "Interactive controls",
        "Red background on switches that are off, filled red buttons for warning and dangerous actions, colored checkboxes, fields and selections"),
    ("color_icons", "Icons", "A color per category in the rail and the Settings sidebar"),
    ("color_status", "Status badges and tags", "Filled update, up to date and failed badges; a color for each tag"),
    ("color_header", "Title bar", "The accent color behind the title bar"),
];

/// Which elements use color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct ColorUse {
    pub controls: bool,
    pub icons: bool,
    pub status: bool,
    pub header: bool,
}

impl ColorUse {
    const ALL: ColorUse = ColorUse { controls: true, icons: true, status: true, header: true };
    /// Whether the element saved under `key` uses color.
    pub fn get(&self, key: &str) -> bool {
        match key {
            "color_controls" => self.controls,
            "color_icons" => self.icons,
            "color_status" => self.status,
            "color_header" => self.header,
            _ => false,
        }
    }
}

/// The saved color mode: "minimal", "vibrant" or "custom".
pub fn color_mode(ui: &BTreeMap<String, serde_json::Value>) -> &'static str {
    match ui.get("color").and_then(|v| v.as_str()) {
        Some("vibrant") => "vibrant",
        Some("custom") => "custom",
        _ => "minimal",
    }
}

/// Which elements use color under the saved mode.
pub fn color_use(ui: &BTreeMap<String, serde_json::Value>) -> ColorUse {
    match color_mode(ui) {
        "vibrant" => ColorUse::ALL,
        "custom" => {
            let on = |k: &str| ui.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
            ColorUse { controls: on("color_controls"), icons: on("color_icons"), status: on("color_status"), header: on("color_header") }
        }
        _ => ColorUse::default(),
    }
}

/// The look settings to save when a color card is picked. Custom starts
/// from what the current mode shows, so nothing changes until a switch is.
pub fn color_choose(ui: &BTreeMap<String, serde_json::Value>, mode: &str) -> BTreeMap<String, serde_json::Value> {
    let now = color_use(ui);
    let mut m = BTreeMap::new();
    for (k, _, _) in COLOR_ELEMENTS {
        let v = if mode == "custom" && now.get(k) { serde_json::Value::Bool(true) } else { serde_json::Value::Null };
        m.insert(k.to_string(), v);
    }
    let v = match mode {
        "vibrant" | "custom" => serde_json::Value::from(mode),
        _ => serde_json::Value::Null,
    };
    m.insert("color".into(), v);
    m
}

/// Moves the first builds' British keys (colour, colour_switch_off, ...)
/// to the color keys. True when anything changed.
pub fn migrate_color(ui: &mut BTreeMap<String, serde_json::Value>) -> bool {
    const OLD: [&str; 7] = ["colour", "colour_switch_off", "colour_icons", "colour_badges", "colour_tags", "colour_danger", "colour_header"];
    if !OLD.iter().any(|k| ui.contains_key(*k)) {
        return false;
    }
    let all = ui.get("colour").and_then(|v| v.as_str()) == Some("vibrant");
    let on = |k: &str| ui.get(k).and_then(|v| v.as_bool());
    let get = |k: &str| on(k).unwrap_or(all);
    let used = ColorUse {
        controls: get("colour_switch_off") || get("colour_danger"),
        icons: get("colour_icons"),
        status: get("colour_badges") || get("colour_tags"),
        header: get("colour_header"),
    };
    for k in OLD {
        ui.remove(k);
    }
    let mode = if used == ColorUse::ALL { "vibrant" } else if used == ColorUse::default() { "minimal" } else { "custom" };
    if !ui.contains_key("color") {
        if mode == "custom" {
            for (k, _, _) in COLOR_ELEMENTS {
                if used.get(k) {
                    ui.insert(k.into(), serde_json::Value::Bool(true));
                }
            }
        }
        if mode != "minimal" {
            ui.insert("color".into(), serde_json::Value::from(mode));
        }
    }
    true
}

/// Hue (degrees) of a navigation or Settings category under Vibrant.
pub fn category_hue(id: &str) -> Option<f64> {
    Some(match id {
        "apps" => 210.0,
        "search" => 265.0,
        "installed" => 150.0,
        "settings" => 0.0,
        "updates" => 200.0,
        "health" => 35.0,
        "sources" => 285.0,
        "appearance" => 330.0,
        "about" => 180.0,
        "misc" => 95.0,
        _ => return None,
    })
}

/// A stable hue for a tag (FNV-1a of the lower-cased name), so a tag has
/// the same color in every front end and every session.
pub fn tag_hue(tag: &str) -> f64 {
    let mut h: u32 = 0x811c_9dc5;
    for b in tag.to_lowercase().bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    f64::from(h % 360)
}

/// A readable color of `hue` for icons and tag text on this theme.
pub fn hue_color(hue: f64, dark: bool) -> String {
    if dark { tone(hue, 45.0, 75.0) } else { tone(hue, 55.0, 45.0) }
}

/// A soft fill of `hue` behind a tag chip.
pub fn hue_fill(hue: f64, dark: bool) -> String {
    if dark { tone(hue, 20.0, 28.0) } else { tone(hue, 18.0, 92.0) }
}

/// Sizes in logical pixels. Every style uses the same ones, so switching
/// style changes colors, shapes and materials but never text, icon or
/// control sizes; Compact has a smaller set of its own.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Scale {
    /// Small text: notes, chips, column labels.
    pub font_small: f32,
    pub font_body: f32,
    /// Row titles and section headings.
    pub font_title: f32,
    /// Page titles.
    pub font_page: f32,
    pub icon_small: f32,
    pub icon: f32,
    pub icon_large: f32,
    /// Buttons and text fields.
    pub control: f32,
    /// Small buttons and chips.
    pub control_small: f32,
    /// A list row (app, program, setting).
    pub row: f32,
    pub gap: f32,
    /// Padding inside cards and sections.
    pub pad: f32,
    /// Space between sections.
    pub section_gap: f32,
    /// Navigation rail width and its item indicator.
    pub rail: f32,
    pub rail_indicator_w: f32,
    pub rail_indicator_h: f32,
    /// Top bar height.
    pub bar: f32,
    /// Settings sidebar width (expanded / icons only) and item height.
    pub pane: f32,
    pub pane_collapsed: f32,
    pub pane_item: f32,
    /// Switch track.
    pub switch_w: f32,
    pub switch_h: f32,
    /// Accent color swatch diameter.
    pub swatch: f32,
}

pub const SCALE: Scale = Scale {
    font_small: 12.0, font_body: 14.0, font_title: 16.0, font_page: 20.0,
    icon_small: 16.0, icon: 20.0, icon_large: 24.0,
    control: 36.0, control_small: 28.0, row: 56.0,
    gap: 8.0, pad: 16.0, section_gap: 24.0,
    rail: 80.0, rail_indicator_w: 56.0, rail_indicator_h: 32.0, bar: 56.0,
    pane: 240.0, pane_collapsed: 56.0, pane_item: 36.0,
    switch_w: 40.0, switch_h: 22.0, swatch: 28.0,
};
pub const SCALE_COMPACT: Scale = Scale {
    font_small: 11.0, font_body: 13.0, font_title: 14.0, font_page: 17.0,
    icon_small: 14.0, icon: 18.0, icon_large: 20.0,
    control: 30.0, control_small: 24.0, row: 44.0,
    gap: 6.0, pad: 12.0, section_gap: 16.0,
    rail: 68.0, rail_indicator_w: 48.0, rail_indicator_h: 28.0, bar: 46.0,
    pane: 210.0, pane_collapsed: 50.0, pane_item: 30.0,
    switch_w: 36.0, switch_h: 20.0, swatch: 24.0,
};

pub const STYLE_HEADING: &str = "Style";
pub const STYLE_NOTE: &str = "Works with every theme and accent color. Translucency follows Windows' Transparency effects setting.";

/// Shapes, type and effects of a style, in logical pixels. Each front end
/// uses what its toolkit can draw (see docs/frontend-parity.md).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct StyleSpec {
    pub key: &'static str,
    /// Font families in order of preference: the first one installed wins.
    pub fonts: &'static [&'static str],
    /// Buttons and text fields.
    pub radius: f32,
    /// Panels, cards and boxes.
    pub radius_card: f32,
    /// Tag and filter chips.
    pub radius_chip: f32,
    /// Buttons fully rounded (radius = half the height).
    pub pill_buttons: bool,
    /// Ordinary buttons drawn with an outline (else a filled, tonal fill).
    pub button_border: bool,
    /// Smallest height of a button or text field.
    pub control_height: f32,
    /// On/off settings as switches. True in every style: a control's type
    /// never depends on the style (selection stays checkboxes everywhere).
    pub switches: bool,
    /// Settings categories drawn as rounded pills with a tonal fill.
    pub nav_pill: bool,
    pub heading_weight: u16,
    /// Blur radius of the shadow under cards and panels (0 = none).
    pub shadow: f32,
    /// Opacity of the toolbar and Settings sidebar (1 = solid).
    pub chrome_alpha: f32,
    /// What shows through the translucent parts: "none"; "glass" (the
    /// Windows backdrop: Mica on Windows 11, blur on Windows 10); or "mica"
    /// (Mica on Windows 11 only, solid elsewhere).
    pub backdrop: &'static str,
    /// Opacity of the hover tint over a control (Material's state layer).
    pub hover_layer: f32,
}

/// One font for every style: text is the same width in all of them, so
/// nothing moves when the style changes (Windows 11's font, else Windows 10's).
const FONTS: &[&str] = &["Segoe UI Variable Text", "Segoe UI"];

const STYLE_DEFAULT: StyleSpec = StyleSpec {
    key: "default",
    fonts: FONTS,
    radius: 6.0,
    radius_card: 8.0,
    radius_chip: 10.0,
    pill_buttons: false,
    button_border: true,
    control_height: 0.0,
    switches: true,
    nav_pill: false,
    heading_weight: 600,
    shadow: 0.0,
    chrome_alpha: 1.0,
    backdrop: "none",
    hover_layer: 0.0,
};
const STYLE_MATERIAL: StyleSpec = StyleSpec {
    key: "material",
    fonts: FONTS,
    radius: 20.0,
    radius_card: 16.0,
    radius_chip: 8.0,
    pill_buttons: true,
    button_border: false,
    control_height: 0.0,
    switches: true,
    nav_pill: true,
    heading_weight: 600,
    shadow: 3.0,
    chrome_alpha: 1.0,
    backdrop: "none",
    hover_layer: 0.08,
};
const STYLE_REDMOND: StyleSpec = StyleSpec {
    key: "redmond",
    fonts: FONTS,
    radius: 4.0,
    radius_card: 8.0,
    radius_chip: 4.0,
    pill_buttons: false,
    button_border: true,
    control_height: 0.0,
    switches: true,
    nav_pill: false,
    heading_weight: 600,
    shadow: 0.0,
    chrome_alpha: 1.0,
    backdrop: "mica",
    hover_layer: 0.0,
};
const STYLE_LIQUID: StyleSpec = StyleSpec {
    key: "liquid",
    fonts: FONTS,
    radius: 7.0,
    radius_card: 12.0,
    radius_chip: 12.0,
    pill_buttons: false,
    button_border: false,
    control_height: 0.0,
    switches: true,
    nav_pill: false,
    heading_weight: 600,
    shadow: 8.0,
    chrome_alpha: 0.72,
    backdrop: "glass",
    hover_layer: 0.0,
};

/// The saved style, or "default".
pub fn style_key(ui: &BTreeMap<String, serde_json::Value>) -> &'static str {
    match ui.get("style").and_then(|v| v.as_str()) {
        Some("material") => "material",
        // "macos" was Liquid's first name.
        Some("liquid") | Some("macos") => "liquid",
        Some("redmond") => "redmond",
        _ => "default",
    }
}

/// Saved look settings under today's names (an older style key is
/// renamed); true when something changed and should be saved.
pub fn migrate_style(ui: &mut BTreeMap<String, serde_json::Value>) -> bool {
    if ui.get("style").and_then(|v| v.as_str()) == Some("macos") {
        ui.insert("style".into(), serde_json::Value::from("liquid"));
        return true;
    }
    false
}

pub fn style_spec(key: &str) -> StyleSpec {
    match key {
        "material" => STYLE_MATERIAL,
        "liquid" => STYLE_LIQUID,
        "redmond" => STYLE_REDMOND,
        _ => STYLE_DEFAULT,
    }
}

/// Spacing: the same for every style (only Compact changes it).
pub fn style_density(_key: &str, compact: bool) -> Density {
    if compact { COMPACT } else { NORMAL }
}

/// The style's own accent, used while none is saved (Dark and Light only).
fn style_accent(style: &str, theme: &str) -> Option<&'static str> {
    match (style, theme) {
        ("material", "light") => Some("#6750a4"),
        ("material", "dark") => Some("#d0bcff"),
        ("liquid", "light") => Some("#007aff"),
        ("liquid", "dark") => Some("#0a84ff"),
        ("redmond", "light") => Some("#005fb8"),
        ("redmond", "dark") => Some("#60cdff"),
        _ => None,
    }
}

// Windows 11's own colors (WinUI 3): solid background, cards one step up
// with a hairline stroke.
const WIN_DARK: Palette = Palette {
    dark: true,
    bg: "#202020",
    surface: "#272727",
    raised: "#2b2b2b",
    btn: "#2d2d2d",
    btn_hover: "#323232",
    input: "#1f1f1f",
    border: "#3c3c3c",
    line: "#1d1d1d",
    line_strong: "#3a3a3a",
    text: "#ffffff",
    muted: "#c5c5c5",
    heading: "#d6d6d6",
    danger_border: "#ff99a4",
    danger_text: "#ff99a4",
    warn_bg: "#433519",
    warn_text: "#fce100",
    accent: "#60cdff",
};
const WIN_LIGHT: Palette = Palette {
    dark: false,
    bg: "#f3f3f3",
    surface: "#ebebeb",
    raised: "#fbfbfb",
    btn: "#fbfbfb",
    btn_hover: "#f6f6f6",
    input: "#ffffff",
    border: "#d1d1d1",
    line: "#e5e5e5",
    line_strong: "#d6d6d6",
    text: "#1a1a1a",
    muted: "#5f5f5f",
    heading: "#3b3b3b",
    danger_border: "#c42b1c",
    danger_text: "#c42b1c",
    warn_bg: "#fff4ce",
    warn_text: "#6b4f00",
    accent: "#005fb8",
};
const MAC_DARK: Palette = Palette {
    dark: true,
    bg: "#1e1e1e",
    surface: "#262626",
    raised: "#2c2c2e",
    btn: "#3a3a3c",
    btn_hover: "#48484a",
    input: "#1c1c1e",
    border: "#3d3d40",
    line: "#2c2c2e",
    line_strong: "#38383a",
    text: "#ebebf0",
    muted: "#98989d",
    heading: "#aeaeb2",
    danger_border: "#ff453a",
    danger_text: "#ff6961",
    warn_bg: "#3a3220",
    warn_text: "#ffd60a",
    accent: "#0a84ff",
};
const MAC_LIGHT: Palette = Palette {
    dark: false,
    bg: "#f5f5f7",
    surface: "#ffffff",
    raised: "#f0f0f2",
    btn: "#ffffff",
    btn_hover: "#ececee",
    input: "#ffffff",
    border: "#d1d1d6",
    line: "#e5e5ea",
    line_strong: "#d8d8dc",
    text: "#1d1d1f",
    muted: "#6e6e73",
    heading: "#3a3a3c",
    danger_border: "#ff3b30",
    danger_text: "#d70015",
    warn_bg: "#fff4d6",
    warn_text: "#6b4e00",
    accent: "#007aff",
};

/// Colors are `&'static str`, so colors worked out at run time (Material's
/// tonal surfaces) are kept once each; there are only a few per accent.
fn intern(s: String) -> &'static str {
    static SEEN: std::sync::Mutex<BTreeSet<&'static str>> = std::sync::Mutex::new(BTreeSet::new());
    let mut seen = SEEN.lock().unwrap();
    if let Some(found) = seen.get(s.as_str()) {
        return found;
    }
    let leaked: &'static str = Box::leak(s.into_boxed_str());
    seen.insert(leaked);
    leaked
}

/// The theme's colors as the style draws them. Material derives tonal
/// surfaces from the accent; macOS uses Apple's grays. OLED, High contrast
/// and Warm keep their own colors under every style.
pub fn styled_palette(base: &Palette, theme: &str, style: &str, accent: &str) -> Palette {
    match (style, theme) {
        ("liquid", "dark") => MAC_DARK,
        ("liquid", "light") => MAC_LIGHT,
        ("redmond", "dark") => WIN_DARK,
        ("redmond", "light") => WIN_LIGHT,
        ("material", _) if theme == "dark" || theme == "light" => m3_palette(m3_scheme(accent, theme == "dark"), base),
        _ => base.clone(),
    }
}

// ------------------------------------------------- Material color roles ---

/// Color roles as Material 3 names them. Under Material they come from
/// the accent through tonal palettes; under the other styles they are
/// mapped from the theme's own colors, so front ends can use them always.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Roles {
    pub primary: String,
    pub on_primary: String,
    pub primary_container: String,
    pub on_primary_container: String,
    pub secondary_container: String,
    pub on_secondary_container: String,
    pub surface: String,
    pub surface_lowest: String,
    pub surface_low: String,
    pub surface_container: String,
    pub surface_high: String,
    pub surface_highest: String,
    pub on_surface: String,
    pub on_surface_variant: String,
    pub outline: String,
    pub outline_variant: String,
}

fn srgb_to_linear(c: u8) -> f64 {
    let c = f64::from(c) / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
fn linear_to_srgb(c: f64) -> Option<u8> {
    if !(-0.0005..=1.0005).contains(&c) {
        return None;
    }
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    Some((s * 255.0).round() as u8)
}
const WHITE: (f64, f64, f64) = (0.95047, 1.0, 1.08883);
fn lab_f(t: f64) -> f64 {
    if t > 216.0 / 24389.0 { t.cbrt() } else { (24389.0 / 27.0 * t + 16.0) / 116.0 }
}
fn lab_f_inv(t: f64) -> f64 {
    let t3 = t * t * t;
    if t3 > 216.0 / 24389.0 { t3 } else { (116.0 * t - 16.0) / (24389.0 / 27.0) }
}

/// (L*, chroma, hue in degrees) of a color, in CIE LCh(ab).
fn lch(hex: &str) -> (f64, f64, f64) {
    let Some((r, g, b)) = parse_hex(hex) else { return (50.0, 0.0, 0.0) };
    let (r, g, b) = (srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b));
    let x = 0.4124 * r + 0.3576 * g + 0.1805 * b;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = 0.0193 * r + 0.1192 * g + 0.9505 * b;
    let (fx, fy, fz) = (lab_f(x / WHITE.0), lab_f(y / WHITE.1), lab_f(z / WHITE.2));
    let (l, a, bb) = (116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz));
    (l, a.hypot(bb), bb.atan2(a).to_degrees().rem_euclid(360.0))
}

fn lab_to_hex(l: f64, a: f64, b: f64) -> Option<String> {
    let fy = (l + 16.0) / 116.0;
    let (fx, fz) = (fy + a / 500.0, fy - b / 200.0);
    let (x, y, z) = (lab_f_inv(fx) * WHITE.0, lab_f_inv(fy) * WHITE.1, lab_f_inv(fz) * WHITE.2);
    let r = 3.2406 * x - 1.5372 * y - 0.4986 * z;
    let g = -0.9689 * x + 1.8758 * y + 0.0415 * z;
    let bl = 0.0557 * x - 0.2040 * y + 1.0570 * z;
    Some(format!("#{:02x}{:02x}{:02x}", linear_to_srgb(r)?, linear_to_srgb(g)?, linear_to_srgb(bl)?))
}

/// The color of `hue` and `chroma` at lightness `tone` (0-100), with the
/// chroma lowered until it fits in sRGB. Material's tone is CIE L*, so this
/// is close to its HCT palettes (HCT measures hue and chroma with CAM16;
/// this uses CIE LCh, so strongly saturated hues can differ slightly).
pub fn tone(hue: f64, chroma: f64, tone: f64) -> String {
    let h = hue.to_radians();
    let mut c = chroma;
    loop {
        if let Some(hex) = lab_to_hex(tone, c * h.cos(), c * h.sin()) {
            return hex;
        }
        if c <= 0.0 {
            return lab_to_hex(tone, 0.0, 0.0).unwrap_or_else(|| "#808080".into());
        }
        c = (c - 1.0).max(0.0);
    }
}

/// Material 3's tonal scheme ("tonal spot") from one source color.
pub fn m3_scheme(source: &str, dark: bool) -> Roles {
    let (_, c, h) = lch(source);
    let p = |t: f64| tone(h, c.max(36.0) * 1.15, t); // primary palette
    let s = |t: f64| tone(h, 16.0, t); // secondary
    let n = |t: f64| tone(h, 5.0, t); // neutral (surfaces)
    let nv = |t: f64| tone(h, 9.0, t); // neutral variant
    if dark {
        Roles {
            primary: p(80.0),
            on_primary: p(20.0),
            primary_container: p(30.0),
            on_primary_container: p(90.0),
            secondary_container: s(30.0),
            on_secondary_container: s(90.0),
            surface: n(6.0),
            surface_lowest: n(4.0),
            surface_low: n(10.0),
            surface_container: n(12.0),
            surface_high: n(17.0),
            surface_highest: n(22.0),
            on_surface: n(90.0),
            on_surface_variant: nv(80.0),
            outline: nv(60.0),
            outline_variant: nv(30.0),
        }
    } else {
        Roles {
            primary: p(40.0),
            on_primary: p(100.0),
            primary_container: p(90.0),
            on_primary_container: p(10.0),
            secondary_container: s(90.0),
            on_secondary_container: s(10.0),
            surface: n(98.0),
            surface_lowest: n(100.0),
            surface_low: n(96.0),
            surface_container: n(94.0),
            surface_high: n(92.0),
            surface_highest: n(90.0),
            on_surface: n(10.0),
            on_surface_variant: nv(30.0),
            outline: nv(50.0),
            outline_variant: nv(80.0),
        }
    }
}

/// The app's color slots filled from Material roles.
fn m3_palette(r: Roles, base: &Palette) -> Palette {
    let i = |s: &str| intern(s.to_string());
    Palette {
        dark: base.dark,
        bg: i(&r.surface),
        surface: i(&r.surface_container),
        raised: i(&r.surface_low),
        btn: i(&r.secondary_container),
        btn_hover: intern(mix(&r.secondary_container, &r.on_secondary_container, 0.08)),
        input: i(&r.surface_highest),
        border: i(&r.outline),
        line: i(&r.outline_variant),
        line_strong: i(&r.outline_variant),
        text: i(&r.on_surface),
        muted: i(&r.on_surface_variant),
        heading: i(&r.on_surface_variant),
        danger_border: if base.dark { "#f2b8b5" } else { "#b3261e" },
        danger_text: if base.dark { "#f2b8b5" } else { "#b3261e" },
        warn_bg: base.warn_bg,
        warn_text: base.warn_text,
        accent: i(&r.primary),
    }
}

/// Roles for the styles that don't derive them: from the theme's colors.
fn roles_from(p: &Palette, accent: &str, on_accent: &str) -> Roles {
    let tint = |t: f64| mix(p.bg, accent, t);
    Roles {
        primary: accent.into(),
        on_primary: on_accent.into(),
        primary_container: tint(0.22),
        on_primary_container: p.text.into(),
        secondary_container: tint(0.14),
        on_secondary_container: p.text.into(),
        surface: p.bg.into(),
        surface_lowest: p.input.into(),
        surface_low: p.surface.into(),
        surface_container: p.surface.into(),
        surface_high: p.raised.into(),
        surface_highest: p.btn.into(),
        on_surface: p.text.into(),
        on_surface_variant: p.muted.into(),
        outline: p.border.into(),
        outline_variant: p.line.into(),
    }
}

/// "#rrggbb" to (r, g, b).
pub fn parse_hex(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.strip_prefix('#').unwrap_or(hex);
    if h.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    Some(((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

fn luminance(hex: &str) -> f64 {
    let Some((r, g, b)) = parse_hex(hex) else { return 0.0 };
    let lin = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

/// Black or white text on `hex`, whichever has more contrast (WCAG).
pub fn on_accent(hex: &str) -> &'static str {
    let l = luminance(hex);
    if (l + 0.05) / 0.05 >= 1.05 / (l + 0.05) { "#000000" } else { "#ffffff" }
}

/// `a` mixed with `b`; `t` = share of `b`.
pub fn mix(a: &str, b: &str, t: f64) -> String {
    let (Some(x), Some(y)) = (parse_hex(a), parse_hex(b)) else { return a.to_string() };
    let m = |p: u8, q: u8| (f64::from(p) * (1.0 - t) + f64::from(q) * t).round() as u8;
    format!("#{:02x}{:02x}{:02x}", m(x.0, y.0), m(x.1, y.1), m(x.2, y.2))
}

// ------------------------------------------------------- show filters ---

/// A Show chip: key (saved in `show_<tab>`), label, tooltip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ShowChip {
    pub key: &'static str,
    pub label: &'static str,
    pub tip: &'static str,
}

pub const SHOW_APPS: [ShowChip; 6] = [
    ShowChip { key: "update", label: "Update available", tip: "" },
    ShowChip { key: "current", label: "Up to date", tip: "" },
    ShowChip { key: "notinstalled", label: "Not installed", tip: "" },
    ShowChip { key: "held", label: "Held", tip: "" },
    ShowChip { key: "failed", label: "Check failed", tip: "The last update check failed" },
    ShowChip { key: "health", label: "Health issue", tip: "Update health flagged it: it may have quietly stopped updating" },
];
pub const SHOW_INSTALLED: [ShowChip; 5] = [
    ShowChip { key: "tracked", label: "Tracked", tip: "" },
    ShowChip { key: "untracked", label: "Not tracked", tip: "" },
    ShowChip { key: "found", label: "Repo found", tip: "Not tracked yet, but a possible repo is known" },
    ShowChip { key: "norepo", label: "No repo found", tip: "Find repo ran and found nothing, and it isn't tracked" },
    ShowChip { key: "manual", label: "Added by hand", tip: "" },
];
pub const SHOW_SEARCH: [ShowChip; 2] = [
    ShowChip { key: "added", label: "Already added", tip: "" },
    ShowChip { key: "notadded", label: "Not added", tip: "" },
];

/// The Show chips an app matches.
pub fn app_show_keys(app: &App, has_update: bool, health_issue: bool) -> Vec<&'static str> {
    let mut k = Vec::new();
    if has_update {
        k.push("update");
    }
    if app.installed_version.is_some() && !app.latest_version.is_empty() && !has_update {
        k.push("current");
    }
    if app.installed_version.is_none() {
        k.push("notinstalled");
    }
    if app.held {
        k.push("held");
    }
    if app.consecutive_failed_checks > 0 {
        k.push("failed");
    }
    if health_issue {
        k.push("health");
    }
    k
}

/// The Show chips an installed program matches.
pub fn installed_show_keys(row: &crate::service::InstalledRow) -> Vec<&'static str> {
    let tracked = !row.tracked.is_empty();
    let mut k = vec![if tracked { "tracked" } else { "untracked" }];
    if !tracked && !row.suggestions.is_empty() {
        k.push("found");
    }
    if !tracked && row.suggestions.is_empty() && row.searched {
        k.push("norepo");
    }
    if row.manual {
        k.push("manual");
    }
    k
}

pub fn search_show_keys(tracked: bool) -> Vec<&'static str> {
    vec![if tracked { "added" } else { "notadded" }]
}

/// Picked chips combine with "or"; none picked shows everything.
pub fn show_passes(picked: &[String], keys: &[&str]) -> bool {
    picked.is_empty() || picked.iter().any(|p| keys.contains(&p.as_str()))
}

/// The chips saved for a tab (`show_apps`, `show_installed`, `show_search`).
pub fn show_picked(ui: &BTreeMap<String, serde_json::Value>, tab: &str) -> Vec<String> {
    ui.get(&format!("show_{tab}"))
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

/// Toggles one chip; returns the new list (empty = remove the setting).
pub fn show_toggle(picked: &[String], key: &str) -> Vec<String> {
    if picked.iter().any(|p| p == key) {
        picked.iter().filter(|p| *p != key).cloned().collect()
    } else {
        let mut v = picked.to_vec();
        v.push(key.to_string());
        v
    }
}

/// How many of `items` each chip matches.
pub fn show_counts<'a>(chips: &[ShowChip], keys: impl Iterator<Item = &'a [&'static str]>) -> Vec<usize> {
    let mut n = vec![0; chips.len()];
    for ks in keys {
        for (i, c) in chips.iter().enumerate() {
            if ks.contains(&c.key) {
                n[i] += 1;
            }
        }
    }
    n
}

// ------------------------------------------------------------ tag row ---

/// Tag counts for one tab, most used first, and how many items have no tag.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TagCounts {
    pub counts: Vec<(String, usize)>,
    pub untagged: usize,
}

pub fn tag_counts<'a>(items: impl Iterator<Item = &'a BTreeSet<String>>) -> TagCounts {
    let mut c: BTreeMap<&str, usize> = BTreeMap::new();
    let mut untagged = 0;
    for ts in items {
        if ts.is_empty() {
            untagged += 1;
        }
        for t in ts {
            *c.entry(t.as_str()).or_default() += 1;
        }
    }
    let mut counts: Vec<(String, usize)> = c.into_iter().map(|(t, n)| (t.to_string(), n)).collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    TagCounts { counts, untagged }
}

/// "All": every tag on the tab, plus Untagged when some items have none.
/// "All of these" would then match nothing, so it switches to "Any".
pub fn tags_select_all(info: &TagCounts) -> TagFilter {
    TagFilter { tags: info.counts.iter().map(|(t, _)| t.clone()).collect(), match_all: false, untagged: info.untagged > 0 }
}

/// "None": clears the tags; the all/any choice stays.
pub fn tags_select_none(f: &TagFilter) -> TagFilter {
    TagFilter { match_all: f.match_all, ..Default::default() }
}

pub fn tag_filter_active(f: &TagFilter) -> bool {
    !f.tags.is_empty() || f.untagged
}

/// How many tags a row shows before "+N more".
pub const TAG_ROW_LIMIT: usize = 24;

/// Tags shown in a collapsed row: the first `limit`, plus any picked ones
/// beyond it, so a picked tag never disappears.
pub fn visible_tags<'a>(info: &'a TagCounts, f: &TagFilter, limit: usize, expanded: bool) -> Vec<&'a (String, usize)> {
    info.counts
        .iter()
        .enumerate()
        .filter(|(i, (t, _))| expanded || *i < limit || f.tags.contains(t))
        .map(|(_, c)| c)
        .collect()
}

/// "N selected" or "N selected, M hidden" (hidden: selected rows a filter
/// hides; bulk actions leave them out).
pub fn selection_text(shown_selected: usize, hidden_selected: usize) -> String {
    if hidden_selected > 0 {
        format!("{shown_selected} selected, {hidden_selected} hidden")
    } else {
        format!("{shown_selected} selected")
    }
}

// ----------------------------------------------------------- settings ---

/// A Settings category: key (saved as `settings_section`), name, icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SettingsSection {
    pub key: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
}

/// Upstream's settings sections that have something in them yet, in its
/// order, with its Material icons (`_sectionIcon`).
pub const SETTINGS_SECTIONS: [SettingsSection; 5] = [
    SettingsSection { key: "updates", name: "Updates", icon: "update" },
    SettingsSection { key: "health", name: "Update health", icon: "health" },
    SettingsSection { key: "sources", name: "Source-specific", icon: "source" },
    SettingsSection { key: "appearance", name: "Appearance", icon: "palette" },
    SettingsSection { key: "about", name: "About", icon: "info" },
];

/// The category to show: the saved one, or Updates.
pub fn settings_section(ui: &BTreeMap<String, serde_json::Value>) -> &'static str {
    let saved = ui.get("settings_section").and_then(|v| v.as_str()).unwrap_or("");
    SETTINGS_SECTIONS.iter().find(|s| s.key == saved).map_or("updates", |s| s.key)
}

/// Off by default: closing the window quits Discoverium and there is no
/// tray icon. On: closing hides the window to the tray, whose menu opens
/// it again, checks for updates or quits.
pub const CLOSE_TO_TRAY: &str = "close_to_tray";
pub const CLOSE_TO_TRAY_HEADING: &str = "Window";
pub const CLOSE_TO_TRAY_LABEL: &str = "Keep running in the tray when the window is closed";
pub const CLOSE_TO_TRAY_NOTE: &str = "Off: closing the window quits Discoverium. On: it stays in the tray, where you can open it again, check for updates or quit.";

pub fn close_to_tray(ui: &BTreeMap<String, serde_json::Value>) -> bool {
    ui.get(CLOSE_TO_TRAY).and_then(|v| v.as_bool()).unwrap_or(false)
}

/// Narrower than this, the category pane shows icons only.
pub const SETTINGS_NARROW_PX: f32 = 820.0;

pub fn settings_collapsed(ui: &BTreeMap<String, serde_json::Value>, width_px: f32) -> bool {
    ui.get("settings_collapsed").and_then(|v| v.as_bool()).unwrap_or(false) || width_px < SETTINGS_NARROW_PX
}

/// Material Icons by Google (Apache License 2.0), 24×24 path data: the
/// ones upstream's settings use, plus the pane's collapse chevrons.
pub const ICON_LICENCE: &str = "Icons: Material Icons by Google, Apache License 2.0.";

pub fn icon_svg_paths(name: &str) -> &'static [&'static str] {
    match name {
        "update" => &["M21 10.12h-6.78l2.74-2.82c-2.73-2.7-7.15-2.8-9.88-.1-2.73 2.71-2.73 7.08 0 9.79s7.15 2.71 9.88 0C18.32 15.65 19 14.08 19 12.1h2c0 1.98-.88 4.55-2.64 6.29-3.51 3.48-9.21 3.48-12.72 0-3.5-3.47-3.53-9.11-.02-12.58s9.14-3.47 12.65 0L21 3v7.12zM12.5 8v4.25l3.5 2.08-.72 1.21L11 13V8h1.5z"],
        "health" => &["M12 5.99 19.53 19H4.47L12 5.99M2.74 18c-.77 1.33.19 3 1.73 3h15.06c1.54 0 2.5-1.67 1.73-3L13.73 4.99c-.77-1.33-2.69-1.33-3.46 0L2.74 18zM11 11v2c0 .55.45 1 1 1s1-.45 1-1v-2c0-.55-.45-1-1-1s-1 .45-1 1zm0 5h2v2h-2z"],
        "source" => &["M20 6h-8l-2-2H4c-1.1 0-1.99.9-1.99 2L2 18c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V8c0-1.1-.9-2-2-2zm0 12H4V6h5.17l2 2H20v10zm-2-6H6v-2h12v2zm-4 4H6v-2h8v2z"],
        "palette" => &[
            "M12 22C6.49 22 2 17.51 2 12S6.49 2 12 2s10 4.04 10 9c0 3.31-2.69 6-6 6h-1.77c-.28 0-.5.22-.5.5 0 .12.05.23.13.33.41.47.64 1.06.64 1.67 0 1.38-1.12 2.5-2.5 2.5zm0-18c-4.41 0-8 3.59-8 8s3.59 8 8 8c.28 0 .5-.22.5-.5 0-.16-.08-.28-.14-.35-.41-.46-.63-1.05-.63-1.65 0-1.38 1.12-2.5 2.5-2.5H16c2.21 0 4-1.79 4-4 0-3.86-3.59-7-8-7z",
            "M5 11.5a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0z",
            "M8 7.5a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0z",
            "M13 7.5a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0z",
            "M16 11.5a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0z",
        ],
        "info" => &["M11 7h2v2h-2zm0 4h2v6h-2zm1-9C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm0 18c-4.41 0-8-3.59-8-8s3.59-8 8-8 8 3.59 8 8-3.59 8-8 8z"],
        "collapse" => &["M15.41 7.41 14 6l-6 6 6 6 1.41-1.41L10.83 12z"],
        "expand" => &["M10 6 8.59 7.41 13.17 12l-4.58 4.59L10 18l6-6z"],
        // Navigation (Material 3 rail, macOS tab bar).
        "apps" => &["M4 8h4V4H4v4zm6 12h4v-4h-4v4zm-6 0h4v-4H4v4zm0-6h4v-4H4v4zm6 0h4v-4h-4v4zm6-10v4h4V4h-4zm-6 4h4V4h-4v4zm6 6h4v-4h-4v4zm0 6h4v-4h-4v4z"],
        "search" => &["M15.5 14h-.79l-.28-.27C15.41 12.59 16 11.11 16 9.5 16 5.91 13.09 3 9.5 3S3 5.91 3 9.5 5.91 16 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z"],
        "installed" => &["M20 18c1.1 0 1.99-.9 1.99-2L22 6c0-1.1-.9-2-2-2H4c-1.1 0-2 .9-2 2v10c0 1.1.9 2 2 2H0v2h24v-2h-4zM4 6h16v10H4V6z"],
        "settings" => &["M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58c.18-.14.23-.41.12-.61l-1.92-3.32c-.12-.22-.37-.29-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54c-.04-.24-.24-.41-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96c-.22-.08-.47 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58c-.18.14-.23.41-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58zM12 15.6c-1.98 0-3.6-1.62-3.6-3.6s1.62-3.6 3.6-3.6 3.6 1.62 3.6 3.6-1.62 3.6-3.6 3.6z"],
        "misc" => &["M20.5 11H19V7c0-1.1-.9-2-2-2h-4V3.5C13 2.12 11.88 1 10.5 1S8 2.12 8 3.5V5H4c-1.1 0-1.99.9-1.99 2v3.8H3.5c1.49 0 2.7 1.21 2.7 2.7s-1.21 2.7-2.7 2.7H2V20c0 1.1.9 2 2 2h3.8v-1.5c0-1.49 1.21-2.7 2.7-2.7 1.49 0 2.7 1.21 2.7 2.7V22H17c1.1 0 2-.9 2-2v-4h1.5c1.38 0 2.5-1.12 2.5-2.5S21.88 11 20.5 11z"],
        "add" => &["M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z"],
        "check" => &["M9 16.17 4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z"],
        "chevron" => &["M10 6 8.59 7.41 13.17 12l-4.58 4.59L10 18l6-6z"],
        _ => &[],
    }
}

/// A whole 24×24 SVG for `name` in `color` (for toolkits that load SVG).
pub fn icon_svg(name: &str, color: &str) -> String {
    let paths: String = icon_svg_paths(name).iter().map(|d| format!(r#"<path d="{d}"/>"#)).collect();
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="{color}">{paths}</svg>"#)
}

// -------------------------------------------------------------- Misc ---

pub const MISC_INTRO: &str = "Scripts, mods and other files from GitHub, GitLab or Codeberg that aren't installed like a program. Discoverium watches each one and, on an update, does what you chose for it.";
/// What counts as an update: (key, label). Keys match `misc_what`.
pub const MISC_WHAT_CHOICES: [(&str, &str); 4] = [
    ("release", "New release"),
    ("tag", "New tag"),
    ("commit", "New commit on a branch"),
    ("file", "A file changed"),
];
pub const MISC_CURRENT_HELP: &str = "Leave it empty if you don't know: the first check then records the current version without calling it an update.";

/// Builds what counts as an update from the add dialog's fields.
pub fn misc_what(key: &str, branch: &str, path: &str, prereleases: bool) -> crate::service::misc::What {
    use crate::service::misc::What;
    let branch = Some(branch.trim().to_string()).filter(|b| !b.is_empty());
    match key {
        "tag" => What::Tag,
        "commit" => What::Commit { branch },
        "file" => What::File { branch, path: path.trim().to_string() },
        _ => What::Release { prereleases },
    }
}

/// The dialog's key for `what` (the reverse of [`misc_what`]).
pub fn misc_what_key(what: &crate::service::misc::What) -> &'static str {
    use crate::service::misc::What;
    match what {
        What::Release { .. } => "release",
        What::Tag => "tag",
        What::Commit { .. } => "commit",
        What::File { .. } => "file",
    }
}

/// A Misc row's status line.
pub fn misc_status(m: &crate::service::misc::MiscItem) -> String {
    if let Some(e) = &m.error {
        return format!("Check failed: {e}");
    }
    match (&m.current, &m.latest) {
        (_, None) => "Not checked yet".into(),
        (Some(c), Some(l)) if c.id != l.id => {
            let note = if l.note.is_empty() { String::new() } else { format!(": {}", l.note) };
            format!("Update: {} → {}{note}", c.label, l.label)
        }
        (_, Some(l)) => format!("Up to date ({})", l.label),
    }
}

// ---------------------------------------------------------- row texts ---

pub fn os_label(os: crate::target::Os) -> &'static str {
    use crate::target::Os;
    match os {
        Os::Windows => "Windows",
        Os::Macos => "macOS",
        Os::Linux => "Linux",
        Os::Android => "Android",
    }
}

pub fn origin_text(o: crate::installed::SuggestionOrigin) -> &'static str {
    use crate::installed::SuggestionOrigin as S;
    match o {
        S::Installer => "from the installer's links",
        S::Catalog => "from the catalog",
        S::Homepage => "linked from its homepage",
        S::Search => "GitHub search",
    }
}

/// Same repo URL, ignoring case and a trailing slash.
pub fn same_repo(a: &str, b: &str) -> bool {
    a.trim_end_matches('/').eq_ignore_ascii_case(b.trim_end_matches('/'))
}

/// "name (kind, arch)" for the detail panel, or why there's no file.
pub fn asset_text(app: &App) -> String {
    match (&app.latest_asset, &app.latest_asset_info) {
        (Some(a), Some(i)) => {
            let name = |v: serde_json::Result<serde_json::Value>| v.ok().and_then(|v| v.as_str().map(String::from));
            let kind = name(serde_json::to_value(i.kind)).unwrap_or_default();
            let arch = i.arch.and_then(|a| name(serde_json::to_value(a))).unwrap_or_else(|| "any".into());
            format!("{} ({kind}, {arch})", a.name)
        }
        _ => "no file for this platform".into(),
    }
}

// ------------------------------------------------------ update health ---

/// One Update health check as Settings and the detail panel list it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HealthCheck {
    /// Global setting (upstream's key) and its default.
    pub global: &'static str,
    pub default: HealthDefault,
    /// Per-app override key ("" / "off" / "on" / a number).
    pub per_app: &'static str,
    pub label: &'static str,
    /// Choices (0 = off) and their unit; empty for an on/off check.
    pub options: &'static [i64],
    pub unit: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum HealthDefault {
    Number(i64),
    Bool(bool),
}

use crate::health as h;
pub const HEALTH_CHECKS: [HealthCheck; 7] = [
    HealthCheck { global: h::STALE_RELEASE_DAYS.0, default: HealthDefault::Number(h::STALE_RELEASE_DAYS.1), per_app: h::OVERRIDE_KEYS[0], label: "Flag apps whose latest release is older than", options: &h::DAY_OPTIONS, unit: "days" },
    HealthCheck { global: h::STALE_VERSION_DAYS.0, default: HealthDefault::Number(h::STALE_VERSION_DAYS.1), per_app: h::OVERRIDE_KEYS[1], label: "Flag apps that have not been updated in", options: &h::DAY_OPTIONS, unit: "days" },
    HealthCheck { global: h::FAILED_CHECKS.0, default: HealthDefault::Number(h::FAILED_CHECKS.1), per_app: h::OVERRIDE_KEYS[2], label: "Flag apps after this many failed checks", options: &h::COUNT_OPTIONS, unit: "checks" },
    HealthCheck { global: h::ARCHIVED.0, default: HealthDefault::Bool(h::ARCHIVED.1), per_app: h::OVERRIDE_KEYS[3], label: "Flag archived sources (GitHub, GitLab, Codeberg)", options: &[], unit: "" },
    HealthCheck { global: h::FILTERED_RELEASES.0, default: HealthDefault::Number(h::FILTERED_RELEASES.1), per_app: h::OVERRIDE_KEYS[4], label: "Flag apps with this many newer releases hidden by filters", options: &h::COUNT_OPTIONS, unit: "releases" },
    HealthCheck { global: h::MISSING_CHECKSUM.0, default: HealthDefault::Bool(h::MISSING_CHECKSUM.1), per_app: h::OVERRIDE_KEYS[5], label: "Flag apps whose file has no published checksum", options: &[], unit: "" },
    HealthCheck { global: h::MULTIPLE_FILES.0, default: HealthDefault::Bool(h::MULTIPLE_FILES.1), per_app: h::OVERRIDE_KEYS[6], label: "Flag apps where more than one file fits equally well", options: &[], unit: "" },
];

pub const HEALTH_INTRO: &str = "Flags tracked apps that may have quietly stopped updating, or whose settings may be hiding updates. Checked after each update check; disabled apps are left out.";

/// Help for a Settings row, shown behind its (i) icon as a tooltip and as the
/// row's accessible description. Keyed by the setting's stored key.
pub const SETTING_HELP: &[(&str, &str)] = &[
    ("show_prereleases", "Betas and release candidates appear in each app's version list, marked as pre-releases. Update checks still only offer full releases."),
    (CLOSE_TO_TRAY, "Closing the window hides it and leaves Discoverium in the tray, where you can open it again, check for updates or quit. Off: closing the window quits."),
    (h::STALE_RELEASE_DAYS.0, "The project's newest release is older than this, so it may no longer be maintained."),
    (h::STALE_VERSION_DAYS.0, "The version you have has not changed for this long, although checks run. Filters or a moved project can hide updates."),
    (h::FAILED_CHECKS.0, "Update checks for the app failed this many times in a row, for example because the project moved or was deleted."),
    (h::ARCHIVED.0, "The repository is archived (read-only), so no new releases are expected."),
    (h::FILTERED_RELEASES.0, "This many newer releases exist but your filters for the app hide them all, so you may be missing updates."),
    (h::MISSING_CHECKSUM.0, "The release publishes no checksum for the file, so a changed or swapped download would not be noticed."),
    (h::MULTIPLE_FILES.0, "More than one file in the release fits the app equally well, so the wrong one may be picked."),
    ("showUpdateHealthIndicator", "Apps with a health warning get a badge in the Apps list; clicking it opens Update health."),
    ("updateHealthHideNonInstalled", "Leaves apps that are tracked but not installed out of Update health."),
    ("color_controls", "Switches that are off get a red background, warning buttons are filled red, and checked checkboxes, focused fields and selections use the accent color."),
    ("color_icons", "Each category gets its own color in the rail and the Settings sidebar."),
    ("color_status", "Update, up-to-date and failed badges are filled, and each tag gets its own color."),
    ("color_header", "The title bar takes the accent color."),
    ("compact", "Smaller gaps, text and icons, so more fits in the window."),
    (crate::service::order::SORT_KEY, "The order of the Apps list. Pinned apps always come first."),
    (crate::service::order::PIN_UPDATES_KEY, "Apps with an update come right after pinned apps, whatever the order."),
    (crate::service::order::BURY_KEY, "Apps Discoverium has not seen installed go to the end of the list."),
    (crate::service::order::GROUP_KEY, "The list is split under headings, one per tag (an app's first tag); apps with no tags go under Untagged at the end."),
    (crate::service::records::CHECK_ON_START, "Checks all apps and Misc items when Discoverium opens."),
    (crate::service::alerts::NOTIFY_UPDATES, "A Windows notification when a check finds new versions. Windows holds notifications back during Focus Assist."),
    (crate::service::alerts::NOTIFY_ERRORS, "A notification when update checks fail, with the apps' names."),
    (crate::service::alerts::NOTIFY_MISC, "A notification when a Misc item has a new version."),
    (crate::service::alerts::NOTIFY_DOWNLOADS, "A notification when a download is saved."),
    (crate::service::records::SCHEDULED_TASK, "Adds a Windows scheduled task, \"Discoverium update check\", that runs a quiet check on the same schedule (every 6 hours when the in-app schedule is off), even when Discoverium is closed. Turning this off removes the task."),
    (crate::service::records::CHECK_INTERVAL, "Checks again on this schedule while Discoverium is open (or in the tray). Nothing runs when it is closed."),
    (MIN_AGE_HOURS_KEY, "Releases younger than this are not offered yet, so a broken release has time to be replaced. Each app can set its own under Options for this app."),
    (REPO_RENAME_KEY, "Once a day, asks GitHub, GitLab or Codeberg whether a project moved, and offers to follow it. Costs one request per app."),
];

/// The help for a setting (see [`SETTING_HELP`]); empty when it has none.
pub fn setting_help(key: &str) -> &'static str {
    SETTING_HELP.iter().find(|(k, _)| *k == key).map_or("", |(_, t)| t)
}

// ------------------------------------------------------ app options ---

/// One per-app option (upstream "additional options"), drawn the same way
/// by every front end. Values live in the app's `settings` under `key`,
/// which is upstream's own key; a value equal to the default is removed.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct AppOption {
    pub key: &'static str,
    pub section: &'static str,
    pub label: &'static str,
    /// "switch", "text" or "choice".
    pub kind: &'static str,
    /// A switch's value when unset.
    pub default_on: bool,
    pub placeholder: &'static str,
    /// A choice's (saved value, label); "" = the default (unset).
    pub choices: &'static [(&'static str, &'static str)],
    pub help: &'static str,
    /// Source ids the option applies to; empty = every source.
    pub sources: &'static [&'static str],
}

impl AppOption {
    const fn only(mut self, sources: &'static [&'static str]) -> Self {
        self.sources = sources;
        self
    }
    /// Whether the option applies to an app checked by `source_id`.
    pub fn applies_to(&self, source_id: &str) -> bool {
        self.sources.is_empty() || self.sources.contains(&source_id)
    }
}

const fn switch(key: &'static str, section: &'static str, label: &'static str, default_on: bool, help: &'static str) -> AppOption {
    AppOption { key, section, label, kind: "switch", default_on, placeholder: "", choices: &[], help, sources: &[] }
}
const fn text(key: &'static str, section: &'static str, label: &'static str, placeholder: &'static str, help: &'static str) -> AppOption {
    AppOption { key, section, label, kind: "text", default_on: false, placeholder, choices: &[], help, sources: &[] }
}
const fn choice(key: &'static str, section: &'static str, label: &'static str, choices: &'static [(&'static str, &'static str)], help: &'static str) -> AppOption {
    AppOption { key, section, label, kind: "choice", default_on: false, placeholder: "", choices, help, sources: &[] }
}

pub const APP_OPTIONS_HEADING: &str = "Options for this app";

/// Override source's choices: "" (from the URL), then every source's id
/// and name (kept in step with `sources::all`, see the test).
pub const SOURCE_CHOICES: &[(&str, &str)] = &[
    ("", "Automatic (from the URL)"),
    ("GitHub", "GitHub"),
    ("GitLab", "GitLab"),
    ("Codeberg", "Codeberg"),
    ("SourceHut", "SourceHut"),
    ("ItchIO", "itch.io"),
    ("SourceForge", "SourceForge"),
    ("Jenkins", "Jenkins"),
    ("DirectAPKLink", "Direct link"),
    ("HTML", "HTML"),
];

/// Web page and direct link sources.
const WEB: &[&str] = &["HTML"];
const WEB_FILE: &[&str] = &["HTML", "DirectAPKLink"];
const WEB_REQ: &[&str] = &["HTML", "DirectAPKLink", "Jenkins"];

/// Options saved as upstream's lists of small objects, edited as one line:
/// (key, each item's field, separator shown).
pub const LIST_OPTIONS: &[(&str, &str, &str)] = &[("intermediateLink", "customLinkFilterRegex", " → "), ("requestHeader", "requestHeader", " | ")];

pub const APP_OPTIONS: &[AppOption] = &[
    text("appName", "App", "Name", "The source's name", "Shown instead of the name the source gives. Leave empty to use the source's."),
    text("appAuthor", "App", "Author", "The source's author", "Shown instead of the author the source gives. Leave empty to use the source's."),
    choice("overrideSource", "Source", "Override source", SOURCE_CHOICES,
        "Checks this app with the chosen source instead of the one its URL picks. HTML reads any web page; Jenkins needs a …/job/<name> URL."),
    text("intermediateLink", "Links", "Intermediate link steps", "Regex for each page to follow, separated by →",
        "Pages to go through before the download page: for each, the last link matching its expression is followed (up to 10).").only(WEB),
    text("customLinkFilterRegex", "Links", "Link filter", "Regular expression (default: download files)",
        "Only links matching this count. Leave empty to take links to installers, packages and archives.").only(WEB),
    switch("filterByLinkText", "Links", "Filter by link text", false, "The link filter looks at the link's text instead of its address.").only(WEB),
    switch("matchLinksOutsideATags", "Links", "Also find links outside <a> tags", false, "Also takes addresses written in the page's text and attributes.").only(WEB),
    switch("skipSort", "Links", "Keep the page's order", false, "Links are not sorted; the page's last matching link is used.").only(WEB),
    switch("reverseSort", "Links", "Take the first link", false, "Uses the first matching link instead of the last.").only(WEB),
    switch("sortByLastLinkSegment", "Links", "Sort by the link's last part", false, "Sorts links by the last part of their address (the file name).").only(WEB),
    choice("versionSource", "Web version", "Version from",
        &[("", "Automatic"), ("regex", "The version regex"), ("releaseDate", "The release date"), ("pseudo", "A fingerprint of the file")],
        "Automatic uses the version regex when one is set, else a fingerprint of the file.").only(WEB),
    switch("versionExtractWholePage", "Web version", "Search the whole page", false, "The version regex reads the whole page instead of the chosen link.").only(WEB),
    choice("defaultPseudoVersioningMethod", "Web version", "Fingerprint",
        &[("", "The file's first bytes"), ("ETag", "The server's ETag"), ("APKLinkHash", "The link itself")],
        "How a file without a version is told apart from the last one.").only(WEB_FILE),
    text("releaseDateRegEx", "Web version", "Release date regex", "Last modified: (.*)", "Finds the release date on the page, first near the chosen link.").only(WEB),
    text("releaseDateMatchGroup", "Web version", "Release date match group", "0", "Which group of the expression is the date.").only(WEB),
    text("releaseDateDateFormat", "Web version", "Release date format", "EEE. MMMM d, yyyy - h:mma", "The date's pattern, in the original app's letters (yyyy, MMMM, d, h:mma…). Leave empty for common forms.").only(WEB),
    text("requestHeader", "Requests", "Request headers", "Name: value | Name: value", "Sent with each page and file request, e.g. a User-Agent.").only(WEB_REQ),
    switch("includePrereleases", "Releases", "Include pre-releases", false, "Betas and release candidates count as updates for this app."),
    switch("includeDrafts", "Releases", "Include drafts (GitHub)", false, "Draft releases count too. They are only visible with a token that can see them."),
    switch("fallbackToOlderReleases", "Releases", "Fall back to older releases", true, "When the newest release has no file for this platform, use the newest one that has."),
    switch("stayOneVersionBehind", "Releases", "Stay one version behind", false, "Offer the release before the newest one, for apps whose new versions often need a fix."),
    choice("minimumUpdateAgeDays", "Releases", "Minimum update age",
        &[("", "Use global"), ("0", "None"), ("1", "1 day"), ("3", "3 days"), ("7", "7 days"), ("14", "14 days"), ("30", "30 days")],
        "Releases younger than this are not offered yet. \"Use global\" follows Settings › Updates."),
    text("filterReleaseTitlesByRegEx", "Releases", "Release title filter", "Regular expression", "Only releases whose title matches count. Leave empty for all."),
    switch("invertReleaseTitlesFilter", "Releases", "Invert the title filter", false, "Releases whose title matches are left out instead."),
    text("filterReleaseNotesByRegEx", "Releases", "Release notes filter", "Regular expression", "Only releases whose notes match count. Leave empty for all."),
    switch("invertReleaseNotesFilter", "Releases", "Invert the notes filter", false, "Releases whose notes match are left out instead."),
    choice("sortMethodChoice", "Releases", "Order releases by",
        &[("", "Date"), ("smartname", "Name, numbers as numbers"), ("name", "Name"), ("none", "As the source lists them")],
        "Which release counts as the newest."),
    text("versionExtractionRegEx", "Version", "Version from regex", "Regular expression", "Takes the version from the release tag with this expression. Leave empty to use the tag as it is."),
    text("matchGroupToUse", "Version", "Match group", "0", "Which group of the expression is the version (0 = the whole match)."),
    switch("releaseTitleAsVersion", "Version", "Release title is the version", false, "Uses the release's title instead of its tag."),
    text("apkFilterRegEx", "File", "File filter", "Regular expression", "Only files whose name matches are considered. Leave empty for all."),
    switch("invertAPKFilter", "File", "Invert the file filter", false, "Files whose name matches are left out instead."),
    switch("rememberChosenApk", "File", "Remember the file I pick", true, "After you pick a file in Versions, later releases use the file with the same kind of name."),
];

/// The option's value for display: (switch on, text or choice value).
pub fn app_option_value(settings: &BTreeMap<String, serde_json::Value>, o: &AppOption) -> (bool, String) {
    let v = settings.get(o.key);
    let on = v.and_then(|v| v.as_bool().or_else(|| v.as_str().map(|s| s == "true"))).unwrap_or(o.default_on);
    let s = match v {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        Some(a @ serde_json::Value::Array(_)) => list_option_text(o.key, a).unwrap_or_default(),
        _ => String::new(),
    };
    (on, s)
}

/// A list option's items as one line (see [`LIST_OPTIONS`]).
pub fn list_option_text(key: &str, v: &serde_json::Value) -> Option<String> {
    let (_, field, sep) = LIST_OPTIONS.iter().find(|(k, ..)| *k == key)?;
    let items: Vec<&str> = v.as_array()?.iter().filter_map(|i| i.get(*field)?.as_str()).collect();
    Some(items.join(sep))
}

/// A list option typed as one line, back as upstream's list; an earlier
/// item's other fields (per-step switches) are kept. `None` for other keys.
pub fn list_option_value(key: &str, text: &str, old: Option<&serde_json::Value>) -> Option<serde_json::Value> {
    let (_, field, sep) = LIST_OPTIONS.iter().find(|(k, ..)| *k == key)?;
    let old: Vec<serde_json::Value> = old.and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let items: Vec<serde_json::Value> = text
        .split(sep.trim())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .enumerate()
        .map(|(i, s)| {
            let mut m = old.get(i).and_then(|o| o.as_object().cloned()).unwrap_or_default();
            m.insert(field.to_string(), s.into());
            serde_json::Value::Object(m)
        })
        .collect();
    Some(if items.is_empty() { serde_json::Value::Null } else { serde_json::Value::Array(items) })
}

/// What to save for a new value: `None` removes it (the default).
pub fn app_option_save(o: &AppOption, on: bool, text: &str) -> Option<serde_json::Value> {
    match o.kind {
        "switch" => (on != o.default_on).then_some(serde_json::Value::Bool(on)),
        _ => {
            let t = text.trim();
            if t.is_empty() {
                None
            } else if o.key == "minimumUpdateAgeDays" {
                t.parse::<i64>().ok().map(serde_json::Value::from)
            } else {
                Some(serde_json::Value::String(t.to_string()))
            }
        }
    }
}

/// Global Update options (Settings › Updates), read by the core.
pub const MIN_AGE_HOURS_KEY: &str = "minimumUpdateAgeHours";
pub const MIN_AGE_HOURS_LABEL: &str = "Minimum update age";
pub const REPO_RENAME_KEY: &str = "checkRepoRename";
pub const REPO_RENAME_LABEL: &str = "Check for moved repositories";

/// "Off", "4 hours", "1 day", "2 days", "4 days".
pub fn min_age_hours_label(h: i64) -> String {
    match h {
        n if n < 1 => "Off".into(),
        n if n % 24 == 0 => health_unit(n / 24, "days"),
        n => health_unit(n, "hours"),
    }
}

/// "Off", "1 day", "30 days".
pub fn health_unit(n: i64, unit: &str) -> String {
    if n < 1 {
        "Off".into()
    } else if n == 1 {
        format!("1 {}", unit.strip_suffix('s').unwrap_or(unit))
    } else {
        format!("{n} {unit}")
    }
}

/// A numeric check's global value (its default when unset).
pub fn health_number(ui: &BTreeMap<String, serde_json::Value>, c: &HealthCheck) -> i64 {
    let def = match c.default {
        HealthDefault::Number(n) => n,
        HealthDefault::Bool(b) => i64::from(b),
    };
    ui.get(c.global).and_then(|v| v.as_i64()).unwrap_or(def)
}

/// An on/off check's global value (its default when unset).
pub fn health_bool(ui: &BTreeMap<String, serde_json::Value>, c: &HealthCheck) -> bool {
    let def = matches!(c.default, HealthDefault::Bool(true));
    ui.get(c.global).and_then(|v| v.as_bool()).unwrap_or(def)
}

/// The per-app choices for `c`: (value saved, label); "" = use global.
pub fn health_override_choices(ui: &BTreeMap<String, serde_json::Value>, c: &HealthCheck) -> Vec<(String, String)> {
    let global = if c.options.is_empty() {
        if health_bool(ui, c) { "on".to_string() } else { "off".to_string() }
    } else {
        health_unit(health_number(ui, c), c.unit)
    };
    let mut v = vec![(String::new(), format!("Use global ({global})")), ("off".into(), "Off".into())];
    if c.options.is_empty() {
        v.push(("on".into(), "On".into()));
    } else {
        v.extend(c.options.iter().filter(|n| **n > 0).map(|n| (n.to_string(), health_unit(*n, c.unit))));
    }
    v
}

/// The per-app override saved for `c` on `app` ("" when none).
pub fn health_override(app: &App, c: &HealthCheck) -> String {
    match app.settings.get(c.per_app) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        Some(serde_json::Value::Bool(b)) => if *b { "on".into() } else { "off".into() },
        _ => String::new(),
    }
}

// ----------------------------------------------------- source-specific ---

/// A token Settings › Source-specific offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SourceToken {
    /// Credential Manager target (`github-creds`, …).
    pub key: &'static str,
    pub name: &'static str,
    pub note: &'static str,
    pub help: &'static str,
    /// Only GitHub can be tested (rate-limit endpoint).
    pub testable: bool,
}

pub const SOURCE_TOKENS: [SourceToken; 3] = [
    SourceToken { key: "github-creds", name: "GitHub access token", testable: true,
        note: "Raises GitHub's limits from 60 to 5,000 requests an hour, and searches from 10 to 30 a minute, so Find repo runs about 3× faster. For public repos, a fine-grained token with no permissions is enough.",
        help: "https://github.com/settings/personal-access-tokens/new" },
    SourceToken { key: "gitlab-creds", name: "GitLab access token", testable: false,
        note: "For gitlab.com apps (only needed for private projects or heavy use). A read_api scope is enough.",
        help: "https://docs.gitlab.com/user/profile/personal_access_tokens/#create-a-personal-access-token" },
    SourceToken { key: "forgejo-creds", name: "Codeberg access token", testable: false,
        note: "For codeberg.org apps only; other Forgejo sites never get it. Only needed for private repos or heavy use.",
        help: "https://forgejo.org/docs/latest/user/api-usage/#authentication" },
];

pub const SOURCES_INTRO: &str = "Tokens are kept in Windows Credential Manager, not in your apps file, and each is only sent to its own site.";
pub const PROXY_NOTE: &str = "Sends GitHub requests through a mirror, for networks that block GitHub. While it is set, the GitHub token isn't sent, since the proxy would see it.";

pub fn token_is_set(s: &crate::sources::config::SourceConfigView, key: &str) -> bool {
    match key {
        "github-creds" => s.github_token_set,
        "gitlab-creds" => s.gitlab_token_set,
        "forgejo-creds" => s.forgejo_token_set,
        _ => false,
    }
}

/// The Test button's answer.
pub fn rate_limit_text(r: &crate::sources::config::RateLimit, typed: bool) -> String {
    let reset = chrono::DateTime::from_timestamp(r.core_reset, 0)
        .map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string())
        .unwrap_or_default();
    let n = |x: u64| {
        let s = x.to_string();
        let mut out = String::new();
        for (i, ch) in s.chars().enumerate() {
            if i > 0 && (s.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(ch);
        }
        out
    };
    format!(
        "{}: {} of {} requests left this hour (refills {reset}), searches {}/{} a minute.{}",
        if r.authenticated { "Works" } else { "No token" },
        n(r.core_remaining),
        n(r.core_limit),
        r.search_remaining,
        r.search_limit,
        if typed { " Not saved yet." } else { "" }
    )
}

// ------------------------------------------------------------ versions ---

pub const ROLLBACK_INSTALLER: &str = "Some installers refuse to install an older version over a newer one, so you may need to uninstall first (Discoverium never uninstalls anything).";
pub const ROLLBACK_SETTINGS: &str = "Settings saved by the newer version may not work in the older one.";
pub const RUN_INSTALLER_TIP: &str = "Opens the installer. Discoverium doesn't install or uninstall anything by itself.";
pub const ABOUT_TEXT: &str = "Discoverium for desktop: tracks apps' releases on GitHub, GitLab, Codeberg, SourceForge, SourceHut, itch.io, Jenkins and any web page, from Discoverium and Obtainium.";
pub const ABOUT_CREDITS: &str = "Part of the built-in app list comes from Chris Titus Tech's WinUtil (MIT licence); see THIRD-PARTY-NOTICES.md.";
pub const ABOUT_NOTE: &str = "Settings are saved with your apps and apply right away.";

/// "Held at 1.2: no update badge, …".
pub fn held_text(installed: Option<&str>) -> String {
    format!("Held at {}: no update badge, and \"With updates\" / \"Update selected\" skip it.", installed.unwrap_or("this version"))
}

/// The download line under "Downloaded <version>".
pub fn checksum_text(verified: Option<bool>) -> &'static str {
    if verified == Some(true) { "✔ Checksum verified against the release" } else { "The release publishes no checksum, so it couldn't be verified" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn app_options_save_only_changes_and_read_back() {
        let opt = |k: &str| APP_OPTIONS.iter().find(|o| o.key == k).unwrap();
        let fallback = opt("fallbackToOlderReleases");
        assert!(fallback.default_on);
        assert_eq!(app_option_save(fallback, true, ""), None, "the default is saved as no value");
        assert_eq!(app_option_save(fallback, false, ""), Some(false.into()));
        let days = opt("minimumUpdateAgeDays");
        assert_eq!(app_option_save(days, false, " 3 "), Some(3.into()), "days are a number");
        assert_eq!(app_option_save(days, false, ""), None);
        let name = opt("appName");
        assert_eq!(app_option_save(name, false, "  My app "), Some("My app".into()));
        let mut saved = BTreeMap::new();
        assert_eq!(app_option_value(&saved, fallback), (true, String::new()));
        saved.insert("fallbackToOlderReleases".to_string(), "false".into());
        saved.insert("minimumUpdateAgeDays".to_string(), 3.into());
        assert_eq!(app_option_value(&saved, fallback).0, false, "upstream saves some switches as text");
        assert_eq!(app_option_value(&saved, days).1, "3");
        let src: Vec<(&str, &str)> = crate::sources::choices();
        assert_eq!(&SOURCE_CHOICES[1..], &src[..], "Override source lists every source");
        let steps = list_option_value("intermediateLink", "a/ → b/$", Some(&json!([{"customLinkFilterRegex": "x", "skipSort": true}]))).unwrap();
        assert_eq!(steps, json!([{"customLinkFilterRegex": "a/", "skipSort": true}, {"customLinkFilterRegex": "b/$"}]));
        assert_eq!(list_option_text("intermediateLink", &steps).unwrap(), "a/ → b/$");
        assert_eq!(list_option_value("requestHeader", " ", None), Some(serde_json::Value::Null));
        assert!(opt("customLinkFilterRegex").applies_to("HTML") && !opt("customLinkFilterRegex").applies_to("GitHub"));
        let keys: BTreeSet<_> = APP_OPTIONS.iter().map(|o| o.key).collect();
        assert_eq!(keys.len(), APP_OPTIONS.len(), "keys are unique");
        assert!(APP_OPTIONS.iter().all(|o| !o.help.is_empty()), "every option has help");
    }

    fn ui(v: serde_json::Value) -> BTreeMap<String, serde_json::Value> {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn styles_default_and_combine_with_themes() {
        let plain = look(&ui(json!({})), true);
        assert_eq!(plain.style.key, "default");
        assert_eq!(plain.palette, DARK);
        // Material: tonal colors from the saved accent, roomier buttons.
        let m = look(&ui(json!({"style": "material", "accent": "#1fa19a"})), true);
        assert_eq!(m.style.key, "material");
        assert_ne!(m.palette.bg, DARK.bg);
        // Primary is the accent's tone 80 on dark (tone 40 on light).
        assert_eq!(m.accent, m.roles.primary);
        assert!((lch(&m.accent).0 - 80.0).abs() < 1.5);
        let light = look(&ui(json!({"style": "material", "accent": "#1fa19a", "theme": "light"})), true);
        assert!((lch(&light.roles.primary).0 - 40.0).abs() < 1.5);
        assert!((lch(&light.roles.surface).0 - 98.0).abs() < 1.5);
        // Every style shares the sizes; only Compact changes them.
        for s in ["default", "material", "liquid", "redmond"] {
            let l = look(&ui(json!({"style": s})), true);
            assert_eq!(l.scale, SCALE);
            assert_eq!(l.density, NORMAL);
            assert_eq!(look(&ui(json!({"style": s, "compact": true})), true).scale, SCALE_COMPACT);
        }
        let mut old = ui(json!({"style": "macos"}));
        assert!(migrate_style(&mut old));
        assert_eq!(style_key(&old), "liquid");
        assert!(!migrate_style(&mut old));
        assert_eq!(look(&ui(json!({})), true).color, "minimal");
        let v = look(&ui(json!({"color": "vibrant"})), true);
        assert_eq!((v.color, v.color_use.status), ("vibrant", true));
        assert_eq!(look(&ui(json!({"color": "vibrant", "theme": "contrast"})), true).color_use, ColorUse::default());
        let c = look(&ui(json!({"color": "custom", "color_icons": true})), true);
        assert_eq!((c.color, c.color_use.icons, c.color_use.status), ("custom", true, false));
        // Flags count only under Custom.
        assert!(!look(&ui(json!({"color_icons": true})), true).color_use.icons);
        let pick = color_choose(&ui(json!({"color": "vibrant"})), "custom");
        assert_eq!((pick["color"].as_str(), pick["color_header"].as_bool()), (Some("custom"), Some(true)));
        assert!(color_choose(&ui(json!({"color": "vibrant"})), "minimal")["color"].is_null());
        let mut old = ui(json!({"colour": "vibrant"}));
        assert!(migrate_color(&mut old));
        assert_eq!((color_mode(&old), old.contains_key("colour")), ("vibrant", false));
        let mut old = ui(json!({"colour_tags": true, "colour_danger": true}));
        assert!(migrate_color(&mut old));
        assert_eq!(color_use(&old), ColorUse { controls: true, icons: false, status: true, header: false });
        assert!(!migrate_color(&mut old));
        assert_eq!(tag_hue("Games"), tag_hue("games"));
        assert_ne!(tag_hue("games"), tag_hue("media"));
        let win = look(&ui(json!({"style": "redmond", "theme": "dark"})), true);
        assert_eq!((win.palette.bg, win.style.backdrop, win.style.radius), ("#202020", "mica", 4.0));
        assert_eq!(look(&ui(json!({"style": "material", "accent": "#1fa19a"})), true).palette.bg, m.palette.bg);
        // No accent saved: the style's own.
        assert_eq!(look(&ui(json!({"style": "macos", "theme": "light"})), true).accent, "#007aff");
        // Other themes keep their colors, but take the shapes.
        let oled = look(&ui(json!({"style": "material", "theme": "oled"})), true);
        assert_eq!(oled.palette, OLED);
        assert!(oled.style.pill_buttons);
    }

    #[test]
    fn glass_only_where_allowed() {
        let mac = look(&ui(json!({"style": "macos"})), true);
        assert!(mac.style.chrome_alpha < 1.0);
        assert_eq!(mac.style.backdrop, "glass");
        let solid = look_env(&ui(json!({"style": "macos"})), true, false);
        assert_eq!(solid.style.chrome_alpha, 1.0);
        assert_eq!(solid.style.backdrop, "none");
        let hc = look(&ui(json!({"style": "macos", "theme": "contrast"})), true);
        assert_eq!(hc.style.chrome_alpha, 1.0);
    }

    fn set(ts: &[&str]) -> BTreeSet<String> {
        ts.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn look_resolves_theme_accent_and_contrast() {
        let mut ui = BTreeMap::new();
        assert_eq!(look(&ui, true).theme, "dark");
        assert_eq!(look(&ui, false).theme, "light");
        ui.insert("theme".into(), json!("contrast"));
        let l = look(&ui, false);
        assert_eq!((l.theme, l.accent.as_str(), l.on_accent), ("contrast", "#ffd400", "#000000"));
        ui.insert("accent".into(), json!("#3B82F6"));
        ui.insert("compact".into(), json!(true));
        let l = look(&ui, false);
        assert_eq!(l.accent, "#3b82f6");
        assert_eq!(l.on_accent, "#000000");
        assert_eq!(on_accent("#1f3a93"), "#ffffff");
        assert_eq!(l.density, COMPACT);
        ui.insert("theme".into(), json!("light"));
        assert_eq!(look(&ui, true).accent_text, mix("#3b82f6", "#000000", 0.3));
    }

    #[test]
    fn show_chips() {
        let mut a = crate::service::app_from_url("https://github.com/a/b", crate::target::Os::Windows).unwrap();
        assert_eq!(app_show_keys(&a, false, false), vec!["notinstalled"]);
        a.installed_version = Some("1".into());
        a.latest_version = "2".into();
        a.consecutive_failed_checks = 1;
        assert_eq!(app_show_keys(&a, true, true), vec!["update", "failed", "health"]);
        let picked = show_toggle(&[], "update");
        assert!(show_passes(&picked, &["update"]));
        assert!(!show_passes(&picked, &["current"]));
        assert!(show_passes(&show_toggle(&picked, "update"), &["current"]), "none picked shows all");
        let keys = [vec!["update"], vec!["current", "held"], vec!["update"]];
        assert_eq!(show_counts(&SHOW_APPS, keys.iter().map(|k| k.as_slice())), vec![2, 1, 0, 1, 0, 0]);
    }

    #[test]
    fn tag_row() {
        let items = [set(&["media", "streaming"]), set(&["game"]), set(&[]), set(&["media"])];
        let info = tag_counts(items.iter());
        assert_eq!(info.untagged, 1);
        assert_eq!(info.counts[0], ("media".to_string(), 2));
        let all = tags_select_all(&info);
        assert!(!all.match_all && all.untagged);
        assert!(items.iter().all(|t| all.matches(t)), "All shows everything");
        let none = tags_select_none(&TagFilter { match_all: true, ..all.clone() });
        assert!(none.match_all && !tag_filter_active(&none));
        let many = TagCounts { counts: (0..30).map(|i| (format!("t{i:02}"), 30 - i)).collect(), untagged: 0 };
        let f = TagFilter { tags: set(&["t29"]), ..Default::default() };
        assert_eq!(visible_tags(&many, &f, TAG_ROW_LIMIT, false).len(), 25, "first 24 plus the picked one");
        assert_eq!(visible_tags(&many, &f, TAG_ROW_LIMIT, true).len(), 30);
        assert_eq!(selection_text(2, 319), "2 selected, 319 hidden");
        assert_eq!(selection_text(2, 0), "2 selected");
    }

    #[test]
    fn settings_pane() {
        let mut ui = BTreeMap::new();
        assert_eq!(settings_section(&ui), "updates");
        ui.insert("settings_section".into(), json!("health"));
        assert_eq!(settings_section(&ui), "health");
        ui.insert("settings_section".into(), json!("gone"));
        assert_eq!(settings_section(&ui), "updates");
        assert!(!settings_collapsed(&ui, 1200.0));
        assert!(settings_collapsed(&ui, 700.0), "narrow windows collapse without saving");
        for s in SETTINGS_SECTIONS {
            assert!(!icon_svg_paths(s.icon).is_empty(), "{} has an icon", s.key);
        }
    }

    /// Tauri paints its first frame from CSS in index.html (before any
    /// command can answer); this keeps those colors equal to the palettes.
    #[test]
    fn tauri_css_matches_the_palettes() {
        let html = include_str!("../../app-tauri/ui/index.html");
        let full = |h: &str| {
            let h = h.trim().to_lowercase();
            if h.len() == 4 { format!("#{0}{0}{1}{1}{2}{2}", &h[1..2], &h[2..3], &h[3..4]) } else { h }
        };
        for key in ["dark", "light", "oled", "contrast", "warm"] {
            let start = html.find(&format!("[data-theme=\"{key}\"] {{")).or_else(|| (key == "dark").then(|| html.find(":root, [data-theme=\"dark\"] {")).flatten()).unwrap_or_else(|| panic!("no CSS for {key}"));
            let block = &html[start..start + html[start..].find('}').unwrap()];
            let var = |name: &str| {
                let at = block.find(&format!("--{name}:")).unwrap_or_else(|| panic!("{key}: no --{name}"));
                full(block[at + name.len() + 3..].split(';').next().unwrap())
            };
            let p = palette(key);
            let want = [
                ("bg", p.bg), ("surface", p.surface), ("raised", p.raised), ("btn", p.btn), ("btn-hover", p.btn_hover),
                ("input", p.input), ("border", p.border), ("line", p.line), ("line-strong", p.line_strong), ("text", p.text),
                ("muted", p.muted), ("heading", p.heading), ("danger-border", p.danger_border), ("danger-text", p.danger_text),
                ("warn-bg", p.warn_bg), ("warn-text", p.warn_text),
            ];
            for (name, value) in want {
                assert_eq!(var(name), value, "{key} --{name}");
            }
            assert!(html.contains(&format!("{key}: \"{}\"", p.accent)), "{key} accent");
        }
    }

    /// The same cases ui/tests/filters.test.mjs runs, so Tauri's tag
    /// matching and the core's can't drift apart.
    #[test]
    fn shared_tag_filter_vectors() {
        let raw = include_str!("../../app-tauri/ui/tests/tag-filter-vectors.json");
        let v: serde_json::Value = serde_json::from_str(raw).unwrap();
        for case in v.as_array().unwrap() {
            let f = TagFilter {
                tags: case["filter"]["tags"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect(),
                match_all: case["filter"]["match_all"].as_bool().unwrap(),
                untagged: case["filter"]["untagged"].as_bool().unwrap(),
            };
            let tags: BTreeSet<String> = case["tags"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect();
            assert_eq!(f.matches(&tags), case["matches"].as_bool().unwrap(), "{case}");
        }
    }
}
