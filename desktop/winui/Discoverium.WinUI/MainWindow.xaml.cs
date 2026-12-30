using Discoverium.WinUI.Core;
using Discoverium.WinUI.Pages;
using Discoverium.WinUI.Themes;
using Microsoft.UI.Composition.SystemBackdrops;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using System.Runtime.InteropServices.WindowsRuntime;

namespace Discoverium.WinUI;

public sealed partial class MainWindow : Window
{
    private string _style = "default";
    private string _theme = "dark";
    private bool _ready;
    // Off-screen shots can't capture the backdrop (acrylic or Mica), so they use the plain background.
    private bool _shots;

    public MainWindow()
    {
        InitializeComponent();
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(TitleBar);
        AppWindow.Resize(new Windows.Graphics.SizeInt32(1280, 800));

        var styles = App.Core.Get<List<StyleInfo>>("styles");
        StylePicker.ItemsSource = styles;
        StylePicker.SelectedIndex = Math.Max(0, styles.FindIndex(s => s.Key == _style));
        ThemePicker.SelectedIndex = 0;
        _ready = true;
        ApplyLook();
        Nav.SelectedItem = Nav.MenuItems[0];
    }

    private void OnStylePicked(object sender, SelectionChangedEventArgs e)
    {
        if (StylePicker.SelectedItem is StyleInfo s) _style = s.Key;
        if (_ready) ApplyLook();
    }

    private void OnThemePicked(object sender, SelectionChangedEventArgs e)
    {
        if (ThemePicker.SelectedItem is string t) _theme = t;
        if (_ready) ApplyLook();
    }

    /// <summary>Applies the style and theme, then reloads the page so every control reads them.</summary>
    private void ApplyLook()
    {
        ThemeManager.Apply(App.Core, _style, _theme, windowsDark: true);
        Root.RequestedTheme = ThemeManager.IsDark ? ElementTheme.Dark : ElementTheme.Light;
        // Liquid is the translucent style: acrylic behind the window. Others: Mica
        // (Windows 11) or the plain background (Windows 10 has no Mica).
        SystemBackdrop = _style == "liquid" ? new DesktopAcrylicBackdrop()
            : MicaController.IsSupported() ? new MicaBackdrop() : null;
        Root.Background = SystemBackdrop is null || _shots
            ? (Brush)Application.Current.Resources["DscBg"]
            : new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        if (PageFrame.CurrentSourcePageType is Type page)
            PageFrame.Navigate(page);
    }

    /// <summary>
    /// Every page in every style and theme, drawn off-screen into PNGs
    /// (w-&lt;style&gt;-&lt;theme&gt;-&lt;page&gt;.png), then the app quits.
    /// </summary>
    public async Task RenderShots(string dir)
    {
        _shots = true;
        Directory.CreateDirectory(dir);
        AppWindow.Move(new Windows.Graphics.PointInt32(-32000, -32000));
        AppWindow.Show(false);
        try
        {
            foreach (var style in new[] { "default", "material", "liquid", "redmond" })
                foreach (var theme in new[] { "dark", "light" })
                {
                    _style = style;
                    _theme = theme;
                    _ready = false;
                    StylePicker.SelectedIndex = ((List<StyleInfo>)StylePicker.ItemsSource).FindIndex(s => s.Key == style);
                    ThemePicker.SelectedIndex = theme == "dark" ? 0 : 1;
                    _ready = true;
                    ApplyLook();
                    foreach (var (page, item) in new[] { ("apps", Nav.MenuItems[0]), ("updates", Nav.FooterMenuItems[0]) })
                    {
                        Nav.SelectedItem = item;
                        if (PageFrame.CurrentSourcePageType != (page == "updates" ? typeof(UpdatesPage) : typeof(AppsPage)))
                            PageFrame.Navigate(page == "updates" ? typeof(UpdatesPage) : typeof(AppsPage));
                        await Task.Delay(700);
                        await Save(Root, Path.Combine(dir, $"w-{style}-{theme}-{page}.png"));
                    }
                }
        }
        catch (Exception e)
        {
            File.WriteAllText(Path.Combine(dir, "w-error.txt"), e.ToString());
        }
        Application.Current.Exit();
    }

    private static async Task Save(UIElement what, string path)
    {
        var rtb = new Microsoft.UI.Xaml.Media.Imaging.RenderTargetBitmap();
        await rtb.RenderAsync(what);
        var pixels = (await rtb.GetPixelsAsync()).ToArray();
        using var file = File.Create(path);
        var encoder = await Windows.Graphics.Imaging.BitmapEncoder.CreateAsync(
            Windows.Graphics.Imaging.BitmapEncoder.PngEncoderId, file.AsRandomAccessStream());
        encoder.SetPixelData(Windows.Graphics.Imaging.BitmapPixelFormat.Bgra8, Windows.Graphics.Imaging.BitmapAlphaMode.Premultiplied,
            (uint)rtb.PixelWidth, (uint)rtb.PixelHeight, 96, 96, pixels);
        await encoder.FlushAsync();
    }

    private void OnNavigate(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        var tag = (args.SelectedItem as NavigationViewItem)?.Tag as string;
        PageFrame.Navigate(tag == "updates" ? typeof(UpdatesPage) : typeof(AppsPage));
    }
}
