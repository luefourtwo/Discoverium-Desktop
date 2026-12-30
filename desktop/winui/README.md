# WinUI 3 prototype

Two screens, the Apps list and Settings › Updates, drawn with native Windows
controls (WinUI 3, as PowerToys uses) on top of the same Rust core as Slint and
Tauri. It's here to compare the three before choosing a front end per OS.

## How it fits together

- `crates/discoverium-ffi` builds `discoverium_ffi.dll`: the core behind five C
  functions (`dsc_open`, `dsc_call`, `dsc_free`, `dsc_set_on_change`,
  `dsc_close`). Every call is a command name and JSON arguments, and every
  answer is `{"ok": …}` or `{"error": "…"}`. Rows, labels, choices and the look
  are worked out in Rust; this app only lays them out.
- `Core/CoreClient.cs` calls the DLL (`LibraryImport`), and turns the change
  callback into an event.
- `Themes/ThemeManager.cs` applies a style in two layers. The core's look
  (colors, accent, radii, spacing scale) goes into resources, including WinUI's
  own `ControlCornerRadius` and accent keys. Then `Themes/<Style>.xaml` holds
  what can't be a value: borders, fills and, later, control templates. Sizes
  come only from the shared scale, so switching style moves nothing.

## Building (needs the .NET 8 SDK)

```powershell
cd desktop\winui\Discoverium.WinUI
dotnet build -c Release
```

The build runs `cargo build --release -p discoverium-ffi` first and copies the
DLL next to `discoverium-winui.exe`. With `DISCOVERIUM_DATA` set to a copy of
`apps.json`, the app opens that copy with no background checks.

## What it leaves out

Search, Installed, Misc, the details pane, downloads and every other Settings
page. The scheduled-task switch is shown but can't be turned on here (it creates
a real Windows task).

## Tests

Both open the app where no monitor is (`--offscreen`), on a copy of the
data, and use UI Automation, so they need no mouse and take no focus.

```powershell
tests\clicks.ps1 -Exe <path>\discoverium-winui.exe -Data <copy of apps.json>
tests\fit.ps1    -Exe <path>\discoverium-winui.exe -Data <copy of apps.json>
```

- `clicks.ps1`: a chip, a switch and a drop-down each work on the first try.
- `fit.ps1`: at 1280 × 400 each page scrolls and its last item can be
  reached; at 360 × 640 nothing reaches past the right edge.

`--render-shots <dir>` saves pictures of every page in every style, and at six window sizes.
