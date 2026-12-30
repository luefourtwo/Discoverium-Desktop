using Discoverium.WinUI.Core;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Navigation;

namespace Discoverium.WinUI.Pages;

/// <summary>The Apps list: the core's rows, the Show chips and Check.</summary>
public sealed partial class AppsPage : Page
{
    private string _show = "";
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

    // The core calls this on a worker thread.
    private void OnCoreChanged() => DispatcherQueue.TryEnqueue(Reload);

    private void Reload()
    {
        _data = App.Core.Get<AppsPageData>("apps");
        Status.Text = _data.Busy > 0 ? $"Checking… {_data.Status}" : _data.Status;
        BuildChips();
        List.ItemsSource = _show == "" ? _data.Apps : _data.Apps.Where(a => a.Show.Contains(_show)).ToList();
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

    private void BuildChips()
    {
        Chips.Children.Clear();
        AddChip("", "All", _data.Apps.Count);
        foreach (var c in _data.Show)
            AddChip(c.Key, c.Label, _data.Apps.Count(a => a.Show.Contains(c.Key)), c.Tip);
    }

    private void AddChip(string key, string label, int count, string tip = "")
    {
        var chip = new ToggleButton
        {
            Content = $"{label}  {count}",
            IsChecked = _show == key,
            Style = (Style)Application.Current.Resources["DscChip"],
        };
        if (tip.Length > 0) ToolTipService.SetToolTip(chip, tip);
        chip.Click += (_, _) => { _show = key; Reload(); };
        Chips.Children.Add(chip);
    }

    private void OnCheckAll(object sender, RoutedEventArgs e) => App.Core.Send("check");

    private void OnCheck(object sender, RoutedEventArgs e)
    {
        if ((sender as FrameworkElement)?.Tag is AppRow a)
            App.Core.Send("check", new { url = a.Url, os = a.Os });
    }
}
