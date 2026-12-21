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
| `discoverium-app`      | UI, tray, update-check modes (toolkit not chosen yet).     |

## Decisions so far

- Platform selector: Windows / macOS / Linux / Android.
- Search catalog: curated `repo/apps.yml` (with a new `platforms:` field;
  entries without it are Android) first, then winget and Scoop manifests.
- Android-only sources (APKPure, F-Droid, ...) are only shown in Android mode.
- Install: silent when the installer type supports it, else launch it.
- Detect already-installed apps (Windows: registry Uninstall keys).
- Update checks: tray by default; switchable to scheduled task, check on
  open, or manual only.
- Architectures: x64 and arm64.

## Porting upstream changes (on request only)

1. `git fetch upstream` and list new commits touching `lib/`.
2. Triage each: Android-only (APK manifests, ABIs, Shizuku, F-Droid) → skip;
   desktop-relevant (shared sources, version logic, features) → port.
3. Port the change into the matching Rust module (see the table in
   `discoverium-core/src/lib.rs`), with its upstream tests.

## Build

```sh
cargo test
```
