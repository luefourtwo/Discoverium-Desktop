using System.Text.Json;
using Discoverium.WinUI.Core;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Navigation;

namespace Discoverium.WinUI.Pages;

/// <summary>The Apps list: the core's rows, the Show chips and Check.</summary>
public sealed partial class AppsPage : Page
{
    // Below these the whole page scrolls instead of squeezing further. 480 tall
    // keeps room for several rows; the list also scrolls on its own.
    private const double MinContentWidth = 320, MinContentHeight = 480;
    // Layout breakpoints (the page's width, without the navigation pane).
    private const double Wide = 860, Medium = 520;

    private string _show = "";
    private string _lastAnswer = "";
    private string _layout = "";
    private AppsPageData _data = new();

    public AppsPage()
    {
        InitializeComponent();
    }

    protected override void OnNavigatedTo(NavigationEventArgs e)
    {
        App.Core.Changed += OnCoreChanged;
        Reload();
    }

    protected override void OnNavigatedFrom(NavigationEventArgs e) => App.Core.Changed -= OnCoreChanged;

    // The core calls this on a worker thread, often (every step of a check).
    private void OnCoreChanged() => DispatcherQueue.TryEnqueue(Reload);

    private void Reload()
    {
        var answer = App.Core.Call("apps");
        var text = answer?.ToJsonString() ?? "";
        // Nothing new: leave the page alone, so a click under way isn't lost.
        if (text == _lastAnswer) return;
        _lastAnswer = text;
        _data = answer.Deserialize<AppsPageData>(CoreClient.Json) ?? new();
        Status.Text = _data.Busy > 0 ? $"Checking… {_data.Status}" : _data.Status;
        ShowChips();
        ShowRows();
    }

    private void ShowRows() =>
        List.ItemsSource = _show == "" ? _data.Apps : _data.Apps.Where(a => a.Show.Contains(_show)).ToList();

    /// <summary>Chips are rebuilt only when their labels change; otherwise only which one is on.</summary>
    private void ShowChips()
    {
        var chips = new List<(string Key, string Text, string Tip)> { ("", $"All  {_data.Apps.Count}", "") };
        chips.AddRange(_data.Show.Select(c => (c.Key, $"{c.Label}  {_data.Apps.Count(a => a.Show.Contains(c.Key))}", c.Tip)));
        var same = Chips.Children.Count == chips.Count
            && Chips.Children.OfType<ToggleButton>().Zip(chips).All(p => (string)p.First.Content == p.Second.Text);
        if (!same)
        {
            Chips.Children.Clear();
            foreach (var (key, text, tip) in chips)
            {
                var chip = new ToggleButton { Content = text, Tag = key, Style = (Style)Application.Current.Resources["DscChip"] };
                if (tip.Length > 0) ToolTipService.SetToolTip(chip, tip);
                chip.Click += (_, _) => { _show = key; MarkChips(); ShowRows(); };
                Chips.Children.Add(chip);
            }
        }
        MarkChips();
    }

    private void MarkChips()
    {
        foreach (var chip in Chips.Children.OfType<ToggleButton>())
            chip.IsChecked = (string)chip.Tag == _show;
    }

    /// <summary>
    /// The page fills the window, but never gets smaller than the minimum: then
    /// the scroll bars take over. The layout follows the width.
    /// </summary>
    private void OnScrollerSized(object sender, SizeChangedEventArgs e)
    {
        Body.Width = Math.Max(e.NewSize.Width, MinContentWidth);
        Body.Height = Math.Max(e.NewSize.Height, MinContentHeight);
        Layout(Body.Width);
    }

    private void Layout(double width)
    {
        var layout = width >= Wide ? "WideRow" : width >= Medium ? "MediumRow" : "NarrowRow";
        if (layout == _layout) return;
        _layout = layout;
        Header.Visibility = layout == "WideRow" ? Visibility.Visible : Visibility.Collapsed;
        List.ItemTemplate = (DataTemplate)Resources[layout];
    }

    /// <summary>
    /// Keeps the header's last column as wide as a row's buttons, so the column
    /// labels sit over the values. It follows the buttons (measured, not reserved).
    /// </summary>
    private void OnActionsSized(object sender, SizeChangedEventArgs e)
    {
        if (HeaderActions.Width.IsAuto || Math.Abs(HeaderActions.Width.Value - e.NewSize.Width) > 0.5)
            HeaderActions.Width = new GridLength(e.NewSize.Width);
    }

    private void OnCheckAll(object sender, RoutedEventArgs e) => App.Core.Send("check");

    private void OnCheck(object sender, RoutedEventArgs e)
    {
        if ((sender as FrameworkElement)?.Tag is AppRow a)
            Check(a);
    }

    private static void Check(AppRow a) => App.Core.Send("check", new { url = a.Url, os = a.Os });

    /// <summary>The row's actions, folded into ⋯ when there's no room for buttons.</summary>
    private void OnMore(object sender, RoutedEventArgs e)
    {
        if (sender is not FrameworkElement b || b.Tag is not AppRow a) return;
        var check = new MenuFlyoutItem { Text = "Check", Icon = new FontIcon { Glyph = "\uE72C" } };
        check.Click += (_, _) => Check(a);
        var download = new MenuFlyoutItem { Text = "Download", IsEnabled = false, Icon = new FontIcon { Glyph = "\uE896" } };
        ToolTipService.SetToolTip(download, "Not in this prototype");
        var menu = new MenuFlyout();
        menu.Items.Add(check);
        menu.Items.Add(download);
        menu.ShowAt(b);
    }
}
