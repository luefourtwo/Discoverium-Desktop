using Discoverium.WinUI.Core;
using Microsoft.UI.Xaml;

namespace Discoverium.WinUI;

public partial class App : Application
{
    public static CoreClient Core { get; private set; } = null!;
    private MainWindow? _window;

    public App()
    {
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        Core = CoreClient.Open();
        _window = new MainWindow();
        // Closing the window quits (no tray in the prototype).
        _window.Closed += (_, _) => Core.Dispose();
        // --render-shots <dir>: draw every page in every style off-screen, save
        // PNGs and quit (the window is never on a monitor and never takes focus).
        var argv = Environment.GetCommandLineArgs();
        var at = Array.IndexOf(argv, "--render-shots");
        if (at >= 0 && at + 1 < argv.Length)
        {
            _ = _window.RenderShots(argv[at + 1]);
            return;
        }
        // --offscreen: open where no monitor is, without taking focus (UI Automation tests).
        if (argv.Contains("--offscreen"))
        {
            _window.AppWindow.Move(new Windows.Graphics.PointInt32(-32000, -32000));
            _window.AppWindow.Show(false);
            return;
        }
        _window.Activate();
    }
}
