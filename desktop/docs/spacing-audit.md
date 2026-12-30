# Spacing audit (Slint and Tauri)

This is the audit of fixed sizes, reserved slots and hard-coded gaps in both front ends, done on 2026-12-30.
It looks at what each one is for, and what was removed or kept.
The rule that limits the changes: switching style must never move or resize anything.
That rule is met by every style sharing the same tokens, not by padding buffers.

## The scale

All spacing comes from one scale, defined in the core (`discoverium-core/src/view.rs`, `Scale`).
Both front ends read it: Slint through `Style`, Tauri through CSS variables.

| Token (core / Slint / CSS) | Normal | Compact | Use |
|---|---|---|---|
| `space_xs` / `space-xs` / `--sp-xs` | 4 | 4 | icon to label, tight pairs |
| `gap` / `gap` / `--gap` | 8 | 4 | between controls |
| `space_m` / `space-m` / `--sp-m` | 12 | 8 | button and chip padding, list row top and bottom |
| `pad` / `pad` / `--pad` | 16 | 12 | card and row sides |
| `section_gap` / `section-gap` / `--sec` | 24 | 16 | between groups, under the page title |
| `space_xl` / `space-xl` / `--sp-xl` | 32 | 24 | large breaks |

The WinUI (PowerToys) measurements come from the same place:

| Token | Normal | Compact | WinUI |
|---|---|---|---|
| `font_page_title` | 28 | 24 | page title, semibold, 24 below |
| `row_setting` | 48 | 40 | a one-line settings row |
| `row_setting_desc` | 64 | 56 | a settings row with a description |
| section heading | `font_body` 14, semibold | | group header |

Compact was off the scale before (5, 3 and 6 px). It now uses 4 / 8 / 12 as well.

## Removed

| Where | Was | Why it was there | Now |
|---|---|---|---|
| Slint `Button` (chips), the ✓ slot on the left | 16 px plus an 8 px gap, in every style; visible only in Material | to keep chips the same width when Material shows ✓ | the ✓ is drawn inside the left padding, only in Material when selected (`app.slint:332`) |
| Slint `Button` (chips), the blank slot on the right | 16 px plus an 8 px gap | to keep the label centered beside the left slot | removed: the padding is symmetric |
| Slint chip padding | 8 px | — | 12 px on each side (`space-m`) |
| Tauri `.tagbar button.tag::before` | 12 px plus 4 px, hidden in most styles | as above | the ✓ is placed absolutely in the left padding, Material only (`App.svelte:2125`) |
| Tauri `.tagbar button.tag::after` | 12 px plus 4 px | as above | removed |
| Tauri: 64 gap, margin and padding values | 3, 5, 6, 7, 9, 10, 14, 18, 20 and 22 px | ad hoc | snapped to 4, 8, 12, 16 or 24 |
| Slint: 36 uses of `gap / 2`, plus `gap * 1.5` and `gap * 2` | 4, 12 and 16 px worked out by hand | ad hoc | `space-xs`, `space-m` and `pad` |
| Slint `pad-x` | `pad - gap / 2` (10 px in Compact) | button padding | `space-m` |
| Slint `RowLabel` spacing | 4 px literal | label to (i) | `space-xs` |
| Slint badge insets (Installed "manual", "official") | +10 px, +4 px | badge padding | `gap`, `space-xs` |
| List rows (both) | 8 px all round | — | 12 top and bottom, 16 at the sides |
| Tauri Settings sidebar | 210 px, collapsed 52 px | its own numbers, different from Slint | `--pane` 240, `--pane-c` 56 (the same as Slint) |
| Settings page title (both) | 20 px, 16 below | — | 28 px semibold, 24 below |
| Settings rows (both) | at least 56 (Slint) or 48 with 8 px padding (Tauri) | — | 48 (64 with a description), padding 12 / 16 |

The chip change takes about 40 px of empty space out of every chip in Slint and about 32 px in Tauri.
For example, Installed's "All 322" chip went from 93 px wide (58 px of it empty) to 62 px (only the 12 px padding on each side and the border).

## Kept, and why

| Where | Value | Why |
|---|---|---|
| Slint Apps columns: Platform `pad * 4`, Installed `pad * 6.5`, Latest `pad * 9`, App min `pad * 10.5` (`app.slint:2196-2199`, `2248-2262`) | 64 / 104 / 144 / 168 | Slint draws each row on its own, so columns line up only if every row uses the same widths. All are multiples of 8. Tauri uses a real table, so its columns size to content. |
| Slint Apps actions column (`app.slint:1938`) | Check + Versions + Download, or one ⋯ button when tight | rows line up under the header; a row without Download keeps its buttons right-aligned |
| Slint and Tauri "tight list" threshold (`app.slint:1937`, `App.svelte:1509`) | 800 / 760 px | below it, row buttons fold into ⋯ |
| Tauri Installed `colgroup` (`App.svelte:881`) | 30 / 120 / 220 px | `table-layout: fixed`, so long names wrap instead of widening the page |
| Tauri details pane (`App.svelte:1614`) | 380 px | the same role as Slint's `pane * 1.65` |
| Tauri checkbox column (`App.svelte:1536`) | 22 px | the 16 px box plus `space-xs` |
| Menus (`App.svelte:1601`, `1507`) | at least 260 / 160 px | menus of short labels shouldn't shrink to a sliver |
| Select boxes (`App.svelte:2043`, `1979`) | at least 140 px | room for the longest choice |
| Text width limits (`App.svelte:1625`, `1731`) | 760 px | readable line length on wide windows |
| Focus rings (`app.slint:339`, `421`; Tauri `outline-offset`) | 2–3 px outside the control | drawn around the control, not part of the layout |
| Segmented Show bar inner gap (`app.slint:484`, `1069`) | `gap / 4` (2 px) | the hairline between segments |
| Rail and pane indicator (`app.slint:336`, `1825`) | `gap / 3` (about 3 px) | the stroke of the selection mark, a shape and not spacing |
| Border widths that differ by style (`app.slint:112`, `416`, `447`, …) | 0–2 px | drawn inside the box, so they never move anything |
| Window minimum (`app.slint:1879`) | 520 px | smallest usable window |

## The no-shift check

- **Tauri:** the page was rendered off-screen in Default, Material, Liquid and Redmond, on Apps, Installed and Settings › Updates.
  The boxes of every chip, toolbar item, table row and cell, settings row and heading were compared with Default's.
  That's 38, 1,979 and 18 boxes on the three pages, and none moved by more than 1 px in any style.
- **Slint:** no size or position depends on the style. The only style-dependent lengths are border widths, which are drawn inside the box.
  The off-screen shots of all four styles were also compared by eye.

## Not done (needs a decision)

- **A 20 px icon on the left of each settings row**, and a one-line description under the title.
  Today the description sits behind the (i) button. Moving it under the title would make most rows 64 px tall.
- **Expanders for sub-options** (WinUI's SettingsExpander), instead of rows that appear under their parent.
