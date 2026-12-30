using System.Runtime.InteropServices.WindowsRuntime;
using Discoverium.WinUI.Controls;
using Discoverium.WinUI.Pages;
using Discoverium.WinUI.Themes;
using Microsoft.UI.Composition.SystemBackdrops;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Discoverium.WinUI;

public sealed partial class MainWindow : Window
{
    // The smallest window, in DIPs. Smaller than the pages need: they scroll.
    private const int MinWidth = 360, MinHeight = 360;

    private string _look = "";
    private string _page = "apps";
    // Off-screen shots can't capture the backdrop (acrylic or Mica), so they use the plain background.
    private bool _shots;

    public MainWindow()
    {
        InitializeComponent();
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(TitleBar);
        MinimumSize.Set(this, MinWidth, MinHeight);
        AppWindow.Resize(new Windows.Graphics.SizeInt32(1280, 800));
        ApplyLook();
        // Settings › Appearance saves the look in the core; follow it.
        App.Core.Changed += () => DispatcherQueue.TryEnqueue(() =>
        {
            if (ThemeManager.Fingerprint(App.Core, WindowsDark()) != _look) ApplyLook();
        });
        Nav.SelectedItem = Nav.MenuItems[0];
    }

    private static bool WindowsDark()
    {
        var bg = new Windows.UI.ViewManagement.UISettings().GetColorValue(Windows.UI.ViewManagement.UIColorType.Background);
        return bg.R + bg.G + bg.B < 384;
    }

    /// <summary>Applies the saved style and theme, then reloads the page so every control reads them.</summary>
    private void ApplyLook()
    {
        var dark = WindowsDark();
        ThemeManager.Apply(App.Core, dark);
        _look = ThemeManager.Fingerprint(App.Core, dark);
        Root.RequestedTheme = ThemeManager.IsDark ? ElementTheme.Dark : ElementTheme.Light;
        // Liquid is the translucent style: acrylic behind the window. Others: Mica
        // (Windows 11) or the plain background (Windows 10 has no Mica).
        SystemBackdrop = ThemeManager.Style == "liquid" ? new DesktopAcrylicBackdrop()
            : MicaController.IsSupported() ? new MicaBackdrop() : null;
        Root.Background = SystemBackdrop is null || _shots
            ? (Brush)Application.Current.Resources["DscBg"]
            : new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        Show(_page, force: true);
    }

    /// <summary>
    /// With only the ☰ button left (narrow windows), it sits over the page's
    /// top-left corner, so the page starts below it.
    /// </summary>
    private void OnDisplayModeChanged(NavigationView sender, NavigationViewDisplayModeChangedEventArgs args) =>
        PageFrame.Margin = new Thickness(0, args.DisplayMode == NavigationViewDisplayMode.Minimal ? 40 : 0, 0, 0);

    private void OnNavigate(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        if ((args.SelectedItem as NavigationViewItem)?.Tag is string tag)
            Show(tag);
    }

    private void Show(string page, bool force = false)
    {
        if (page == _page && !force && PageFrame.Content is not null) return;
        _page = page;
        // Keep the pane's highlight on the page shown.
        var item = Nav.MenuItems.Concat(Nav.FooterMenuItems).OfType<NavigationViewItem>()
            .SelectMany(i => i.MenuItems.OfType<NavigationViewItem>().Prepend(i))
            .FirstOrDefault(i => i.Tag as string == page);
        if (item is not null && !ReferenceEquals(Nav.SelectedItem, item)) Nav.SelectedItem = item;
        if (page == "apps")
            PageFrame.Navigate(typeof(AppsPage));
        else
            PageFrame.Navigate(typeof(SettingsPage), page);
    }

    /// <summary>
    /// Draws pages off-screen into PNGs, then quits: every style and theme at
    /// 1280 x 800, and the Default style at other window sizes
    /// (w-&lt;style&gt;-&lt;theme&gt;-&lt;page&gt;[-&lt;w&gt;x&lt;h&gt;].png).
    /// The window is never on a monitor and never takes focus.
    /// </summary>
    public async Task RenderShots(string dir)
    {
        _shots = true;
        Directory.CreateDirectory(dir);
        AppWindow.Move(new Windows.Graphics.PointInt32(-32000, -32000));
        AppWindow.Show(false);
        var pages = new[] { "apps", "updates_page", "appearance_page" };
        try
        {
            string[] styles = ["default", "material", "liquid", "redmond"];
            foreach (var (style, i) in styles.Select((s, i) => (s, i)))
                foreach (var (theme, ti) in new[] { ("dark", 1), ("light", 2) })
                {
                    App.Core.Send("set_choice", new { key = "style", index = i });
                    App.Core.Send("set_choice", new { key = "theme", index = ti });
                    ApplyLook();
                    foreach (var page in pages)
                        await Shot(dir, page, $"w-{style}-{theme}-{Short(page)}.png");
                }
            App.Core.Send("set_choice", new { key = "style", index = 0 });
            App.Core.Send("set_choice", new { key = "theme", index = 1 });
            ApplyLook();
            foreach (var (w, h) in new[] { (1920, 1080), (1280, 720), (800, 600), (500, 700), (360, 640), (1280, 400) })
            {
                AppWindow.Resize(new Windows.Graphics.SizeInt32(w, h));
                foreach (var page in pages[..2])
                    await Shot(dir, page, $"w-default-dark-{Short(page)}-{w}x{h}.png");
            }
        }
        catch (Exception e)
        {
            File.WriteAllText(Path.Combine(dir, "w-error.txt"), e.ToString());
        }
        Application.Current.Exit();
    }

    private static string Short(string page) => page.Replace("_page", "");

    private async Task Shot(string dir, string page, string name)
    {
        Show(page, force: true);
        await Task.Delay(700);
        var rtb = new Microsoft.UI.Xaml.Media.Imaging.RenderTargetBitmap();
        await rtb.RenderAsync(Root);
        var pixels = (await rtb.GetPixelsAsync()).ToArray();
        using var file = File.Create(Path.Combine(dir, name));
        var encoder = await Windows.Graphics.Imaging.BitmapEncoder.CreateAsync(
            Windows.Graphics.Imaging.BitmapEncoder.PngEncoderId, file.AsRandomAccessStream());
        encoder.SetPixelData(Windows.Graphics.Imaging.BitmapPixelFormat.Bgra8, Windows.Graphics.Imaging.BitmapAlphaMode.Premultiplied,
            (uint)rtb.PixelWidth, (uint)rtb.PixelHeight, 96, 96, pixels);
        await encoder.FlushAsync();
    }
}
