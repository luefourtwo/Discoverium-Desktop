using CommunityToolkit.WinUI.Controls;
using Discoverium.WinUI.Core;
using Discoverium.WinUI.Themes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Navigation;

namespace Discoverium.WinUI.Pages;

/// <summary>
/// A Settings page as the core describes it. Navigate with the core command
/// that describes it ("updates_page", "appearance_page").
///
/// When the core reports a change, the controls are updated where they are,
/// not rebuilt: rebuilding while a click or a drop-down is still under way is
/// what lost clicks before.
/// </summary>
public sealed partial class SettingsPage : Page
{
    private string _command = "updates_page";
    private string _shape = "";
    private bool _filling;
    private readonly Dictionary<string, (SettingsCard Card, FrameworkElement Control)> _rows = [];

    public SettingsPage()
    {
        InitializeComponent();
    }

    protected override void OnNavigatedTo(NavigationEventArgs e)
    {
        if (e.Parameter is string command) _command = command;
        App.Core.Changed += OnCoreChanged;
        Fill();
    }

    protected override void OnNavigatedFrom(NavigationEventArgs e) => App.Core.Changed -= OnCoreChanged;

    private void OnCoreChanged() => DispatcherQueue.TryEnqueue(Fill);

    // A scroll viewer that scrolls sideways offers its content endless width, so
    // the page is given the window's width itself: at most 1000 px for reading,
    // and never under 320 px (below that it scrolls sideways).
    private void OnScrollerSized(object sender, SizeChangedEventArgs e) =>
        Body.Width = Math.Clamp(e.NewSize.Width, 320, 1000);

    private void Fill()
    {
        var page = App.Core.Get<SettingsPageData>(_command);
        // What the page is made of: if only values changed, update in place.
        var shape = string.Join("|", page.Groups.SelectMany(g => g.Rows.Select(r => $"{g.Heading}/{r.Key}/{r.Kind}/{string.Join(",", r.Choices)}")));
        _filling = true;
        try
        {
            if (shape != _shape)
            {
                Build(page);
                _shape = shape;
            }
            else
            {
                foreach (var row in page.Groups.SelectMany(g => g.Rows))
                    Update(row);
            }
        }
        finally
        {
            _filling = false;
        }
    }

    private void Build(SettingsPageData page)
    {
        Title.Text = page.Title;
        Groups.Children.Clear();
        _rows.Clear();
        var res = Application.Current.Resources;
        foreach (var g in page.Groups)
        {
            Groups.Children.Add(new TextBlock { Text = g.Heading, Style = (Style)res["DscGroupHeading"] });
            // Cards in a group sit 4 px apart, as in PowerToys.
            var cards = new StackPanel { Spacing = (double)res["DscSpaceXs"] };
            foreach (var row in g.Rows)
                cards.Children.Add(Card(row));
            Groups.Children.Add(cards);
        }
    }

    private SettingsCard Card(SettingRow row)
    {
        // The help text is the card's description (PowerToys shows it under the
        // title), with the row's note after it.
        var description = string.Join(" ", new[] { row.Help, row.Note }.Where(s => s.Length > 0));
        var card = new SettingsCard
        {
            Header = row.Label,
            IsEnabled = row.Enabled,
            MinHeight = (double)Application.Current.Resources[description.Length > 0 ? "DscSettingRowDesc" : "DscSettingRow"],
        };
        if (description.Length > 0)
            card.Description = description;
        FrameworkElement control = row.Kind switch
        {
            "toggle" => Toggle(row),
            "swatches" => Swatches(row),
            _ => Choice(row),
        };
        card.Content = control;
        _rows[row.Key] = (card, control);
        Update(row);
        return card;
    }

    private ToggleSwitch Toggle(SettingRow row)
    {
        var sw = new ToggleSwitch { OnContent = "", OffContent = "", MinWidth = 0 };
        sw.Toggled += (_, _) => { if (!_filling) Set("set_toggle", new { key = row.Key, on = sw.IsOn }); };
        return sw;
    }

    private ComboBox Choice(SettingRow row)
    {
        var box = new ComboBox { ItemsSource = row.Choices, MinWidth = 160 };
        box.SelectionChanged += (_, _) => { if (!_filling && box.SelectedIndex >= 0) Set("set_choice", new { key = row.Key, index = box.SelectedIndex }); };
        return box;
    }

    /// <summary>Round color buttons; the picked one has a ring.</summary>
    private FrameworkElement Swatches(SettingRow row)
    {
        var panel = new Controls.WrapPanel { Spacing = (double)Application.Current.Resources["DscGap"], LineSpacing = (double)Application.Current.Resources["DscGap"] };
        foreach (var hex in row.Choices)
        {
            var b = new Button
            {
                Width = 28, Height = 28, Padding = new Thickness(0), CornerRadius = new CornerRadius(14),
                Background = new SolidColorBrush(ThemeManager.Parse(hex)), Tag = hex,
            };
            ToolTipService.SetToolTip(b, hex);
            b.Click += (_, _) => Set("set_accent", new { hex });
            panel.Children.Add(b);
        }
        return panel;
    }

    private void Update(SettingRow row)
    {
        if (!_rows.TryGetValue(row.Key, out var r)) return;
        r.Card.IsEnabled = row.Enabled;
        switch (r.Control)
        {
            case ToggleSwitch sw when sw.IsOn != row.On:
                sw.IsOn = row.On;
                break;
            case ComboBox box when box.SelectedIndex != row.Index:
                box.SelectedIndex = row.Index;
                break;
            case Controls.WrapPanel panel:
                var picked = row.Value.Length > 0 ? row.Value : row.Choices.FirstOrDefault() ?? "";
                foreach (var b in panel.Children.OfType<Button>())
                {
                    var on = string.Equals(b.Tag as string, picked, StringComparison.OrdinalIgnoreCase);
                    b.BorderThickness = new Thickness(on ? 3 : 1);
                    b.BorderBrush = (Brush)Application.Current.Resources[on ? "DscText" : "DscLine"];
                }
                break;
        }
    }

    private void Set(string command, object args)
    {
        try
        {
            App.Core.Send(command, args);
        }
        catch (CoreException e)
        {
            Problem.Message = e.Message;
            Problem.IsOpen = true;
            _shape = "";
            Fill();
        }
    }
}
