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
        _window.Activate();
    }
}
