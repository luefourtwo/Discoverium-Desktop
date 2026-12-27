# Discoverium Desktop (Rust)

A Rust rewrite of Discoverium for Windows (primary), macOS and Linux, with a
platform selector so Android apps can still be searched and downloaded.

The Flutter/Dart app in the repository root is kept as the **reference
implementation**: it's the upstream code we port from, and `git diff` on it
shows what changed upstream.

## Layout

| Crate                  | What it does                                              |
|------------------------|-----------------------------------------------------------|
| `discoverium-core`     | Versions, asset matching, catalog, sources. No OS calls.  |
| `discoverium-platform` | Installed-app detection, installers, scheduler hooks.     |
| `discoverium-tray`     | Tray icon shared by the native prototypes.                |
| `app-egui`             | Front-end prototype: egui 0.38.                           |
| `app-slint`            | Front-end prototype: Slint 1.19.                          |
| `app-iced`             | Front-end prototype: iced 0.14.                           |
| `app-tauri`            | Front-end prototype: Tauri 2 + Svelte 5 (`ui/`).          |

The four prototypes share the same core and show the same three screens
(apps list with update badges, Search with the platform selector, app
detail) plus an optional tray icon (Windows/macOS). After one is picked, the others are
deleted. If Tauri wins, round two tries React and plain TypeScript for its UI.

## Decisions so far

- Platform selector: Windows / macOS / Linux / Android.
- Search catalog: curated `repo/apps.yml` (with a new `platforms:` field;
  entries without it are Android) first, then winget and Scoop manifests.
- Android-only sources (APKPure, F-Droid, ...) are only shown in Android mode.
- Install: silent when the installer type supports it, else launch it.
- Detect already-installed apps (Windows: registry Uninstall keys).
- Closing the window quits the app (decided 2026-12-27). No tray icon unless
  Settings › Updates › "Keep running in the tray when the window is closed"
  is turned on; then X hides the window to the tray (Open, Check for
  updates, Quit).
- Update checks (later, batch 2): check on start by default, like
  upstream's checkOnStart; a scheduled task and tray mode are opt-in, as is
  manual only. The old "tray by default" plan is dropped.
- Architectures: x64 and arm64.

## Porting upstream changes (on request only)

1. `git fetch upstream` and list new commits touching `lib/`.
2. Triage each: Android-only (APK manifests, ABIs, Shizuku, F-Droid) → skip;
   desktop-relevant (shared sources, version logic, features) → port.
3. Port the change into the matching Rust module (see the table in
   `discoverium-core/src/lib.rs`), with its upstream tests.

## Build and run

```sh
cargo test
cargo run -p app-egui     # or app-slint, app-iced
# Tauri: build the web UI first (needs Node.js)
npm --prefix crates/app-tauri/ui install
npm --prefix crates/app-tauri/ui run build
cargo run --release -p app-tauri
```

Tracked apps are saved to `%APPDATA%\Discoverium\apps.json` on Windows (all
prototypes share it). Linux builds need `libwebkit2gtk-4.1-dev`,
`libgtk-3-dev`, `libayatana-appindicator3-dev` and `libxdo-dev`.
