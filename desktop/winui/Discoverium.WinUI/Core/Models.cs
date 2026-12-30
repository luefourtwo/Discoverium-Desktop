using Microsoft.UI.Xaml;

namespace Discoverium.WinUI.Core;

// The shapes discoverium-ffi returns (snake_case in JSON). The core works out
// every value; these only carry them to the pages.

public sealed class AppRow
{
    public string Url { get; set; } = "";
    public string Os { get; set; } = "";
    public string Name { get; set; } = "";
    public string Author { get; set; } = "";
    public string Platform { get; set; } = "";
    public string Installed { get; set; } = "";
    public string Latest { get; set; } = "";
    public bool Update { get; set; }
    public bool Held { get; set; }
    public bool Current { get; set; }
    public bool CanDownload { get; set; }
    public string Failure { get; set; } = "";
    public List<string> Tags { get; set; } = [];
    public string Group { get; set; } = "";
    public List<string> Show { get; set; } = [];

    // For binding.
    public Visibility UpdateBadge => Update ? Visibility.Visible : Visibility.Collapsed;
    public Visibility FailureLine => Failure.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
    public string Initial => Name.Length > 0 ? Name[..1].ToUpperInvariant() : "?";
    public string VersionLine => Installed.Length == 0 ? Latest : Latest.Length == 0 ? Installed : $"{Installed} → {Latest}";
}

public sealed class ShowChip
{
    public string Key { get; set; } = "";
    public string Label { get; set; } = "";
    public string Tip { get; set; } = "";
}

public sealed class AppsPageData
{
    public List<AppRow> Apps { get; set; } = [];
    public List<ShowChip> Show { get; set; } = [];
    public int Busy { get; set; }
    public string Status { get; set; } = "";
}

public sealed class SettingRow
{
    public string Key { get; set; } = "";
    /// <summary>"toggle" or "choice".</summary>
    public string Kind { get; set; } = "";
    public string Label { get; set; } = "";
    public string Help { get; set; } = "";
    public bool On { get; set; }
    public List<string> Choices { get; set; } = [];
    public int Index { get; set; }
    public bool Enabled { get; set; } = true;
    public string Note { get; set; } = "";
    /// <summary>For "swatches": the saved value.</summary>
    public string Value { get; set; } = "";
}

public sealed class SettingGroup
{
    public string Heading { get; set; } = "";
    public List<SettingRow> Rows { get; set; } = [];
}

public sealed class SettingsPageData
{
    public string Title { get; set; } = "";
    public List<SettingGroup> Groups { get; set; } = [];
}

public sealed class StyleInfo
{
    public string Key { get; set; } = "";
    public string Name { get; set; } = "";
    public string Note { get; set; } = "";
}
