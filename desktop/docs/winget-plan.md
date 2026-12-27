# winget batch (queued, not started)

Status: queued. Mike approved the scope on 2026-12-27. Nothing here runs yet. Until this
work starts and Mike says live runs are OK, winget stays read-only on his PC.

## 1. A catalogue seeded from WinUtil

Source: `config/applications.json` from https://github.com/ChrisTitusTech/winutil, under the
MIT License (Copyright (c) 2022 CT Tech Group LLC). Ship its licence text and a credit line
with the copy (in About › Credits and in a `THIRD-PARTY` file next to the data).

The file has 242 apps, as of 2026-12. Each entry has:
- `content` (name)
- `description`
- `category`
- `link` (homepage)
- `winget` ID (every entry)
- `choco` ID (222 entries)
- `foss` (true/false)

Use it for:
- **Matching installed programs to winget IDs** on the Installed tab, ahead of name guessing.
- **"Popular apps"** in Search: browse by category and add from the list.
- **Tags**: the category as a tag, plus a "foss" tag where `foss` is true.
- **Homepage links** on the app and program details.

Refreshing the copy is a manual step: a reviewed update in the repo, never a download at run time.

## 2. Running winget (later, per app)

- **Sources**: add and list winget sources from Settings › Source-specific (asked for earlier).
- **Upgrade check**: run `winget upgrade --include-unknown` and match its output to tracked programs.
- **Pins first**: check `winget pin list` before any upgrade. A pinned package is shown as held and
  is never upgraded.
- **Installs and updates** run one app at a time, silent
  (`--silent --accept-package-agreements` only after the step below), with progress and the result
  in the status bar.
- **Agreements**: the user accepts winget's source and package agreements once, inside the app, in
  a dialog that shows them. Discoverium never accepts them silently or on the user's behalf.
- **No elevation by default.** If a package needs admin rights, say so and let the user choose.
