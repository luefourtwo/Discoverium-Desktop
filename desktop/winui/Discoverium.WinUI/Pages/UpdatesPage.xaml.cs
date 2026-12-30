using CommunityToolkit.WinUI.Controls;
using Discoverium.WinUI.Core;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Navigation;

namespace Discoverium.WinUI.Pages;

public sealed partial class UpdatesPage : Page
{
    // Set while the page sets controls itself, so that doesn't count as a change.
    private bool _filling;

    public UpdatesPage()
    {
        InitializeComponent();
    }

    protected override void OnNavigatedTo(NavigationEventArgs e)
    {
        App.Core.Changed += OnCoreChanged;
        Fill();
    }

    protected override void OnNavigatedFrom(NavigationEventArgs e) => App.Core.Changed -= OnCoreChanged;

    private void OnCoreChanged() => DispatcherQueue.TryEnqueue(Fill);

    private void Fill()
    {
        var page = App.Core.Get<SettingsPageData>("updates_page");
        _filling = true;
        Title.Text = page.Title;
        Groups.Children.Clear();
        foreach (var g in page.Groups)
        {
            Groups.Children.Add(new TextBlock { Text = g.Heading, Style = (Style)Application.Current.Resources["DscGroupHeading"] });
            // Cards in a group sit 4 px apart, as in PowerToys.
            var cards = new StackPanel { Spacing = (double)Application.Current.Resources["DscSpaceXs"] };
            foreach (var row in g.Rows)
                cards.Children.Add(Card(row));
            Groups.Children.Add(cards);
        }
        _filling = false;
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
        if (row.Kind == "toggle")
        {
            var sw = new ToggleSwitch { IsOn = row.On, OnContent = "", OffContent = "", MinWidth = 0 };
            sw.Toggled += (_, _) => { if (!_filling) Set("set_toggle", new { key = row.Key, on = sw.IsOn }); };
            card.Content = sw;
        }
        else
        {
            var box = new ComboBox { ItemsSource = row.Choices, SelectedIndex = row.Index, MinWidth = 140 };
            box.SelectionChanged += (_, _) => { if (!_filling && box.SelectedIndex >= 0) Set("set_choice", new { key = row.Key, index = box.SelectedIndex }); };
            card.Content = box;
        }
        return card;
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
            Fill();
        }
    }
}
