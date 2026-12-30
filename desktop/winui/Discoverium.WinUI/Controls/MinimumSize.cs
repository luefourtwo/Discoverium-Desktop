using System.Runtime.InteropServices;
using Microsoft.UI.Xaml;

namespace Discoverium.WinUI.Controls;

/// <summary>
/// A smallest window size, in DIPs (scaled for the monitor's DPI). The Windows
/// App SDK 1.6 has no setting for it, so the window's WM_GETMINMAXINFO is answered here.
/// </summary>
internal static unsafe partial class MinimumSize
{
    private const uint WM_GETMINMAXINFO = 0x0024;
    private static int _width, _height;
    // Kept alive for as long as the window: Windows calls it.
    private static delegate* unmanaged[Stdcall]<IntPtr, uint, IntPtr, IntPtr, UIntPtr, UIntPtr, IntPtr> _proc;

    [StructLayout(LayoutKind.Sequential)]
    private struct Point { public int X, Y; }

    [StructLayout(LayoutKind.Sequential)]
    private struct MinMaxInfo { public Point Reserved, MaxSize, MaxPosition, MinTrackSize, MaxTrackSize; }

    [LibraryImport("comctl32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SetWindowSubclass(IntPtr hwnd, delegate* unmanaged[Stdcall]<IntPtr, uint, IntPtr, IntPtr, UIntPtr, UIntPtr, IntPtr> proc, UIntPtr id, UIntPtr data);

    [LibraryImport("comctl32.dll")]
    private static partial IntPtr DefSubclassProc(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);

    [LibraryImport("user32.dll")]
    private static partial uint GetDpiForWindow(IntPtr hwnd);

    public static void Set(Window window, int width, int height)
    {
        _width = width;
        _height = height;
        _proc = &Proc;
        SetWindowSubclass(WinRT.Interop.WindowNative.GetWindowHandle(window), _proc, 1, 0);
    }

    [UnmanagedCallersOnly(CallConvs = [typeof(System.Runtime.CompilerServices.CallConvStdcall)])]
    private static IntPtr Proc(IntPtr hwnd, uint msg, IntPtr w, IntPtr l, UIntPtr id, UIntPtr data)
    {
        if (msg == WM_GETMINMAXINFO)
        {
            var scale = GetDpiForWindow(hwnd) / 96.0;
            var info = (MinMaxInfo*)l;
            info->MinTrackSize.X = (int)(_width * scale);
            info->MinTrackSize.Y = (int)(_height * scale);
        }
        return DefSubclassProc(hwnd, msg, w, l);
    }
}
