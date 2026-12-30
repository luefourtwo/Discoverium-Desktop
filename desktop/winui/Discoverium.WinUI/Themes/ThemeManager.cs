using System.Text.Json.Nodes;
using Discoverium.WinUI.Core;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Windows.UI;

namespace Discoverium.WinUI.Themes;

/// <summary>
/// Applies a style (Default, Material, Liquid, Redmond) and theme.
///
/// Two layers, as in Slint and Tauri:
///  1. The look from the core: colors, accent, radii and the spacing scale.
///     They are written into resources here, so every style uses the same sizes
///     and nothing moves when the style changes.
///  2. Themes/&lt;Style&gt;.xaml: what WinUI can't take as a value, such as control
///     templates (Material's filled switches, Redmond's flat buttons).
///
/// WinUI reads resources when a control loads, so after a change the window
/// reloads its page (see MainWindow.ApplyLook).
/// </summary>
public static class ThemeManager
{
    private static ResourceDictionary? _sharedDictionary;
    private static ResourceDictionary? _styleDictionary;
    private static readonly ResourceDictionary Tokens = new();

    public static string Style { get; private set; } = "default";
    public static JsonNode? Look { get; private set; }

    /// <summary>The saved look (Settings › Appearance). `windowsDark`: how Windows is set, for "Follow Windows".</summary>
    public static void Apply(CoreClient core, bool windowsDark)
    {
        Look = core.Call("look", new { dark = windowsDark });
        if (Look is null) return;
        Style = Look["style"]?["key"]?.GetValue<string>() ?? "default";

        // The order matters: Shared.xaml and the style read the tokens when they
        // load, so both are loaded again after the tokens change.
        var res = Application.Current.Resources.MergedDictionaries;
        foreach (var d in new[] { _sharedDictionary, _styleDictionary })
            if (d is not null) res.Remove(d);
        WriteTokens(Look);
        if (!res.Contains(Tokens))
            res.Add(Tokens);
        _sharedDictionary = new ResourceDictionary { Source = new Uri("ms-appx:///Themes/Shared.xaml") };
        _styleDictionary = new ResourceDictionary { Source = new Uri($"ms-appx:///Themes/{Pascal(Style)}.xaml") };
        res.Add(_sharedDictionary);
        res.Add(_styleDictionary);
    }

    public static bool IsDark => Look?["palette"]?["dark"]?.GetValue<bool>() ?? true;

    /// <summary>What decides the look: when it changes, the window reloads its page.</summary>
    public static string Fingerprint(CoreClient core, bool windowsDark)
    {
        var l = core.Call("look", new { dark = windowsDark });
        return $"{l?["style"]?["key"]}|{l?["theme"]}|{l?["accent"]}|{l?["compact"]}";
    }

    private static void WriteTokens(JsonNode look)
    {
        var p = look["palette"]!;
        var st = look["style"]!;
        var sc = look["scale"]!;
        var roles = look["roles"]!;
        bool material = st["key"]?.GetValue<string>() == "material";

        void Brush(string key, string? hex) { if (hex is not null) Tokens[key] = new SolidColorBrush(Parse(hex)); }
        string? S(JsonNode n, string k) => n[k]?.GetValue<string>();
        double D(JsonNode n, string k) => n[k]?.GetValue<double>() ?? 0;

        // Colors (Material takes its surfaces from the color roles).
        Brush("DscBg", material ? S(roles, "surface") : S(p, "bg"));
        Brush("DscSurface", material ? S(roles, "surface_container") : S(p, "surface"));
        Brush("DscRaised", material ? S(roles, "surface_low") : S(p, "raised"));
        Brush("DscText", material ? S(roles, "on_surface") : S(p, "text"));
        Brush("DscMuted", material ? S(roles, "on_surface_variant") : S(p, "muted"));
        Brush("DscLine", material ? S(roles, "outline_variant") : S(p, "line"));
        Brush("DscBorder", S(p, "border"));
        Brush("DscAccent", S(look, "accent"));
        Brush("DscOnAccent", S(look, "on_accent"));
        Brush("DscAccentText", S(look, "accent_text"));
        Brush("DscDangerText", S(p, "danger_text"));
        Brush("DscTonal", S(roles, "secondary_container"));
        Brush("DscOnTonal", S(roles, "on_secondary_container"));
        // The accent WinUI's own controls use (switches, selection, focus).
        if (S(look, "accent") is string accent)
        {
            var c = Parse(accent);
            Tokens["SystemAccentColor"] = c;
            Tokens["SystemAccentColorLight1"] = c;
            Tokens["SystemAccentColorLight2"] = c;
            Tokens["SystemAccentColorDark1"] = c;
            Tokens["SystemAccentColorDark2"] = c;
        }

        // Shapes: WinUI's own radius keys, so its controls follow the style.
        Tokens["ControlCornerRadius"] = new CornerRadius(D(st, "radius"));
        Tokens["OverlayCornerRadius"] = new CornerRadius(D(st, "radius_card"));
        Tokens["DscCardRadius"] = new CornerRadius(D(st, "radius_card"));
        Tokens["DscChipRadius"] = new CornerRadius(D(st, "radius_chip"));

        // Sizes: the shared scale (the same in every style).
        double xs = D(sc, "space_xs"), gap = D(sc, "gap"), m = D(sc, "space_m"), pad = D(sc, "pad"), sec = D(sc, "section_gap");
        Tokens["DscSpaceXs"] = xs;
        Tokens["DscGap"] = gap;
        Tokens["DscSpaceM"] = m;
        Tokens["DscPad"] = pad;
        Tokens["DscSectionGap"] = sec;
        Tokens["DscRowPadding"] = new Thickness(pad, m, pad, m);
        Tokens["DscPagePadding"] = new Thickness(pad * 2, sec, pad * 2, sec);
        Tokens["DscTitleMargin"] = new Thickness(0, 0, 0, sec);
        Tokens["DscHeadingMargin"] = new Thickness(0, sec, 0, gap);
        Tokens["DscChipPadding"] = new Thickness(m, 0, m, 0);
        Tokens["DscFontSmall"] = D(sc, "font_small");
        Tokens["DscFontBody"] = D(sc, "font_body");
        Tokens["DscFontTitle"] = D(sc, "font_title");
        Tokens["DscFontPageTitle"] = D(sc, "font_page_title");
        Tokens["DscRowHeight"] = D(sc, "row");
        Tokens["DscSettingRow"] = D(sc, "row_setting");
        Tokens["DscSettingRowDesc"] = D(sc, "row_setting_desc");
        Tokens["DscControlSmall"] = D(sc, "control_small");
        Tokens["DscIcon"] = D(sc, "icon");
        Tokens["DscIconLarge"] = D(sc, "icon_large");
        // Apps columns, on the scale (the same widths as Slint's; see docs/spacing-audit.md).
        Tokens["DscColIcon"] = new GridLength(D(sc, "icon_large"));
        Tokens["DscColAppMin"] = pad * 10.5;
        Tokens["DscColPlatform"] = new GridLength(pad * 4);
        Tokens["DscColInstalled"] = new GridLength(pad * 6.5);
        Tokens["DscColLatest"] = new GridLength(pad * 9);
    }

    private static string Pascal(string s) => s.Length == 0 ? "Default" : char.ToUpperInvariant(s[0]) + s[1..];

    /// <summary>"#rrggbb" or "#rrggbbaa".</summary>
    public static Color Parse(string hex)
    {
        var h = hex.TrimStart('#');
        byte B(int i) => Convert.ToByte(h.Substring(i, 2), 16);
        return h.Length switch
        {
            6 => ColorHelper.FromArgb(255, B(0), B(2), B(4)),
            8 => ColorHelper.FromArgb(B(6), B(0), B(2), B(4)),
            _ => Colors.Magenta,
        };
    }
}
