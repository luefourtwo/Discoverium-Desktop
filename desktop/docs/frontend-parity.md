# Front-end parity checklist

Target: the Tauri UI at 4406f587. Every front end shows the same actions,
labels and order. Shared logic lives in `discoverium-core` (`view.rs`,
`health.rs`, `tags.rs`, `service`), so the four can't drift; Tauri gets it
through `view_info` and the `show` lists in the snapshot.

✓ = done and checked on a copy of the data. ◐ = built, start screen checked,
not yet clicked through (iced has no UI Automation, so it needs an unlocked
session). ○ = not yet. ~ = done, with a
toolkit limit noted below.

| Area | Item | Tauri | egui | Slint | iced |
|---|---|---|---|---|---|
| Header | Discoverium, Apps (n), Search, Installed, ⚙ at the right | ✓ | ✓ | ✓ | ✓ |
| Header | Status line with spinner at the bottom | ✓ | ✓ | ✓ | ✓ |
| Apps | ⟳ Check all, project URL box, Add (Enter adds) | ✓ | ✓ | ✓ | ✓ |
| Apps | Rows: checkbox, icon, name, author, tags, Platform, Installed (held badge), Latest (update badge, health badge → Settings) | ✓ | ✓ | ✓ | ✓ |
| Apps | Row buttons Check, Versions, Download, centred, same order | ✓ | ✓ | ✓ | ✓ |
| Apps | Click a row: detail panel; selected row highlighted | ✓ | ✓ | ✓ | ✓ |
| Apps | Select All / None / With updates, "N selected, M hidden" | ✓ | ✓ | ✓ | ✓ |
| Apps | Check / Update (n) / Download / Remove selected (confirm) | ✓ | ✓ | ✓ | ✓ |
| Tags | Per row: chips (guessed in italics) with ×, "+" with Add/Cancel, Guess tags | ✓ | ✓ | ✓ | ✓ |
| Tags | Bulk: tag box, Add / Remove tag to/from selected, Guess tags for selected | ✓ | ✓ | ✓ | ✓ |
| Tags | Tag row: All, None, chips with counts, "+N more" past 24 (picked stay), Untagged, Any/All of these, "N picked" | ✓ | ✓ | ✓ | ✓ |
| Groups | Bar always shown (Apps, Installed): ★ group chips, ✎ rename, ✕ delete, "+ Save filter as group" | ✓ | ✓ | ✓ | ✓ |
| Show | Show row per tab with counts (All + chips), tips, Clear filters; choice saved (`show_<tab>`) | ✓ | ✓ | ✓ | ✓ |
| Show | "Nothing matches these filters." + Clear filters | ✓ | ✓ | ✓ | ✓ |
| Selection | Hidden selected rows stay selected, bulk actions skip them | ✓ | ✓ | ✓ | ✓ |
| Search | Platform, search box, "N apps", tag row, Show row, Select All/None, Add selected; cards with ✔ verified, author, description, categories, Add/Added | ✓ | ✓ | ✓ | ✓ |
| Installed | ⟳ Rescan, Find repos for all / Stop finding (a/b), filter box, "N programs", + Add program (form: path, Pick .exe…, Pick folder…, name, version, publisher) | ✓ | ✓ | ✓ | ✓ |
| Installed | Select All/None/With a repo/Untracked; Find repo for selected + Include all; Track official repo for selected | ✓ | ✓ | ✓ | ✓ |
| Installed | Rows: Linked/Matched + Remove, suggestion + origin, candidates (likely official, ★, Track), other repo box (Link/Cancel); Track official repo, Find repo/again, Candidates (n)/Hide, Use/Add another repo, Edit, Remove program | ✓ | ✓ | ✓ | ✓ |
| Detail | Icon, name, ✕, by, link, Platform/Installed/Latest/Released/Download | ✓ | ✓ | ✓ | ✓ |
| Detail | ⬇ Download, Check, Guess tags, Versions (toggle), Remove | ✓ | ✓ | ✓ | ✓ |
| Detail | Update health box (labels, Open in Settings, Ignore for this version / permanently), ignored + Restore, per-app overrides | ✓ | ✓ | ✓ | ✓ |
| Detail | Held box + Release hold | ✓ | ✓ | ✓ | ✓ |
| Detail | Downloaded file: checksum line, Run installer / Show in folder, portable note, Stay on this version, error | ✓ | ✓ | ✓ | ✓ |
| Versions | List with installed/latest/pre-release badges, date · file · checksum, no-file reason (disabled), Notes, Download; rollback warning; Load more (one GitHub request); pre-releases hidden note | ✓ | ✓ | ✓ | ✓ |
| Settings | Two panes, same five categories and Material icons, health count badge, collapse to icons (saved), narrow window collapses without saving, chosen category saved, arrow/Home/End keys | ✓ | ✓ | ✓ | ✓ |
| Settings | Updates: Show pre-releases | ✓ | ✓ | ✓ | ✓ |
| Settings | Update health: seven checks with upstream keys and choices, indicator, hide non-installed, Detected apps (Ignore all / Details / Ignore…), Ignored apps (Restore) | ✓ | ✓ | ✓ | ✓ |
| Settings | Source-specific: three tokens (set badge, hidden input, Show/Hide, Save, Test for GitHub, Remove, How to create one, message), GitHub proxy | ✓ | ✓ | ✓ | ✓ |
| Settings | Appearance: six themes with swatches (Follow Windows live), accent presets + picker + Reset, black/white text on accent, Compact | ✓ | ✓ | ✓ | ✓ |
| Settings | About: text, build line, icon licence | ✓ | ✓ | ✓ | ✓ |
| Sources | GitHub, GitLab, Codeberg URLs | ✓ | ✓ | ✓ | ✓ |
| App | Second launch brings the window forward | ✓ | ✓ | ✓ | ✓ |
| App | X quits (no tray icon); "Keep running in the tray" option: X hides, tray Open / Check for updates / Quit | ✓ | ✓ | ✓ | ✓ |
| App | No WebView2 / Edge (loaded DLLs, strings in the exe, child processes) | n/a | ✓ | ✓ | ✓ |

## Toolkit limits

**egui** (immediate mode, one layout pass)
- Multi-line table cells are centred using the height measured on the
  previous frame, so a row settles one frame after its content changes
  (not visible in use).
- No real table widget offline: rows are laid out by hand with fixed
  column widths; when the window is narrow the buttons column wraps first.
- Text is Segoe UI from Windows' font folder (bold from Segoe UI Bold);
  egui's own fonts are the fallback, so it matches Tauri on Windows.
- The accent picker is egui's colour popup, not the Windows one.
- Hover highlight on rows is a flat colour; no CSS-style transitions.

**Slint**
- The chip buttons' accessible names leave out the count ("Tracked", not
  "Tracked 2"); the count is drawn but not read out.
- While the Windows session is locked the default renderer draws nothing
  into screenshots; I checked it with the software renderer
  (SLINT_BACKEND=winit-software).
- The accent picker is RGB/hex fields, not the Windows colour dialog.

**iced**
- No screen-reader / UI Automation support in iced 0.14: Narrator can't read
  it, and it can't be driven by automation tools.
- Settings arrow keys change the category but don't move keyboard focus.
- The accent picker is RGB sliders.
