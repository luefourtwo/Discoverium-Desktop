<script>
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { emptyFilter, filterActive, groupFor, matches, selectAll, selectNone, tagCounts, toggleTag, toggleUntagged, visibleTags } from "./filters.js";
  import { onMount, tick } from "svelte";
  import Select from "./Select.svelte";

  // Send uncaught UI errors to the app's log (logs/ui-errors.log).
  const logError = (what, err) =>
    invoke("log_ui_error", { message: `${what}: ${err?.stack ?? err?.message ?? err}` }).catch(() => {});
  window.addEventListener("error", (e) => logError("error", e.error ?? e.message));
  window.addEventListener("unhandledrejection", (e) => logError("unhandled rejection", e.reason));

  // Look (Settings): theme, accent, compact. index.html's discoveriumUi
  // applies it before the first paint; the core store keeps the saved copy.
  const UI = window.discoveriumUi;
  let ui = $state({ ...(UI?.saved ?? {}) });
  function setUi(patch) {
    const next = { ...ui, ...patch };
    for (const [k, v] of Object.entries(patch)) if (v == null) delete next[k];
    ui = next;
    UI?.apply(next);
    invoke("set_ui", { values: Object.fromEntries(Object.entries(patch).map(([k, v]) => [k, v ?? null])) });
  }
  let iconSize = $derived(ui.compact ? 24 : 32);

  // Style: the core works out colors, shapes and translucency; they are
  // set as CSS variables (none for Default, so the stylesheet's own values
  // stay). "glass" also asks Windows for its material behind the window.
  const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");
  let systemDark = $state(darkQuery.matches);
  darkQuery.addEventListener("change", () => (systemDark = darkQuery.matches));
  let glassNote = $state("");
  const STYLE_VARS = ["--bg", "--surface", "--raised", "--btn", "--btn-hover", "--input", "--border", "--line", "--line-strong", "--text", "--muted", "--heading",
    "--danger-border", "--danger-text", "--warn-bg", "--warn-text", "--accent-text", "--font-family", "--r", "--r-input", "--r-card", "--r-box", "--r-chip", "--r-nav",
    "--ctl-h", "--btn-border", "--heading-weight", "--shadow", "--chrome-alpha", "--pad-btn", "--gap", "--font",
    "--secondary-container", "--on-secondary-container", "--primary-container", "--on-primary-container", "--outline", "--outline-variant",
    "--sc-low", "--sc-high", "--sc-highest"];
  // The core's Scale, the same for every style (Compact has its own).
  const SCALE_VARS = { "--fs-s": "font_small", "--fs": "font_body", "--fs-t": "font_title", "--fs-p": "font_page", "--ic-s": "icon_small", "--ic": "icon",
    "--ic-l": "icon_large", "--ctl": "control", "--ctl-s": "control_small", "--row": "row", "--pad": "pad", "--sec": "section_gap", "--rail": "rail",
    "--ind-w": "rail_indicator_w", "--ind-h": "rail_indicator_h", "--bar": "bar", "--pane": "pane", "--pane-c": "pane_collapsed", "--pane-i": "pane_item",
    "--sw-w": "switch_w", "--sw-h": "switch_h", "--swatch": "swatch", "--font": "font_body", "--gap": "gap",
    "--fs-pt": "font_page_title", "--row-set": "row_setting", "--row-set-d": "row_setting_desc", "--sp-xs": "space_xs", "--sp-m": "space_m", "--sp-xl": "space_xl" };
  let glassOn = false;
  let colorMode = $state("minimal");
  let colorUse = $state({});
  const COLOR_FLAG = { color_controls: "controls", color_icons: "icons", color_status: "status", color_header: "header" };
  // Picking a card: Custom starts from what the current mode shows.
  function chooseColor(mode) {
    const m = { color: mode === "minimal" ? null : mode };
    for (const [k] of VIEW?.color_elements ?? []) m[k] = mode === "custom" && colorUse[COLOR_FLAG[k]] ? true : null;
    setUi(m);
  }
  $effect(() => {
    const key = `${ui.style}|${ui.theme}|${ui.accent}|${ui.compact}|${systemDark}|${JSON.stringify([ui.color, ui.color_controls, ui.color_icons, ui.color_status, ui.color_header])}`;
    invoke("style_look", { ui: $state.snapshot(ui), dark: systemDark }).then(async (lk) => {
      if (key !== `${ui.style}|${ui.theme}|${ui.accent}|${ui.compact}|${systemDark}|${JSON.stringify([ui.color, ui.color_controls, ui.color_icons, ui.color_status, ui.color_header])}`) return;
      const r = document.documentElement, s = lk.style, p = lk.palette, d = lk.density;
      r.dataset.style = s.key;
      for (const v of STYLE_VARS) r.style.removeProperty(v);
      for (const [k, f] of Object.entries(SCALE_VARS)) r.style.setProperty(k, `${lk.scale[f]}px`);
      if (s.key !== "default") {
        const set = (k, v) => r.style.setProperty(k, v);
        const colors = { "--bg": p.bg, "--surface": p.surface, "--raised": p.raised, "--btn": p.btn, "--btn-hover": p.btn_hover, "--input": p.input,
          "--border": p.border, "--line": p.line, "--line-strong": p.line_strong, "--text": p.text, "--muted": p.muted, "--heading": p.heading,
          "--danger-border": p.danger_border, "--danger-text": p.danger_text, "--warn-bg": p.warn_bg, "--warn-text": p.warn_text, "--accent-text": lk.accent_text };
        for (const [k, v] of Object.entries(colors)) set(k, v);
        const ro = lk.roles;
        const roles = { "--secondary-container": ro.secondary_container, "--on-secondary-container": ro.on_secondary_container,
          "--primary-container": ro.primary_container, "--on-primary-container": ro.on_primary_container, "--outline": ro.outline,
          "--outline-variant": ro.outline_variant, "--sc-low": ro.surface_low, "--sc-high": ro.surface_high, "--sc-highest": ro.surface_highest };
        for (const [k, v] of Object.entries(roles)) set(k, v);
        set("--font-family", s.fonts.map((f) => `"${f}"`).join(", "));
        const pill = s.pill_buttons ? "999px" : `${s.radius}px`;
        set("--r", pill); set("--r-input", `${Math.min(s.radius, 12)}px`); set("--r-card", `${s.radius_card}px`); set("--r-box", `${s.radius_card}px`);
        set("--r-chip", `${s.radius_chip}px`); set("--r-nav", s.nav_pill ? "999px" : `${s.radius}px`);
        if (s.control_height > 0) set("--ctl-h", `${s.control_height}px`);
        if (!s.button_border) set("--btn-border", "transparent");
        set("--heading-weight", String(s.heading_weight));
        if (s.shadow > 0) set("--shadow", `0 1px ${s.shadow}px rgba(0,0,0,${p.dark ? 0.45 : 0.15})`);
        set("--chrome-alpha", `${Math.round(s.chrome_alpha * 100)}%`);
      }
      r.dataset.theme = p.dark ? "dark" : "light";
      r.dataset.themekey = lk.theme;
      r.dataset.color = lk.color;
      colorMode = lk.color;
      colorUse = lk.color_use;
      const cu = lk.color_use;
      for (const [k, v] of [["cControls", cu.controls], ["cIcons", cu.icons], ["cStatus", cu.status], ["cHeader", cu.header]]) r.dataset[k] = v ? "on" : "off";
      r.dataset.switches = s.switches ? "on" : "off";
      const wantGlass = s.backdrop !== "none";
      if (wantGlass || glassOn) {
        const got = await invoke("set_glass", { kind: s.backdrop, dark: p.dark });
        glassOn = wantGlass && got !== "none";
        glassNote = !wantGlass ? "" : got === "mica" ? " Window material: Mica." : " Mica needs Windows 11, so the window stays solid here.";
      }
      r.dataset.glass = glassOn ? "on" : "off";
      // Translucent parts only over Windows' material; without it (Windows 10)
      // they would show the desktop unblurred, so they stay solid.
      r.dataset.chrome = s.chrome_alpha < 1 && glassOn ? "translucent" : "solid";
    });
  });
  // [value, name, note, preview colors: background, surface, text, accent]
  // Shared lists from the core (view.rs), the same ones Slint uses.
  let VIEW = $state(null);
  invoke("view_info").then((v) => (VIEW = v)).catch(() => {});
  let THEMES = $derived((VIEW?.themes ?? []).map((th) => [th.key, th.name, th.note, th.key === "system" ? null : VIEW.swatches[th.key]]));
  const swatchFor = (c) => c ?? VIEW?.swatches[UI?.resolve("system") === "light" ? "light" : "dark"] ?? [];
  let ACCENT_PRESETS = $derived(VIEW?.accent_presets ?? []);
  let themeDefaultAccent = $derived(VIEW?.theme_accents[UI?.resolve(ui.theme)] ?? UI?.accents[UI?.resolve(ui.theme)] ?? "#1fa19a");

  const PLATFORMS = [
    ["windows", "Windows"],
    ["macos", "macOS"],
    ["linux", "Linux"],
    ["android", "Android"],
  ];
  const label = (os) => PLATFORMS.find((p) => p[0] === os)?.[1] ?? os;

  let tab = $state("apps");
  let recordsNote = $state("");
  let taskNote = $state("");
  let logErrorsOnly = $state(false);
  // Misc: the add form, its error, and which item's options are open.
  const miscBlank = () => ({ url: "", what: "release", branch: "", path: "", prereleases: false, on_update: "notify", folder: "", current: "" });
  let miscForm = $state(miscBlank());
  let miscAdding = $state(false);
  let miscErr = $state("");
  let miscOpen = $state(-1);
  let miscEdit = $state(miscBlank());
  async function miscAdd() {
    miscErr = "";
    try {
      await invoke("misc_add", { ...miscForm, onUpdate: miscForm.on_update, folder: miscForm.folder || null, current: miscForm.current || null });
      miscForm = miscBlank();
      miscAdding = false;
    } catch (e) {
      miscErr = String(e);
    }
  }
  function miscOptions(i, m) {
    if (miscOpen === i) return (miscOpen = -1);
    miscOpen = i;
    miscEdit = { what: m.what_key, branch: m.what.branch ?? "", path: m.what.path ?? "", prereleases: !!m.what.prereleases, on_update: m.on_update, folder: m.folder ?? "" };
  }
  const miscSave = (i) => invoke("misc_edit", { index: i, ...miscEdit, onUpdate: miscEdit.on_update, folder: miscEdit.folder || null });
  async function miscFolder(f) {
    const p = await invoke("pick_folder", { title: f.on_update === "replace" ? "Pick the folder to keep up to date" : "Pick where to save the files" });
    if (p) f.folder = p;
  }
  const miscApplyLabel = (m) => (m.on_update === "replace" ? "Update the folder" : "Download");
  let snap = $state({ apps: [], busy: 0, status: "" });
  let platform = $state("windows");
  let query = $state("");
  let addUrl = $state("");
  let addSource = $state("");
  let viewOpen = $state(false);
  let moreOpen = $state(false);
  // The row whose ⋯ menu is open (narrow list only), by app key.
  let rowMenu = $state(null);
  // Where that menu opens: fixed to the window, so the table's rounded clip can't cut it.
  let rowMenuAt = $state({ top: 0, right: 0 });
  // The Source picker shows only for a URL no known host claims (a web
  // page, a file, a Jenkins job), where choosing one can matter.
  const KNOWN_HOSTS = ["github.com", "gitlab.com", "codeberg.org", "sourceforge.net", "git.sr.ht", "itch.io"]; // until VIEW loads
  const needsSource = (u) => {
    try { const p = new URL(u.trim()); if (!/^https?:$/.test(p.protocol)) return false; const h = p.hostname.replace(/^www\./, ""); return !(VIEW?.source_hosts ?? KNOWN_HOSTS).some((k) => h === k || h.endsWith("." + k)); } catch { return false; }
  };
  const closeMenus = (e) => { if (!e.target.closest?.(".menuwrap, .selectpop, [role=listbox]")) { viewOpen = false; moreOpen = false; rowMenu = null; } };
  // The options that apply to the app's source.
  const optsFor = (app) => (VIEW?.app_options ?? []).filter((o) => !o.sources?.length || o.sources.includes(app.source_id));
  let results = $state([]);
  let selected = $state(null); // [url, os]
  let installedQuery = $state("");
  let findAll = $state(false); // Find repo: include programs with a repo and components
  let installed = $state([]);
  let altFor = $state(null); // key of the row whose "other repo" box is open
  let altUrl = $state("");

  async function loadInstalled() {
    installed = await invoke("installed", { query: installedQuery });
  }
  function link(key, url) {
    invoke("link_installed", { key, url });
    altFor = null;
    altUrl = "";
  }
  let hostOs = $state("windows"); // installed programs are always this machine's
  let openFor = $state(null); // key of the row whose candidate list is open
  let brokenIcons = $state({}); // icon URLs that failed to load
  const ORIGINS = {
    installer: "from the installer's links",
    catalog: "from the catalog",
    homepage: "linked from its homepage",
    search: "GitHub search",
  };
  const originText = (o) => ORIGINS[o] ?? o;
  const sameRepo = (a, b) => a.toLowerCase().replace(/\/$/, "") === b.toLowerCase().replace(/\/$/, "");
  const isTracked = (p, url) => p.tracked.some((t) => sameRepo(t.url, url));
  // Tags. One filter for Apps and Installed (groups apply it), one for Search.
  let filter = $state(emptyFilter());
  let searchFilter = $state(emptyFilter());
  let activeGroup = $derived(groupFor(snap.groups ?? [], filter));
  let tagsExpanded = $state({}); // tab -> true when the long tag row is open
  let groupEdit = $state(null); // { old: name | null, name }
  let tagInputFor = $state(null); // row key with an open "+ tag" box
  let tagText = $state("");
  let bulkTag = $state("");
  const appTarget = (a) => ({ kind: "app", url: a.url, os: a.platform });
  const progTarget = (p) => ({ kind: "program", key: p.key });
  function addTag(targets, tag) {
    if (tag.trim()) invoke("add_tag", { targets, tag: tag.trim() });
  }
  function saveGroup() {
    if (!groupEdit?.name.trim()) return;
    if (groupEdit.old) invoke("rename_group", { old: groupEdit.old, new: groupEdit.name });
    else invoke("save_group", { group: { name: groupEdit.name, tags: filter.tags, match_all: filter.match_all, untagged: !!filter.untagged } });
    groupEdit = null;
  }

  // "Add program" / "Edit" form for programs the scan missed.
  let manualForm = $state(null); // { key?, name, version, publisher, path }
  async function pickProgram(folder) {
    const p = await invoke("pick_program", { folder });
    if (!p || !manualForm) return;
    manualForm.path = p.path;
    if (!manualForm.name && p.name) manualForm.name = p.name;
    if (!manualForm.version && p.version) manualForm.version = p.version;
    if (!manualForm.publisher && p.publisher) manualForm.publisher = p.publisher;
    if (!manualForm.name) manualForm.name = p.path.split(/[\\/]/).pop().replace(/\.exe$/i, "");
  }
  function saveManual() {
    const f = manualForm;
    const opt = (v) => (v && v.trim() ? v.trim() : null);
    if (f.key) invoke("update_manual", { program: { key: f.key, name: f.name.trim(), version: opt(f.version), publisher: opt(f.publisher), path: opt(f.path) } });
    else invoke("add_manual", { name: f.name, version: opt(f.version), publisher: opt(f.publisher), path: opt(f.path) });
    manualForm = null;
  }
  function editManual(key) {
    const m = (snap.manual ?? []).find((x) => x.key === key);
    if (m) manualForm = { key: m.key, name: m.name, version: m.version ?? "", publisher: m.publisher ?? "", path: m.path ?? "" };
  }

  // Settings: categories on the left (upstream's sections and icons), the
  // chosen one on the right. Empty categories aren't listed; upstream's
  // import, export, repo apps and categories icons wait for those features.
  let SETTINGS_SECTIONS = $derived((VIEW?.settings_sections ?? []).map((s) => [s.key, s.name, s.icon]));
  let settingsSection = $derived(["health", "sources", "appearance", "about"].includes(ui.settings_section) && (!VIEW || SETTINGS_SECTIONS.some(([id]) => id === ui.settings_section)) ? ui.settings_section : "updates");
  let winWidth = $state(window.innerWidth);
  // Narrow windows show icons only, without changing the saved choice.
  let paneNarrow = $derived(winWidth < (VIEW?.settings_narrow_px ?? 820));
  let paneCollapsed = $derived(!!ui.settings_collapsed || paneNarrow);
  // macOS-style Settings sidebar: a search field and group labels (shown
  // only under that style; the search filters the categories).
  let setQuery = $state("");
  // Tooltips drawn by the app in each style. An element's title moves to
  // data-tip (so Windows doesn't draw its own) and stays its accessible
  // description through aria-description.
  let tip = $state(null);
  let HELP = $derived(Object.fromEntries(VIEW?.setting_help ?? []));
  let tipTimer = 0;
  function tipFor(el) {
    const t = el?.closest?.("[title], [data-tip]");
    if (!t) return null;
    if (t.hasAttribute("title")) {
      const v = t.getAttribute("title");
      t.removeAttribute("title");
      if (v) { t.dataset.tip = v; if (!t.hasAttribute("aria-label")) t.setAttribute("aria-description", v); } else delete t.dataset.tip;
    }
    return t.dataset.tip ? t : null;
  }
  function tipShow(e) {
    const t = tipFor(e.target);
    clearTimeout(tipTimer);
    if (!t) { tip = null; return; }
    tipTimer = setTimeout(() => {
      const r = t.getBoundingClientRect();
      const x = Math.min(Math.max(8, r.left), window.innerWidth - 330);
      const y = r.bottom + 6 + 60 > window.innerHeight ? r.top - 6 - 40 : r.bottom + 6;
      tip = { text: t.dataset.tip, x, y };
    }, e.type === "focusin" ? 300 : 600);
  }
  function tipHide() { clearTimeout(tipTimer); tip = null; }
  // A tag's hue under Vibrant: FNV-1a of the lower-cased name, as the core's tag_hue.
  const tagHue = (t) => { let h = 0x811c9dc5; for (const b of new TextEncoder().encode(String(t).toLowerCase())) { h ^= b; h = Math.imul(h, 0x01000193) >>> 0; } return h % 360; };
  const SET_GROUPS = { updates: "Updates", sources: "Accounts", appearance: "Personalization", about: "Discoverium" };
  const pickSection = (id) => id !== settingsSection && setUi({ settings_section: id === "updates" ? null : id });
  function goSettings(id) {
    tab = "settings";
    pickSection(id);
  }
  function paneKeys(e) {
    const btns = [...e.currentTarget.querySelectorAll("button.setitem")];
    const i = btns.indexOf(document.activeElement);
    const to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: btns.length - 1 }[e.key];
    if (to === undefined || i < 0) return;
    e.preventDefault();
    btns[(to + btns.length) % btns.length].focus();
  }
  let BUILD = $state("");
  invoke("build_info").then((b) => (BUILD = b)).catch(() => {});

  // Update health (upstream's page). Global thresholds are saved with the
  // look under upstream's keys; the core works out each app's report.
  const hasHealthIssue = (a) => !!a.health_report && !a.health_report.ignored && a.health_report.reasons.length > 0;
  // [global key, default, per-app key, label, options (null = on/off), unit], from the core.
  let HEALTH_CHECKS = $derived((VIEW?.health_checks ?? []).map((c) => [c.global, c.default, c.per_app, c.label, c.options.length ? c.options : null, c.unit]));
  const healthGlobal = (key, def) => ui[key] ?? def;
  const healthUnit = (n, unit) => (n < 1 ? "Off" : `${n} ${n === 1 ? unit.replace(/s$/, "") : unit}`);
  let healthApps = $derived(snap.apps.filter((a) => !a.health_report?.hidden));
  let healthFlagged = $derived(healthApps.filter(hasHealthIssue).sort((x, y) => x.name.localeCompare(y.name)));
  let healthIgnored = $derived(healthApps.filter((a) => a.health_report?.ignored).sort((x, y) => x.name.localeCompare(y.name)));
  const healthIgnore = (apps, how) => invoke("set_health_ignore", { apps: apps.map((a) => ({ url: a.url, os: a.platform })), how });
  const setAppSetting = (app, key, value) => invoke("set_app_settings", { apps: [{ url: app.url, os: app.platform }], values: { [key]: value } });
  const appAction = (app, action) => invoke("app_action", { apps: [{ url: app.url, os: app.platform }], action });
  let APP_OPTION_SECTIONS = $derived([...new Set((VIEW?.app_options ?? []).map((o) => o.section))]);

  // "Show" filters, per tab, saved with the look (ui.show_apps, …). Picked
  // chips combine with "or"; the row combines with the text and tag filters.
  // Each item's `show` lists the chips it matches (core view::*_show_keys).
  let SHOW = $derived(Object.fromEntries(Object.entries(VIEW?.show ?? {}).map(([tab, chips]) => [tab, chips.map((c) => [c.key, c.label, (x) => (x.show ?? []).includes(c.key)])])));
  let SHOW_TIPS = $derived(Object.fromEntries(Object.values(VIEW?.show ?? {}).flat().filter((c) => c.tip).map((c) => [c.key, c.tip])));
  const showOn = (t) => ui[`show_${t}`] ?? [];
  const passes = (t, x) => { const on = showOn(t); return !on.length || on.some((k) => (x.show ?? []).includes(k)); };
  function toggleShow(t, k) {
    const on = showOn(t);
    const next = on.includes(k) ? on.filter((x) => x !== k) : [...on, k];
    setUi({ [`show_${t}`]: next.length ? next : null });
  }
  // Text and tag filters first ("base"), then Show.
  let appsBase = $derived(snap.apps.filter((a) => matches(a.tags?.tags ?? [], filter)));
  let installedBase = $derived(installed.filter((p) => matches(p.tags?.tags ?? [], filter)));
  let resultsBase = $derived(results.filter((e) => matches(e.tags ?? [], searchFilter)));
  let shownApps = $derived(appsBase.filter((a) => passes("apps", a)));
  let shownInstalled = $derived(installedBase.filter((p) => passes("installed", p)));
  let shownResults = $derived(resultsBase.filter((e) => passes("search", e)));
  function clearFilters(t) {
    setUi({ [`show_${t}`]: null });
    if (t === "search") searchFilter = selectNone(searchFilter);
    else filter = selectNone(filter);
    if (t === "installed" && installedQuery) { installedQuery = ""; loadInstalled(); }
  }
  // Tag counts per tab, before any filter, so All picks every tag there.
  let appTags = $derived(tagCounts(snap.apps, (a) => a.tags?.tags ?? []));
  let installedTags = $derived(tagCounts(installed, (p) => p.tags?.tags ?? []));
  let searchTags = $derived(tagCounts(results, (e) => e.tags ?? []));

  // Selections, kept by key across filters and refreshes. Keys that vanish
  // from the lists are dropped.
  const appKey = (a) => `${a.url}|${a.platform}`;
  let selApps = $state({}); // appKey -> true
  let selEntries = $state({}); // entry name -> true
  let selProgs = $state({}); // program key -> true
  let confirmRemove = $state(false);
  const count = (sel) => Object.keys(sel).length;
  const prune = (sel, keys) => {
    const keep = new Set(keys);
    const next = Object.fromEntries(Object.keys(sel).filter((k) => keep.has(k)).map((k) => [k, true]));
    return Object.keys(next).length === Object.keys(sel).length ? sel : next;
  };
  $effect(() => { const n = prune(selApps, snap.apps.map(appKey)); if (n !== selApps) selApps = n; });
  $effect(() => { const n = prune(selEntries, results.filter((e) => !e.tracked).map((e) => e.name)); if (n !== selEntries) selEntries = n; });
  $effect(() => { const n = prune(selProgs, installed.map((p) => p.key)); if (n !== selProgs) selProgs = n; });
  const pick = (list, keyOf, test = () => true) => Object.fromEntries(list.filter(test).map((x) => [keyOf(x), true]));
  const toggle = (sel, k) => { const n = { ...sel }; if (n[k]) delete n[k]; else n[k] = true; return n; };
  // Bulk actions act only on selected rows that are shown; selected rows a
  // filter hides stay selected but are left out (and counted as hidden).
  let selectedApps = $derived(shownApps.filter((a) => selApps[appKey(a)]));
  let hiddenApps = $derived(count(selApps) - selectedApps.length);
  let selProgKeys = $derived(shownInstalled.filter((p) => selProgs[p.key]).map((p) => p.key));
  let hiddenProgs = $derived(count(selProgs) - selProgKeys.length);
  let selEntryNames = $derived(shownResults.filter((e) => selEntries[e.name]).map((e) => e.name));
  let hiddenEntries = $derived(count(selEntries) - selEntryNames.length);
  const selText = (n, hidden) => `${n} selected${hidden ? `, ${hidden} hidden` : ""}`;
  let selectedIds = $derived(selectedApps.map((a) => ({ url: a.url, os: a.platform })));
  let selectedUpdates = $derived(selectedApps.filter((a) => a.has_update && a.latest_asset).length);
  function bulk(cmd, args) { invoke(cmd, args); }

  // Versions: the list for the app in the details panel, a rollback warning
  // before downloading an older version, and what was downloaded.
  const coreKey = (url, os) => `${url}|${os[0].toUpperCase()}${os.slice(1)}`;
  let versionsOpen = $state(false);
  // Settings › Source-specific. Typed tokens stay in this page until saved;
  // the backend only ever reports whether each one is set.
  const TOKEN_SET = { "github-creds": "github_token_set", "gitlab-creds": "gitlab_token_set", "forgejo-creds": "forgejo_token_set" };
  let TOKENS = $derived((VIEW?.tokens ?? []).map((k) => [k.key, k.name, TOKEN_SET[k.key], k.note, k.help]));
  let tokenDraft = $state({});
  let tokenShow = $state({});
  let tokenMsg = $state({});
  let tokenTesting = $state(false);
  let proxyDraft = $state(null);
  const say = (key, ok, text) => (tokenMsg = { ...tokenMsg, [key]: { ok, text } });
  async function saveToken(key) {
    const value = (tokenDraft[key] ?? "").trim();
    if (!value) return;
    try {
      await invoke("set_source_token", { key, value });
      tokenDraft = { ...tokenDraft, [key]: "" };
      tokenShow = { ...tokenShow, [key]: false };
      say(key, true, "Saved in Credential Manager.");
    } catch (e) { say(key, false, String(e)); }
  }
  async function removeToken(key) {
    try { await invoke("set_source_token", { key, value: null }); say(key, true, "Removed."); }
    catch (e) { say(key, false, String(e)); }
  }
  async function testGithub() {
    tokenTesting = true;
    const typed = (tokenDraft["github-creds"] ?? "").trim();
    try {
      const r = await invoke("test_github_token", { token: typed || null });
      const reset = new Date(r.core_reset * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
      say("github-creds", true, `${r.authenticated ? "Works" : "No token"}: ${r.core_remaining.toLocaleString()} of ${r.core_limit.toLocaleString()} requests left this hour (refills ${reset}), searches ${r.search_remaining}/${r.search_limit} a minute.${typed ? " Not saved yet." : ""}`);
    } catch (e) { say("github-creds", false, String(e)); }
    tokenTesting = false;
  }
  async function saveProxy() {
    try {
      await invoke("set_github_proxy", { value: proxyDraft ?? "" });
      say("proxy", true, (proxyDraft ?? "").trim() ? "Saved. GitHub requests go through the proxy." : "Saved. No proxy.");
      proxyDraft = null;
    } catch (e) { say("proxy", false, String(e)); }
  }
  let confirmVersion = $state(null); // the older version awaiting "Download anyway"
  let openNotes = $state(null); // version whose notes are shown
  let openError = $state("");
  function showVersions(app) {
    selected = [app.url, app.platform];
    versionsOpen = true;
    confirmVersion = null;
    openError = "";
    invoke("load_versions", { url: app.url, os: app.platform, more: false });
  }
  function getVersion(app, v) {
    confirmVersion = null;
    invoke("download_version", { url: app.url, os: app.platform, version: v.version });
  }
  async function openDownload(app) {
    openError = "";
    try { await invoke("open_download", { url: app.url, os: app.platform }); }
    catch (e) { openError = String(e); }
  }
  const fileName = (p) => (p ?? "").split(/[\\/]/).pop();

  let dl = $derived(selected ? snap.downloads?.[coreKey(selected[0], selected[1])] : null);
  let vl = $derived(selected ? snap.versions?.[coreKey(selected[0], selected[1])] : null);
  let detail = $derived(
    selected ? snap.apps.find((a) => a.url === selected[0] && a.platform === selected[1]) : null,
  );

  async function refresh() {
    snap = await invoke("snapshot");
  }
  async function runSearch() {
    results = await invoke("search", { os: platform, query });
  }

  // Developer check (DISCOVERIUM_LAYOUT_CHECK): every page under each
  // style, with every element's box, so the styles can be compared.
  const LAYOUT_SEL = "header, h1, h2, h3, h4, nav, main, aside, section, footer, p, small, label, button, input, .select, .tab, .tabicon, .setitem, .seticon, .setsec, .setpane, .setsearch, table, tr, td, th, .tag, .badge, .card, .chips, .toolbar, .tagbar, .preview, .pvrow, .stylecard, .styles";
  function layoutPath(el) {
    const parts = [];
    for (let e = el; e && e !== document.body; e = e.parentElement) {
      const same = [...(e.parentElement?.children ?? [])].filter((s) => s.tagName === e.tagName);
      parts.push(`${e.tagName.toLowerCase()}${same.length > 1 ? `[${same.indexOf(e)}]` : ""}`);
    }
    return parts.reverse().join(">");
  }
  async function layoutCheck() {
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    const keep = { style: ui.style ?? null, settings_section: ui.settings_section ?? null };
    const pages = [["apps"], ["search"], ["installed"], ...["updates", "health", "sources", "appearance", "about"].map((s) => ["settings", s])];
    const out = {};
    for (const style of ["default", "material", "liquid", "redmond"]) {
      setUi({ style: style === "default" ? null : style });
      await sleep(1500);
      for (const [t, sec] of pages) {
        if (sec) setUi({ settings_section: sec });
        tab = t;
        await tick();
        await sleep(900);
        document.querySelectorAll(".scroll, main, .setpane, .setbody").forEach((e) => (e.scrollTop = 0));
        const rects = {};
        for (const el of document.querySelectorAll(LAYOUT_SEL)) {
          if (!el.getClientRects().length) continue;
          const r = el.getBoundingClientRect();
          rects[layoutPath(el)] = [r.x, r.y, r.width, r.height].map((v) => Math.round(v * 100) / 100);
        }
        out[`${t}${sec ? `/${sec}` : ""}|${style}`] = rects;
      }
    }
    setUi(keep);
    tab = "apps";
    await invoke("layout_check_write", { json: JSON.stringify(out) });
  }

  onMount(async () => {
    // A title that changes after the first hover (Pin / Unpin) moves to data-tip
    // too, so Windows never draws its own tooltip next to the app's.
    new MutationObserver((ms) => { for (const m of ms) if (m.target.hasAttribute?.("title") && m.target.dataset?.tip !== undefined) tipFor(m.target); })
      .observe(document.body, { subtree: true, attributes: true, attributeFilter: ["title"] });
    platform = await invoke("current_platform");
    hostOs = platform;
    await Promise.all([refresh(), runSearch(), loadInstalled()]);
    invoke("layout_check_on").then((on) => on && setTimeout(layoutCheck, 2500));
    // The store's copy wins over the quick local one.
    if (snap.ui && JSON.stringify(snap.ui) !== JSON.stringify(ui)) {
      ui = { ...snap.ui };
      UI?.apply(ui);
    }
    await listen("changed", () => {
      refresh();
      runSearch();
      loadInstalled();
    });
  });

  const fmtDate = (d) => (d ? d.slice(0, 10) : "");
  const assetText = (a) =>
    a.latest_asset && a.latest_asset_info
      ? `${a.latest_asset.name} (${a.latest_asset_info.kind}, ${a.latest_asset_info.arch ?? "any"})`
      : "no file for this platform";
</script>

{#snippet help(key)}
  <!-- (i) behind a Settings row: the row's help as a tooltip and as its
       accessible description. A click on it doesn't toggle the row. -->
  {#if HELP[key]}<span class="help" role="img" tabindex="0" aria-label="Help" aria-description={HELP[key]} title={HELP[key]}
    onclick={(e) => e.preventDefault()} onkeydown={(e) => e.key === " " && e.preventDefault()}>i</span>{/if}
{/snippet}
{#snippet icon(url, name, size)}
  {#if url && !brokenIcons[url]}
    <img class="ico" src={url} alt="" width={size} height={size} style="border-radius:{size / 5}px"
      onerror={() => (brokenIcons[url] = true)} />
  {:else}
    <div class="ph" style="width:{size}px;height:{size}px;border-radius:{size / 5}px;font-size:{size / 2}px">
      {((name ?? "?").match(/[\p{L}\p{N}]/u)?.[0] ?? "?").toUpperCase()}
    </div>
  {/if}
{/snippet}

{#snippet groupsBar()}
  {#if (snap.groups ?? []).length || groupEdit || filterActive(filter)}
  <div class="groups">
    <span class="muted">Groups</span>
    {#each snap.groups ?? [] as g (g.name)}
      {#if groupEdit && groupEdit.old === g.name}
        <input class="small" bind:value={groupEdit.name} onkeydown={(e) => e.key === "Enter" && saveGroup()} />
        <button class="mini primary" onclick={saveGroup}>Save</button>
        <button class="mini" onclick={() => (groupEdit = null)}>Cancel</button>
      {:else}
        <span class="group" class:on={activeGroup === g.name}>
          <button class="chipbtn" title={`${g.match_all ? "All" : "Any"} of: ${g.tags.join(", ")}`}
            onclick={() => (filter = activeGroup === g.name ? emptyFilter() : { tags: [...g.tags], match_all: g.match_all, untagged: !!g.untagged })}>
            ★ {g.name}
          </button>
          <button class="x" title="Rename" onclick={() => (groupEdit = { old: g.name, name: g.name })}>✎</button>
          <button class="x danger" title="Delete group" onclick={() => invoke("delete_group", { name: g.name })}>✕</button>
        </span>
      {/if}
    {/each}
    {#if groupEdit && !groupEdit.old}
      <input class="small" placeholder="Group name" bind:value={groupEdit.name} onkeydown={(e) => e.key === "Enter" && saveGroup()} />
      <button class="mini primary" onclick={saveGroup}>Save</button>
      <button class="mini" onclick={() => (groupEdit = null)}>Cancel</button>
    {:else if filterActive(filter) && !activeGroup}
      <button class="mini" onclick={() => (groupEdit = { old: null, name: "" })}>+ Save filter as group</button>
    {/if}
  </div>
  {/if}
{/snippet}

{#snippet showBar(t, base, otherFilters)}
  <div class="tagbar showbar">
    <span class="muted">Show</span>
    <button class="tag" class:on={!showOn(t).length} onclick={() => setUi({ [`show_${t}`]: null })}>All <small>{base.length}</small></button>
    {#each SHOW[t] ?? [] as [k, name, test] (k)}
      <button class="tag" class:on={showOn(t).includes(k)} title={SHOW_TIPS[k] ?? ""} onclick={() => toggleShow(t, k)}>{name} <small>{base.filter(test).length}</small></button>
    {/each}
    {#if showOn(t).length || otherFilters}
      <button class="mini" title="Show everything: clears Show, tag and text filters" onclick={() => clearFilters(t)}>Clear filters</button>
    {/if}
  </div>
{/snippet}

{#snippet nothingMatches(t)}
  <div class="empty">
    <p>Nothing matches these filters.</p>
    <button onclick={() => clearFilters(t)}>Clear filters</button>
  </div>
{/snippet}

<!-- Material Icons by Google (Apache License 2.0), the ones upstream's
     settings use; inline so nothing loads from the network. -->
{#snippet miscFields(f, adding)}
  <div class="miscform">
    {#if adding}<label><span>Project URL</span><input placeholder="A GitHub, GitLab or Codeberg project URL" bind:value={f.url} /></label>{/if}
    <label><span>What counts as an update</span>
      <Select label="What counts as an update" value={f.what} options={(VIEW?.misc_what ?? []).map(([v, l]) => ({ value: v, label: l }))} onchange={(v) => (f.what = v)} /></label>
    {#if f.what === "commit" || f.what === "file"}<label><span>Branch</span><input placeholder="The default branch" bind:value={f.branch} /></label>{/if}
    {#if f.what === "file"}<label><span>File in the repo</span><input placeholder="e.g. scripts/tool.ps1" bind:value={f.path} /></label>{/if}
    {#if f.what === "release"}<label class="check"><input type="checkbox" bind:checked={f.prereleases} /> <span>Include pre-releases</span></label>{/if}
    <label><span>On an update</span>
      <Select label="On an update" value={f.on_update} options={(VIEW?.misc_on_update ?? []).map(([v, l]) => ({ value: v, label: l }))} onchange={(v) => (f.on_update = v)} /></label>
    {#if f.on_update !== "notify"}
      <label><span>{f.on_update === "replace" ? "Linked folder" : "Save to"}</span>
        <span class="row"><input placeholder={f.on_update === "replace" ? "The folder to keep up to date" : "Downloads"} bind:value={f.folder} /><button onclick={() => miscFolder(f)}>Choose…</button></span></label>
      {#if f.on_update === "replace"}<p class="muted small">Before each update the folder is copied next to itself with the date and time in its name; you can restore it from this item's options.</p>{/if}
    {/if}
    {#if adding}<label><span>Version you have</span><input placeholder="Unknown" bind:value={f.current} title={VIEW?.misc_current_help} /></label>
      <p class="muted small">{VIEW?.misc_current_help}</p>{/if}
  </div>
{/snippet}

{#snippet matIcon(name)}
  <svg class="matic" viewBox="0 0 24 24" width="20" height="20" aria-hidden="true" fill="currentColor">
    {#each VIEW?.icons[name] ?? [] as d}<path {d} />{/each}
  </svg>
{/snippet}

{#snippet tagFilterBar(tab, info, f, set)}
  {@const limit = VIEW?.tag_row_limit ?? 24}
  {@const shownTags = visibleTags(info.counts, f, limit, tagsExpanded[tab])}
  <div class="tagbar">
    <span class="muted">Tags</span>
    {#if info.counts.length || info.untagged}
      <button class="mini" title="Pick every tag here (and Untagged), then click off the ones you don't want"
        onclick={() => set(selectAll(info))}>All</button>
      <button class="mini" title="Clear the tag filter (Show and text filters stay)" disabled={!filterActive(f)} onclick={() => set(selectNone(f))}>None</button>
    {/if}
    {#each shownTags as [t, n] (t)}
      <button class="tag tinted" style="--hue:{tagHue(t)}" class:on={f.tags.includes(t)} onclick={() => set(toggleTag(f, t))}>{t} <small>{n}</small></button>
    {:else}
      <small class="muted">no tags yet</small>
    {/each}
    {#if info.counts.length > limit}
      <button class="mini" onclick={() => (tagsExpanded = { ...tagsExpanded, [tab]: !tagsExpanded[tab] })}>
        {tagsExpanded[tab] ? "Fewer" : `+${info.counts.length - shownTags.length} more`}</button>
    {/if}
    {#if info.untagged}
      <button class="tag untagged" class:on={!!f.untagged} title="Items without any tag" onclick={() => set(toggleUntagged(f))}>Untagged <small>{info.untagged}</small></button>
    {/if}
    {#if f.tags.length > 1}
      <button class="mini" title="Switch between items with all of the picked tags and items with any of them"
        onclick={() => set({ ...f, match_all: !f.match_all })}>{f.match_all ? "All of these" : "Any of these"}</button>
    {/if}
    {#if filterActive(f)}<small class="muted nowrap">{f.tags.length + (f.untagged ? 1 : 0)} picked</small>{/if}
  </div>
{/snippet}
{#snippet tagChips(ts, target, rowKey)}
  <div class="chips">
    {#each ts?.tags ?? [] as t (t)}
      <span class="tag tinted" style="--hue:{tagHue(t)}" class:auto={ts.auto.includes(t)} title={ts.auto.includes(t) ? "guessed" : "added by you"}>
        {t}<button class="x" title="Remove tag" onclick={(e) => { e.stopPropagation(); invoke("remove_tag", { targets: [target], tag: t }); }}>×</button>
      </span>
    {/each}
    {#if tagInputFor === rowKey}
      <input class="small" placeholder="New tag" bind:value={tagText} onclick={(e) => e.stopPropagation()}
        onkeydown={(e) => { if (e.key === "Enter") { addTag([target], tagText); tagText = ""; tagInputFor = null; } else if (e.key === "Escape") tagInputFor = null; }} />
      <button class="mini primary" disabled={!tagText.trim()} onclick={(e) => { e.stopPropagation(); addTag([target], tagText); tagText = ""; tagInputFor = null; }}>Add</button>
      <button class="mini" onclick={(e) => { e.stopPropagation(); tagInputFor = null; }}>Cancel</button>
    {:else}
      <button class="mini" title="Add a tag" onclick={(e) => { e.stopPropagation(); tagInputFor = rowKey; tagText = ""; }}>+</button>
    {/if}
    <button class="mini" title="Guess again from the catalog, the name and (for apps) the repo's GitHub topics; tags you removed stay removed"
      onclick={(e) => { e.stopPropagation(); invoke("guess_tags", { targets: [target] }); }}>Guess tags</button>
  </div>
{/snippet}

<svelte:window bind:innerWidth={winWidth} onpointerover={tipShow} onfocusin={tipShow} onpointerdown={(e) => { tipHide(e); closeMenus(e); }} onscroll={tipHide} onkeydown={(e) => { if (e.key === "Escape") { tipHide(); viewOpen = false; moreOpen = false; rowMenu = null; } }} />

<main>
  <header>
    <h1>Discoverium</h1>
    <!-- Tabs: a row of buttons here; Material 3 turns this into a rail and
         macOS into a segmented control (CSS only, same buttons). -->
    <nav class="tabs" aria-label="Pages">
      <button class="tab" class:active={tab === "apps"} aria-current={tab === "apps" ? "page" : undefined} onclick={() => (tab = "apps")}><span class="tabicon" style="--hue:{VIEW?.category_hues?.apps ?? 0}">{@render matIcon("apps")}</span><span class="tablabel">Apps</span><span class="tabcount">&nbsp;({snap.apps.length})</span></button>
      <button class="tab" class:active={tab === "search"} aria-current={tab === "search" ? "page" : undefined} onclick={() => (tab = "search")}><span class="tabicon" style="--hue:{VIEW?.category_hues?.search ?? 0}">{@render matIcon("search")}</span><span class="tablabel">Search</span></button>
      <button class="tab" class:active={tab === "installed"} aria-current={tab === "installed" ? "page" : undefined} onclick={() => (tab = "installed")}><span class="tabicon" style="--hue:{VIEW?.category_hues?.installed ?? 0}">{@render matIcon("installed")}</span><span class="tablabel">Installed</span></button>
      <button class="tab" class:active={tab === "misc"} aria-current={tab === "misc" ? "page" : undefined} onclick={() => (tab = "misc")}><span class="tabicon" style="--hue:{VIEW?.category_hues?.misc ?? 0}">{@render matIcon("misc")}</span><span class="tablabel">Misc</span></button>
      <span class="tabgap"></span>
      <button class="tab gear" class:active={tab === "settings"} title="Settings" aria-label="Settings" aria-current={tab === "settings" ? "page" : undefined} onclick={() => { if (tab !== "settings") pickSection("updates"); tab = "settings"; }}><span class="tabicon" style="--hue:{VIEW?.category_hues?.settings ?? 0}">{@render matIcon("settings")}</span><span class="gearglyph">⚙</span><span class="tablabel">Settings</span></button>
    </nav>
  </header>

  <div class="body">
    <section class="main" onscroll={() => (rowMenu = null)}>
      {#if tab === "apps"}
        <div class="toolbar">
          <button onclick={() => invoke("check", { url: null, os: null })}>⟳ Check all</button>
          <input id="addurl" placeholder="A project, download page or file URL" bind:value={addUrl}
            onkeydown={(e) => e.key === "Enter" && e.currentTarget.nextElementSibling.click()} />
          {#if addSource || needsSource(addUrl)}
            <Select label="Source" value={addSource} options={(VIEW?.source_choices ?? [["", "Automatic (from the URL)"]]).map(([value, label]) => ({ value, label }))}
              onchange={(v) => (addSource = v)} />
          {/if}
          <button onclick={() => { if (addUrl.trim()) { invoke("add_url", { os: platform, url: addUrl.trim(), source: addSource || null }); addUrl = ""; addSource = ""; } }}>Add</button>
          <div class="menuwrap">
            <button aria-haspopup="true" aria-expanded={viewOpen} onclick={() => (viewOpen = !viewOpen)}>View ▾</button>
            {#if viewOpen}
              <div class="menu" role="group" aria-label="View">
                <label><span>Order</span>
                  <Select label="Order" value={ui.sortColumn ?? "nameAuthor"} options={(VIEW?.sorts ?? []).map(([v, l]) => ({ value: v, label: l }))}
                    onchange={(v) => setUi({ sortColumn: v === "nameAuthor" ? null : v })} /></label>
                <label><span>Direction</span>
                  <Select label="Direction" value={ui.sortOrder ?? "ascending"} options={[{ value: "ascending", label: "Ascending" }, { value: "descending", label: "Descending" }]}
                    onchange={(v) => setUi({ sortOrder: v === "ascending" ? null : v })} /></label>
                <label class="mcheck"><input type="checkbox" checked={!!ui.pinUpdates} onchange={(e) => setUi({ pinUpdates: e.currentTarget.checked || null })} /> <span>Apps with updates first</span></label>
                <label class="mcheck"><input type="checkbox" checked={!!ui.buryNonInstalled} onchange={(e) => setUi({ buryNonInstalled: e.currentTarget.checked || null })} /> <span>Not-installed apps last</span></label>
                <label class="mcheck"><input type="checkbox" checked={!!ui.groupByCategory} onchange={(e) => setUi({ groupByCategory: e.currentTarget.checked || null })} /> <span>Group by tag</span></label>
              </div>
            {/if}
          </div>
        </div>
        {@render groupsBar()}
        <div class="filterrow">
          {@render showBar("apps", appsBase, filterActive(filter))}
          {@render tagFilterBar("apps", appTags, filter, (f) => (filter = f))}
        </div>
        {#if snap.apps.length === 0}
          <p class="muted">No apps tracked yet. Find some in Search, or add a project URL above.</p>
        {:else}
          {#if selectedApps.length || confirmRemove}
          <div class="selbar">
            {#if confirmRemove}
              <span>Remove {selectedApps.length === 1 ? "1 app" : `${selectedApps.length} apps`} from the list? Their files and installs stay.</span>
              <button class="danger" onclick={() => { bulk("remove_many", { apps: selectedIds }); selApps = {}; confirmRemove = false; }}>Remove</button>
              <button onclick={() => (confirmRemove = false)}>Cancel</button>
            {:else}
              <span class="muted">Select</span>
              <button class="mini" onclick={() => (selApps = pick(shownApps, appKey))}>All</button>
              <button class="mini" onclick={() => (selApps = {})}>None</button>
              <button class="mini" onclick={() => (selApps = pick(shownApps, appKey, (a) => a.has_update))}>With updates</button>
              <span class="muted nowrap" title={hiddenApps ? "Hidden rows stay selected, but actions only act on the ones shown" : ""}>{selText(selectedApps.length, hiddenApps)}</span>
              {#if selectedApps.length}
                <span class="grow"></span>
                <button onclick={() => bulk("check_many", { apps: selectedIds })}>Check</button>
                <button disabled={!selectedUpdates} onclick={() => bulk("update_many", { apps: selectedIds })}>Update ({selectedUpdates})</button>
                <button onclick={() => bulk("download_many", { apps: selectedIds })}>Download</button>
                <div class="menuwrap">
                  <button aria-haspopup="true" aria-expanded={moreOpen} onclick={() => (moreOpen = !moreOpen)}>More ▾</button>
                  {#if moreOpen}
                    <div class="menu" role="group" aria-label="More actions for the selected apps" onclick={(e) => { if (e.target.closest("button")) moreOpen = false; }}>
                      <button title="Keep the selected apps at the top of the list" onclick={() => bulk("app_action", { apps: selectedIds, action: "pin" })}>Pin to top</button>
                      <button onclick={() => bulk("app_action", { apps: selectedIds, action: "unpin" })}>Unpin</button>
                      <button disabled={!selectedUpdates} title="Count the latest version of each selected app as installed" onclick={() => bulk("app_action", { apps: selectedIds, action: "mark_updated" })}>Mark as updated ({selectedUpdates})</button>
                      <button onclick={() => bulk("app_action", { apps: selectedIds, action: "enable" })}>Turn checks on</button>
                      <button class="danger" title="Skip the selected apps in update checks until you turn them back on" onclick={() => bulk("app_action", { apps: selectedIds, action: "disable" })}>Turn checks off</button>
                      <hr />
                      <input placeholder="Tag" bind:value={bulkTag} />
                      <button disabled={!bulkTag.trim()} onclick={() => addTag(selectedApps.map(appTarget), bulkTag)}>Add this tag</button>
                      <button class="danger" disabled={!bulkTag.trim()} onclick={() => invoke("remove_tag", { targets: selectedApps.map(appTarget), tag: bulkTag.trim() })}>Remove this tag</button>
                      <button title="Guess again from the catalog and GitHub topics (one GitHub call per app); tags you removed stay removed"
                        onclick={() => invoke("guess_tags", { targets: selectedApps.map(appTarget) })}>Guess tags</button>
                      <hr />
                      <button class="danger" onclick={() => { moreOpen = false; confirmRemove = true; }}>Remove from the list</button>
                    </div>
                  {/if}
                </div>
              {/if}
            {/if}
          </div>
          {/if}
          {#if !shownApps.length}{@render nothingMatches("apps")}{/if}
          <table>
            <thead><tr><th class="ck"><input type="checkbox" title="Select every app shown" aria-label="Select every app shown"
              checked={shownApps.length > 0 && selectedApps.length >= shownApps.length} indeterminate={selectedApps.length > 0 && selectedApps.length < shownApps.length}
              onchange={(e) => (selApps = e.currentTarget.checked ? pick(shownApps, appKey) : {})} /></th><th>App</th><th>Platform</th><th>Installed</th><th>Latest</th><th></th></tr></thead>
            <tbody>
              {#each shownApps as app, i (app.url + app.platform)}
                {#if app.group && app.group !== shownApps[i - 1]?.group}
                  <tr class="grouphead"><th colspan="6" scope="rowgroup">{app.group}</th></tr>
                {/if}
                <tr class:sel={selected && selected[0] === app.url && selected[1] === app.platform}
                    onclick={() => (selected = [app.url, app.platform])}>
                  <td class="ck" onclick={(e) => e.stopPropagation()}>
                    <input type="checkbox" checked={!!selApps[appKey(app)]} onchange={() => (selApps = toggle(selApps, appKey(app)))} />
                  </td>
                  <td><div class="who">{@render icon(app.icon_url, app.name, iconSize)}<div><b>{app.name}</b><br /><small class="muted">{app.author}</small>{@render tagChips(app.tags, appTarget(app), appKey(app))}</div></div></td>
                  <td>{label(app.platform)}</td>
                  <td>{app.installed_version ?? "—"}{#if app.held}<span class="badge held" title="Held at this version: updates are hidden until you release it">held</span>{/if}</td>
                  <td>
                    {#if app.has_update}<span class="accent">{app.latest_version} <span class="badge">update</span></span>
                    {:else}{app.latest_version || "…"}{#if app.installed_version && app.latest_version}<span class="badge ok">up to date</span>{/if}{/if}
                    {#if (ui.showUpdateHealthIndicator ?? true) && hasHealthIssue(app)}<button class="badge warnbadge linkbadge" title={app.health_report.labels.join("\n") + "\n(click for Settings › Update health)"} onclick={(e) => { e.stopPropagation(); goSettings("health"); }}>health</button>{/if}
                  </td>
                  <td class="actions wrap">
                    {#snippet rowActs()}
                      <button onclick={(e) => { e.stopPropagation(); rowMenu = null; invoke("check", { url: app.url, os: app.platform }); }}>Check</button>
                      <button title="Pick a version to download, older ones included" onclick={(e) => { e.stopPropagation(); rowMenu = null; showVersions(app); }}>Versions</button>
                      {#if app.latest_asset}
                        <button onclick={(e) => { e.stopPropagation(); rowMenu = null; invoke("download", { url: app.url, os: app.platform }); }}>Download</button>
                      {/if}
                    {/snippet}
                    <span class="rowacts">{@render rowActs()}</span>
                    <!-- A narrow list (the details pane is open, or a small window) folds the row's buttons into ⋯. -->
                    <span class="menuwrap rowmore">
                      <button class="mini" aria-label="Actions for {app.name}" aria-haspopup="true" aria-expanded={rowMenu === appKey(app)}
                        onclick={(e) => { e.stopPropagation(); const r = e.currentTarget.getBoundingClientRect(); rowMenuAt = { top: r.bottom + 4, right: innerWidth - r.right }; rowMenu = rowMenu === appKey(app) ? null : appKey(app); }}>⋯</button>
                      {#if rowMenu === appKey(app)}<div class="menu rowmenu" role="group" aria-label="Actions for {app.name}" style="top: {rowMenuAt.top}px; right: {rowMenuAt.right}px">{@render rowActs()}</div>{/if}
                    </span>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      {:else if tab === "installed"}
        <div class="toolbar">
          <button onclick={() => invoke("refresh_installed")}>⟳ Rescan</button>
          {#if snap.finding}
            <button class="danger" onclick={() => invoke("stop_finding")}>Stop finding ({snap.finding[0]}/{snap.finding[1]})</button>
          {:else}
            <button title="Looks up repos for programs without one: homepage links first, then GitHub search (10 a minute)"
              onclick={() => invoke("find_repos_all")}>Find repos for all</button>
          {/if}
          <input placeholder="Filter installed programs…" bind:value={installedQuery} oninput={loadInstalled} />
          <span class="muted nowrap">{shownInstalled.length} programs</span>
          <button onclick={() => (manualForm = { name: "", version: "", publisher: "", path: "" })}
            title="Add a program the scan missed (portable apps, programs without an uninstall entry)">+ Add program</button>
        </div>
        {#if manualForm}
          <div class="form">
            <b>{manualForm.key ? "Edit program" : "Add a program the scan missed"}</b>
            <div class="toolbar">
              <input placeholder="Path to the .exe or folder" bind:value={manualForm.path} />
              <button onclick={() => pickProgram(false)}>Pick .exe…</button>
              <button onclick={() => pickProgram(true)}>Pick folder…</button>
            </div>
            <div class="toolbar">
              <input placeholder="Name" bind:value={manualForm.name} />
              <input placeholder="Version (read from the .exe when it has one)" bind:value={manualForm.version} />
              <input placeholder="Publisher" bind:value={manualForm.publisher} />
            </div>
            <div class="toolbar">
              <button class="primary" disabled={!manualForm.name.trim() && !manualForm.path.trim()} onclick={saveManual}>{manualForm.key ? "Save" : "Add"}</button>
              <button onclick={() => (manualForm = null)}>Cancel</button>
            </div>
          </div>
        {/if}
        {@render groupsBar()}
        <div class="filterrow">
          {@render showBar("installed", installedBase, filterActive(filter) || !!installedQuery)}
          {@render tagFilterBar("installed", installedTags, filter, (f) => (filter = f))}
        </div>
        {#if shownInstalled.length === 0}
          {#if installed.length && (showOn("installed").length || filterActive(filter) || installedQuery)}
            {@render nothingMatches("installed")}
          {:else}
            <p class="muted">No installed programs found{installedQuery ? " for that filter" : ""}. (Detection works on Windows; macOS and Linux are coming.)</p>
          {/if}
        {/if}
        <div class="selbar">
          <span class="muted">Select</span>
          <button class="mini" onclick={() => (selProgs = pick(shownInstalled, (p) => p.key))}>All</button>
          <button class="mini" onclick={() => (selProgs = {})}>None</button>
          <button class="mini" onclick={() => (selProgs = pick(shownInstalled, (p) => p.key, (p) => p.suggestions.length || p.tracked.length))}>With a repo</button>
          <button class="mini" onclick={() => (selProgs = pick(shownInstalled, (p) => p.key, (p) => !p.tracked.length))}>Untracked</button>
          <span class="muted nowrap" title={hiddenProgs ? "Hidden rows stay selected, but actions only act on the ones shown" : ""}>{selText(selProgKeys.length, hiddenProgs)}</span>
          <span class="grow"></span>
          <button disabled={!selProgKeys.length || !!snap.finding}
            title="Homepage links first, then GitHub search (10 a minute). Stop it with the Stop button above."
            onclick={() => bulk("find_repos_many", { keys: selProgKeys, includeAll: findAll })}>Find repo for selected</button>
          <label class="muted nowrap" title="Also look up programs that already have a repo, and Windows, driver and runtime components (skipped by default)"><input type="checkbox" bind:checked={findAll} /> Include all</label>
          <button disabled={!selProgKeys.length}
            title="Only installer links, catalog matches and repos marked likely official are tracked; the rest are skipped"
            onclick={() => bulk("track_official_many", { keys: selProgKeys })}>Track official repo for selected</button>
          <span class="break"></span>
          <span class="muted">Tags</span>
          <input class="small" placeholder="tag" bind:value={bulkTag} />
          <button class="mini" disabled={!selProgKeys.length || !bulkTag.trim()}
            onclick={() => addTag(selProgKeys.map((key) => ({ kind: "program", key })), bulkTag)}>Add tag to selected</button>
          <button class="mini danger" disabled={!selProgKeys.length || !bulkTag.trim()}
            onclick={() => invoke("remove_tag", { targets: selProgKeys.map((key) => ({ kind: "program", key })), tag: bulkTag.trim() })}>Remove tag from selected</button>
          <button class="mini" disabled={!selProgKeys.length}
            onclick={() => invoke("guess_tags", { targets: selProgKeys.map((key) => ({ kind: "program", key })) })}>Guess tags for selected</button>
        </div>
        <table class="progs">
          <colgroup><col style="width: 30px" /><col /><col style="width: 120px" /><col style="width: 30%" /><col style="width: 220px" /></colgroup>
          <thead><tr><th class="ck"></th><th>Program</th><th>Version</th><th>Repos</th><th></th></tr></thead>
          <tbody>
            {#each shownInstalled as p (p.key)}
              <tr class="static">
                <td class="ck"><input type="checkbox" checked={!!selProgs[p.key]} onchange={() => (selProgs = toggle(selProgs, p.key))} /></td>
                <td><div class="who">{@render icon(p.icon_url, p.name, iconSize)}<div><b>{p.name}</b>{#if p.manual}<span class="badge">manual</span>{/if}<br /><small class="muted">{p.publisher ?? ""}</small>{@render tagChips(p.tags, progTarget(p), p.key)}</div></div></td>
                <td>{p.version ?? "—"}</td>
                <td class="repo">
                  {#each p.tracked as t (t.url)}
                    <div class="linked">
                      <span class="accent">{t.picked ? "Linked" : "Matched by name"}</span>
                      <small>{t.url}</small>
                      <button class="mini danger" title="Stop tracking this repo"
                        onclick={() => invoke("remove", { url: t.url, os: hostOs })}>Remove</button>
                    </div>
                  {/each}
                  {#if p.tracked.length === 0}
                    {#if p.suggestion}
                      <small>{p.suggestion.url}</small><br /><small class="muted">{originText(p.suggestion.origin)}</small>
                    {:else}
                      <small class="muted">{p.searched ? "No repo found online" : "No repo found"}</small>
                    {/if}
                  {/if}
                  {#if openFor === p.key}
                    <ul class="cands">
                      {#each p.suggestions as s (s.url)}
                        <li>
                          <small>{s.url}</small>
                          {#if s.likely_official}<span class="badge">likely official</span>{/if}
                          <br /><small class="muted">{originText(s.origin)}{s.stars != null ? ` · ★ ${s.stars}` : ""}{s.description ? ` · ${s.description}` : ""}</small>
                          {#if !isTracked(p, s.url)}
                            <button class="mini" onclick={() => link(p.key, s.url)}>Track</button>
                          {/if}
                        </li>
                      {:else}
                        <li class="muted">No candidates{p.searched ? "" : " yet: try Find repo"}.</li>
                      {/each}
                    </ul>
                  {/if}
                  {#if altFor === p.key}
                    <div class="toolbar alt">
                      <input placeholder="https://github.com/owner/repo" bind:value={altUrl}
                        onkeydown={(e) => e.key === "Enter" && altUrl.trim() && link(p.key, altUrl)} />
                      <button class="primary" disabled={!altUrl.trim()} onclick={() => link(p.key, altUrl)}>Link</button>
                      <button onclick={() => (altFor = null)}>Cancel</button>
                    </div>
                  {/if}
                </td>
                <td class="actions wrap">
                  {#if p.suggestion && p.suggestion.likely_official && !isTracked(p, p.suggestion.url)}
                    <button class="primary" onclick={() => link(p.key, p.suggestion.url)}>Track official repo</button>
                  {/if}
                  <button onclick={() => { invoke("find_repos", { key: p.key }); openFor = p.key; }}>{p.searched ? "Find again" : "Find repo"}</button>
                  {#if p.suggestions.length}
                    <button onclick={() => (openFor = openFor === p.key ? null : p.key)}>
                      {openFor === p.key ? "Hide" : "Candidates"} ({p.suggestions.length})
                    </button>
                  {/if}
                  <button onclick={() => { altFor = p.key; altUrl = ""; }}>{p.tracked.length ? "Add another repo" : "Use another repo"}</button>
                  {#if p.manual}
                    <button onclick={() => editManual(p.key)}>Edit</button>
                    <button class="danger" onclick={() => invoke("remove_manual", { key: p.key })}>Remove program</button>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else if tab === "misc"}
        <div class="toolbar">
          <button onclick={() => invoke("misc_check", { urls: null })} disabled={!snap.misc?.length}>⟳ Check all</button>
          <span class="grow"></span>
          <button class:primary={!miscAdding} onclick={() => { miscAdding = !miscAdding; miscErr = ""; }}>{miscAdding ? "Cancel" : "Add a script, mod or file"}</button>
        </div>
        <p class="muted">{VIEW?.misc_intro}</p>
        {#if miscAdding}
          {@render miscFields(miscForm, true)}
          {#if miscErr}<p class="err">{miscErr}</p>{/if}
          <div class="row"><button class="primary" disabled={!miscForm.url.trim()} onclick={miscAdd}>Add</button></div>
        {/if}
        {#if !snap.misc?.length && !miscAdding}<p class="muted">Nothing in Misc yet.</p>{/if}
        {#if snap.misc?.length}
          <table>
            <thead><tr><th>Item</th><th>Watching</th><th>Status</th><th></th></tr></thead>
            <tbody>
              {#each snap.misc as m, i (m.url + m.what_label)}
                <tr>
                  <td><b>{m.name}</b><br /><a class="small" href={m.url} target="_blank" rel="noreferrer">{m.url.replace(/^https:\/\//, "")}</a></td>
                  <td>{m.what_label}</td>
                  <td class:accenttext={m.has_update} class:err={!!m.error}>{m.status}</td>
                  <td class="actions">
                    {#if m.has_update && m.on_update !== "notify"}<button class="primary" onclick={() => invoke("misc_action", { index: i, action: { action: "apply" } })}>{miscApplyLabel(m)}</button>{/if}
                    {#if m.has_update}<button onclick={() => invoke("misc_action", { index: i, action: { action: "mark_seen" } })} title="Count this version as the one you have">Mark as seen</button>{/if}
                    <button onclick={() => invoke("misc_check", { urls: [m.url] })}>Check</button>
                    <button aria-expanded={miscOpen === i} onclick={() => miscOptions(i, m)}>Options</button>
                  </td>
                </tr>
                {#if miscOpen === i}
                  <tr class="miscopts"><td colspan="4">
                    {@render miscFields(miscEdit, false)}
                    <div class="row">
                      <button class="primary" onclick={() => miscSave(i)}>Save</button>
                      <span class="muted small">Changing what counts as an update starts again from the current version.</span>
                      <span class="grow"></span>
                      <button class="danger" onclick={() => { invoke("misc_action", { index: i, action: { action: "remove" } }); miscOpen = -1; }}>Remove from Misc</button>
                    </div>
                    {#if m.backups?.length}
                      <h4>Backups</h4>
                      {#each m.backups as bk, bi}
                        <div class="row"><span>{new Date(bk.at).toLocaleString()} · {bk.version?.label ?? "unknown version"} · <span class="muted small">{bk.path}</span></span>
                          <button class="mini" onclick={() => invoke("misc_action", { index: i, action: { action: "restore", index: bi } })} title="Put these files back; what is in the folder now is backed up first">Restore</button></div>
                      {/each}
                    {/if}
                  </td></tr>
                {/if}
              {/each}
            </tbody>
          </table>
        {/if}
      {:else if tab === "settings"}
        <div class="setlayout">
          <nav class="setpane" class:collapsed={paneCollapsed} aria-label="Settings categories" onkeydown={paneKeys}>
            <input class="setsearch" type="search" placeholder="Search settings" aria-label="Search settings" bind:value={setQuery} />
            {#each SETTINGS_SECTIONS.filter(([id, name]) => !setQuery.trim() || name.toLowerCase().includes(setQuery.trim().toLowerCase())) as [id, name, ic], i (id)}
              {#if SET_GROUPS[id]}<span class="setgroup">{SET_GROUPS[id]}</span>{/if}
              <button class="setitem" class:active={settingsSection === id} aria-current={settingsSection === id ? "page" : undefined}
                aria-label={id === "health" && healthFlagged.length ? `${name}, ${healthFlagged.length} flagged` : name}
                title={paneCollapsed ? name : ""} onclick={() => pickSection(id)}>
                <span class="seticon" style="--hue:{VIEW?.category_hues?.[id] ?? 0}">{@render matIcon(ic)}{#if id === "health" && healthFlagged.length}<span class="iconbadge">{healthFlagged.length}</span>{/if}</span>
                {#if !paneCollapsed}<span class="setname">{name}</span>{/if}
              </button>
            {/each}
            <span class="grow"></span>
            <button class="setitem settoggle" disabled={paneNarrow} title={paneNarrow ? "The window is too narrow for names" : paneCollapsed ? "Show names" : "Icons only"}
              aria-label={paneCollapsed ? "Show category names" : "Show icons only"} aria-expanded={!paneCollapsed}
              onclick={() => setUi({ settings_collapsed: ui.settings_collapsed ? null : true })}>
              <span class="seticon">{@render matIcon(paneCollapsed ? "expand" : "collapse")}</span>
              {#if !paneCollapsed}<span class="setname">Icons only</span>{/if}
            </button>
          </nav>
          <div class="settings setbody">
          {#if settingsSection === "updates"}
          <section class="setsec" id="set-updates">
            <h3>Updates</h3>
          <h4>Versions</h4>
          <div class="healthset">
            <label class="check"><input type="checkbox" checked={!!ui.show_prereleases} onchange={(e) => setUi({ show_prereleases: e.currentTarget.checked })} /> <span>Show pre-releases (betas, release candidates) in version lists {@render help("show_prereleases")}</span></label>
            <label><span>{VIEW?.min_age_hours_label ?? "Minimum update age"} {@render help("minimumUpdateAgeHours")}</span>
              <Select label={VIEW?.min_age_hours_label ?? "Minimum update age"} value={String(ui.minimumUpdateAgeHours ?? 0)}
                options={(VIEW?.min_age_hours ?? []).map(([h, l]) => ({ value: String(h), label: l }))}
                onchange={(v) => setUi({ minimumUpdateAgeHours: Number(v) || null })} /></label>
          </div>
          <h4>Checking</h4>
          <div class="healthset">
            <label><span>Check for updates {@render help("updateInterval")}</span>
              <Select label="Check for updates" value={String(ui.updateInterval ?? 0)}
                options={(VIEW?.intervals ?? []).map(([m, l]) => ({ value: String(m), label: l }))}
                onchange={async (v) => { setUi({ updateInterval: Number(v) || null }); await tick(); setTimeout(() => invoke("set_scheduled_task", { on: null }).catch((e) => (taskNote = String(e))), 300); }} /></label>
            <label class="check"><input type="checkbox" checked={!!ui.checkOnStart} onchange={(e) => setUi({ checkOnStart: e.currentTarget.checked || null })} /> <span>Check for updates when Discoverium opens {@render help("checkOnStart")}</span></label>
            <label class="check"><input type="checkbox" checked={!!ui.scheduledTask}
              onchange={async (e) => { const on = e.currentTarget.checked; taskNote = ""; try { await invoke("set_scheduled_task", { on }); } catch (err) { taskNote = String(err); e.currentTarget.checked = !on; } }} />
              <span>Check even when Discoverium is closed (Windows scheduled task) {@render help("scheduledTask")}</span></label>
          </div>
          {#if taskNote}<p class="err small">{taskNote}</p>{/if}
          <h4>Notifications</h4>
          <div class="healthset">
            {#each (VIEW?.alert_switches ?? []) as [key, label] (key)}
              <label class="check"><input type="checkbox" checked={!!ui[key]} onchange={(e) => setUi({ [key]: e.currentTarget.checked || null })} />
                <span>{label} {@render help(key)}</span></label>
            {/each}
          </div>
          <h4>Window</h4>
          <label class="check"><input type="checkbox" checked={!!ui.close_to_tray} onchange={(e) => setUi({ close_to_tray: e.currentTarget.checked })} /> <span>Keep running in the tray when the window is closed {@render help("close_to_tray")}</span></label>
          <p class="muted small">Off: closing the window quits Discoverium. On: it stays in the tray, where you can open it again, check for updates or quit.</p>
          </section>
          {/if}
          {#if settingsSection === "health"}
          <section class="setsec" id="set-health">
            <h3>Update health</h3>
          <p class="muted">{VIEW?.health_intro ?? ""}</p>
          <div class="healthset">
            {#each HEALTH_CHECKS as [key, def, , text, opts, unit] (key)}
              <label><span>{text} {@render help(key)}</span>
                {#if opts}
                  <Select label={text} value={String(healthGlobal(key, def))} options={opts.map((n) => ({ value: String(n), label: healthUnit(n, unit) }))}
                    onchange={(v) => setUi({ [key]: Number(v) })} />
                {:else}
                  <input type="checkbox" checked={!!healthGlobal(key, def)} onchange={(e) => setUi({ [key]: e.currentTarget.checked })} />
                {/if}
              </label>
            {/each}
            <label><span>Show an indicator in the app list {@render help("showUpdateHealthIndicator")}</span> <input type="checkbox" checked={ui.showUpdateHealthIndicator ?? true} onchange={(e) => setUi({ showUpdateHealthIndicator: e.currentTarget.checked })} /></label>
            <label><span>Hide non-installed apps {@render help("updateHealthHideNonInstalled")}</span> <input type="checkbox" checked={!!ui.updateHealthHideNonInstalled} onchange={(e) => setUi({ updateHealthHideNonInstalled: e.currentTarget.checked })} /></label>
          </div>
          {#if !healthFlagged.length && !healthIgnored.length}
            <p class="muted">No update health issues detected.</p>
          {/if}
          {#if healthFlagged.length}
            <h4>Detected apps ({healthFlagged.length})
              <button class="mini" title="Hide these warnings until each app's latest version changes" onclick={() => healthIgnore(healthFlagged, "version")}>Ignore all for this version</button></h4>
            {#each healthFlagged as app (app.url + app.platform)}
              <div class="healthrow">
                <div class="who">{@render icon(app.icon_url, app.name, 32)}<div><b>{app.name}</b> <small class="muted">{app.author} · {app.latest_version || "…"}</small>
                  <ul>{#each app.health_report.labels as l}<li>{l}</li>{/each}</ul></div></div>
                <div class="actions wrap">
                  <button onclick={() => { selected = [app.url, app.platform]; }}>Details</button>
                  <button title="Hide these warnings until the latest version changes" onclick={() => healthIgnore([app], "version")}>Ignore for this version</button>
                  <button class="danger" onclick={() => healthIgnore([app], "always")}>Ignore permanently</button>
                </div>
              </div>
            {/each}
          {/if}
          {#if healthIgnored.length}
            <h4>Ignored apps ({healthIgnored.length})</h4>
            {#each healthIgnored as app (app.url + app.platform)}
              <div class="healthrow">
                <div class="who">{@render icon(app.icon_url, app.name, 32)}<div><b>{app.name}</b><br />
                  <small class="muted">{app.health.enabled ? "Ignored for the current version" : "Ignored permanently"}</small></div></div>
                <div class="actions"><button onclick={() => healthIgnore([app], "watch")}>Restore</button></div>
              </div>
            {/each}
          {/if}
          </section>
          {/if}
          {#if settingsSection === "sources"}
          <section class="setsec" id="set-sources">
            <h3>Source-specific</h3>
          <p class="muted">{VIEW?.sources_intro ?? ""}</p>
          {#if snap.sources?.secrets_error}<p class="err">{snap.sources.secrets_error}</p>{/if}
          {#each TOKENS as [key, name, setKey, note, help] (key)}
            {@const isSet = !!snap.sources?.[setKey]}
            <div class="token">
              <div class="tokenhead"><b>{name}</b> <span class="badge" class:held={!isSet}>{isSet ? "set" : "not set"}</span></div>
              <div class="tokenrow">
                <input type={tokenShow[key] ? "text" : "password"} autocomplete="off" spellcheck="false"
                  placeholder={isSet ? "Saved. Type a new one to replace it" : "Paste a token"}
                  value={tokenDraft[key] ?? ""} oninput={(e) => (tokenDraft = { ...tokenDraft, [key]: e.currentTarget.value })}
                  onkeydown={(e) => e.key === "Enter" && saveToken(key)} />
                <button title={tokenShow[key] ? "Hide what you typed" : "Show what you typed"} onclick={() => (tokenShow = { ...tokenShow, [key]: !tokenShow[key] })}>{tokenShow[key] ? "Hide" : "Show"}</button>
                <button class="primary" disabled={!(tokenDraft[key] ?? "").trim()} onclick={() => saveToken(key)}>Save</button>
                {#if key === "github-creds"}
                  <button disabled={tokenTesting} title="Ask GitHub how many requests are left with this token (the typed one, or the saved one)" onclick={testGithub}>{tokenTesting ? "Testing…" : "Test"}</button>
                {/if}
                <button class="danger" disabled={!isSet} onclick={() => removeToken(key)}>Remove</button>
              </div>
              <small class="muted">{note} <button class="link" onclick={() => invoke("open_link", { url: help })}>How to create one</button></small>
              {#if tokenMsg[key]}<small class={tokenMsg[key].ok ? "ok" : "err"}>{tokenMsg[key].text}</small>{/if}
            </div>
          {/each}
          <div class="healthset">
            <label><span>{VIEW?.repo_rename_label ?? "Check for moved repositories"} {@render help("checkRepoRename")}</span>
              <input type="checkbox" checked={!!ui.checkRepoRename} onchange={(e) => setUi({ checkRepoRename: e.currentTarget.checked || null })} /></label>
          </div>
          <div class="token">
            <div class="tokenhead"><b>GitHub request proxy</b></div>
            <div class="tokenrow">
              <input placeholder="gh-proxy.com (leave empty for none)" spellcheck="false"
                value={proxyDraft ?? snap.sources?.gh_req_prefix ?? ""} oninput={(e) => (proxyDraft = e.currentTarget.value)}
                onkeydown={(e) => e.key === "Enter" && saveProxy()} />
              <button class="primary" disabled={proxyDraft === null} onclick={saveProxy}>Save</button>
            </div>
            <small class="muted">{VIEW?.proxy_note ?? ""}</small>
            {#if tokenMsg.proxy}<small class={tokenMsg.proxy.ok ? "ok" : "err"}>{tokenMsg.proxy.text}</small>{/if}
          </div>
          </section>
          {/if}
          {#if settingsSection === "appearance"}
          <section class="setsec" id="set-appearance">
            <h3>Appearance</h3>
          <h4>App list</h4>
          <div class="healthset">
            <label><span>Order {@render help("sortColumn")}</span>
              <Select label="Order" value={ui.sortColumn ?? "nameAuthor"}
                options={(VIEW?.sorts ?? []).map(([v, l]) => ({ value: v, label: l }))}
                onchange={(v) => setUi({ sortColumn: v === "nameAuthor" ? null : v })} /></label>
            <label><span>Direction</span>
              <Select label="Direction" value={ui.sortOrder ?? "ascending"}
                options={[{ value: "ascending", label: "Ascending" }, { value: "descending", label: "Descending" }]}
                onchange={(v) => setUi({ sortOrder: v === "ascending" ? null : v })} /></label>
            <label class="check"><input type="checkbox" checked={!!ui.pinUpdates} onchange={(e) => setUi({ pinUpdates: e.currentTarget.checked || null })} /> <span>Apps with updates first {@render help("pinUpdates")}</span></label>
            <label class="check"><input type="checkbox" checked={!!ui.buryNonInstalled} onchange={(e) => setUi({ buryNonInstalled: e.currentTarget.checked || null })} /> <span>Not-installed apps last {@render help("buryNonInstalled")}</span></label>
            <label class="check"><input type="checkbox" checked={!!ui.groupByCategory} onchange={(e) => setUi({ groupByCategory: e.currentTarget.checked || null })} /> <span>Group by tag {@render help("groupByCategory")}</span></label>
          </div>
          <h4>{VIEW?.style_heading ?? "Style"}</h4>
          <div class="styles">
            {#each VIEW?.styles ?? [] as st (st.key)}
              <button class="stylecard" class:on={(ui.style ?? "default") === st.key} aria-pressed={(ui.style ?? "default") === st.key} onclick={() => setUi({ style: st.key === "default" ? null : st.key })}>
                <b>{st.name}</b><small class="muted">{st.note}</small>
              </button>
            {/each}
          </div>
          <p class="muted small stylenote">{VIEW?.style_note ?? ""}{glassNote}</p>
          <h4>{VIEW?.color_heading ?? "Color"}</h4>
          <div class="styles colors">
            {#each VIEW?.colors ?? [] as c (c.key)}
              <button class="stylecard" class:on={colorMode === c.key} aria-pressed={colorMode === c.key} onclick={() => chooseColor(c.key)}>
                <b>{c.name}</b><small class="muted">{c.note}</small>
              </button>
            {/each}
          </div>
          <h4 id="color-use">{VIEW?.color_use_heading ?? "Use color on"}</h4>
          <p class="muted">{colorMode === "custom" ? "Each switch is saved as you change it." : "Pick Custom to choose each one."}</p>
          <div class="setsec colorset">
            {#each VIEW?.color_elements ?? [] as [key, name, note] (key)}
              <label class="check" class:off={colorMode !== "custom"}><input type="checkbox" checked={!!colorUse[COLOR_FLAG[key]]} disabled={colorMode !== "custom"}
                  onchange={(e) => setUi({ [key]: e.currentTarget.checked || null })} />
                <span class="cklabel"><span>{name}</span><small class="muted">{note}</small></span></label>
            {/each}
          </div>
          <h4>{VIEW?.preview_heading ?? "Preview"}</h4>
          <!-- How the controls look in the chosen style (nothing here is saved). -->
          <div class="preview" aria-label="Preview of the controls in this style">
            <div class="pvrow">
              <button class="primary" tabindex="-1">Primary</button><button tabindex="-1">Secondary</button><button class="danger" tabindex="-1">Remove</button>
              <button class="mini" tabindex="-1">Small</button><button disabled tabindex="-1">Disabled</button>
            </div>
            <div class="pvrow">
              <label class="pvsw"><input type="checkbox" class="sw" checked tabindex="-1" /> On</label>
              <label class="pvsw"><input type="checkbox" class="sw" tabindex="-1" /> Off</label>
              <label class="pvck"><input type="checkbox" class="box" checked tabindex="-1" /> Selected</label>
              <label class="pvck"><input type="checkbox" class="box" tabindex="-1" /> Not selected</label>
              <Select tabindex={-1} value="a" options={[{ value: "a", label: "Dropdown" }, { value: "b", label: "Second" }]} />
            </div>
            <div class="pvrow">
              <input placeholder="Text field" tabindex="-1" />
              <input class="setsearch pvsearch" type="search" placeholder="Search" tabindex="-1" />
            </div>
            <div class="pvrow"><span class="tag tinted" style="--hue:{tagHue('games')}">games</span><span class="tag tinted" style="--hue:{tagHue('media')}">media</span><span class="tag tinted" style="--hue:{tagHue('utilities')}">utilities</span>
              <span class="badge">update</span><span class="badge ok">up to date</span><span class="badge bad">check failed</span>
              <span class="seticon" style="--hue:{VIEW?.category_hues?.updates ?? 0}">{@render matIcon("update")}</span><span class="seticon" style="--hue:{VIEW?.category_hues?.health ?? 0}">{@render matIcon("health")}</span><span class="seticon" style="--hue:{VIEW?.category_hues?.appearance ?? 0}">{@render matIcon("palette")}</span></div>
            <div class="pvrow tagbar showbar"><span class="muted">Show</span><button class="tag on" tabindex="-1">All <small>3</small></button><button class="tag" tabindex="-1">Updates <small>1</small></button><button class="tag" tabindex="-1">Held <small>0</small></button>
              <span class="badge">update</span></div>
          </div>
          <h4>Theme</h4>
          <div class="themes">
            {#each THEMES as [value, name, note, colors] (value)}
              <button class="theme" class:on={(ui.theme ?? "system") === value} onclick={() => setUi({ theme: value })}>
                <span class="swatch">{#each swatchFor(colors) as c}<span style="background:{c}"></span>{/each}</span>
                <b>{name}</b>
                {#if note}<small class="muted">{note}</small>{/if}
              </button>
            {/each}
          </div>
          <h4>Accent color</h4>
          <div class="accents">
            {#each ACCENT_PRESETS as c (c)}
              <button class="dot" class:on={(ui.accent ?? themeDefaultAccent) === c} style="background:{c}" title={c} aria-label={`Accent ${c}`}
                onclick={() => setUi({ accent: c })}></button>
            {/each}
            <input type="color" value={ui.accent ?? themeDefaultAccent} title="Pick any color" oninput={(e) => setUi({ accent: e.currentTarget.value })} />
            <button disabled={!ui.accent} onclick={() => setUi({ accent: null })}>Reset to the theme's color</button>
          </div>
          <p class="muted">Text on accent-colored buttons switches between black and white, whichever is easier to read.</p>
          <h4>Layout</h4>
          <label class="check"><input type="checkbox" checked={!!ui.compact} onchange={(e) => setUi({ compact: e.currentTarget.checked })} /> <span>Compact: smaller spacing and icons, more rows on screen {@render help("compact")}</span></label>
          </section>
          {/if}
          {#if settingsSection === "about"}
          <section class="setsec" id="set-about">
            <h3>About</h3>
            <p>{VIEW?.about_text ?? ""}</p>
            <p class="muted small">{VIEW?.about_credits ?? ""}</p>
            <p class="muted">Settings are saved with your apps and apply right away.</p>
            {#if BUILD}<p class="build">Build {BUILD}</p>{/if}
            <p class="muted small">{VIEW?.icon_licence ?? ""}</p>
            <h4>Export and import</h4>
            <p class="muted small">An export holds your apps, tags, groups, Misc items and settings; tokens are never in it. Import adds the apps you don't track yet. Obtainium's format is for Discoverium or Obtainium on Android.</p>
            <div class="row wrap">
              <button onclick={async () => { try { const p = await invoke("export_apps", { format: "discoverium" }); if (p) recordsNote = "Saved " + p; } catch (e) { recordsNote = String(e); } }}>Export…</button>
              <button onclick={async () => { try { const p = await invoke("export_apps", { format: "obtainium" }); if (p) recordsNote = "Saved " + p; } catch (e) { recordsNote = String(e); } }}>Export for Obtainium…</button>
              <button onclick={async () => { try { const t = await invoke("import_apps"); if (t) recordsNote = t; } catch (e) { recordsNote = String(e); } }}>Import…</button>
            </div>
            {#if recordsNote}<p class="muted small">{recordsNote}</p>{/if}
            <h4>Activity log</h4>
            <div class="row wrap">
              <button class="mini" onclick={() => invoke("show_log_file").catch((e) => (recordsNote = String(e)))}>Show the log file</button>
              <button class="mini" disabled={!snap.log?.length} onclick={() => invoke("clear_log")}>Clear</button>
              <label class="check"><input type="checkbox" bind:checked={logErrorsOnly} /> <span>Errors only</span></label>
            </div>
            <div class="logbox" role="log" aria-label="Activity log">
              {#each (snap.log ?? []).filter((l) => !logErrorsOnly || l.error).toReversed() as l}
                <div class:err={l.error}><span class="muted">{new Date(l.at).toLocaleString()}</span> {l.text}</div>
              {:else}<div class="muted">Nothing logged yet.</div>{/each}
            </div>
          </section>
          {/if}
          </div>
        </div>
      {:else}
        <div class="toolbar">
          <label>Platform
            <Select label="Platform" value={platform} options={PLATFORMS.map(([v, l]) => ({ value: v, label: l }))}
              onchange={(v) => { platform = v; selEntries = {}; runSearch(); }} />
          </label>
          <input placeholder="Search apps…" bind:value={query} oninput={() => { selEntries = {}; runSearch(); }} />
          <span class="muted">{results.length} apps</span>
        </div>
        <div class="filterrow">
          {@render showBar("search", resultsBase, filterActive(searchFilter))}
          {@render tagFilterBar("search", searchTags, searchFilter, (f) => (searchFilter = f))}
        </div>
        {#if results.length && !shownResults.length}{@render nothingMatches("search")}{/if}
        <div class="selbar">
          <span class="muted">Select</span>
          <button class="mini" onclick={() => (selEntries = pick(shownResults, (e) => e.name, (e) => !e.tracked))}>All</button>
          <button class="mini" onclick={() => (selEntries = {})}>None</button>
          <span class="muted nowrap" title={hiddenEntries ? "Hidden results stay selected, but Add selected only adds the ones shown" : ""}>{selText(selEntryNames.length, hiddenEntries)}</span>
          <span class="grow"></span>
          <button class="primary" disabled={!selEntryNames.length}
            onclick={() => { bulk("add_entries", { os: platform, names: selEntryNames }); selEntries = {}; }}>Add selected</button>
        </div>
        <div class="cards">
          {#each shownResults as e (e.name)}
            <article class="card" class:picked={selEntries[e.name]}>
              <input type="checkbox" disabled={e.tracked} checked={e.tracked || !!selEntries[e.name]}
                title={e.tracked ? "Already tracked" : "Select"} onchange={() => (selEntries = toggle(selEntries, e.name))} />
              {@render icon(e.icon_url, e.name, 48)}
              <div class="grow">
                <div><b>{e.name}</b> {#if e.verified}<span class="accent">✔ verified</span>{/if}</div>
                <small class="muted">{e.author ?? ""}</small>
                <p>{e.description}</p>
                <small class="muted">{e.categories.join(", ")}</small>
              </div>
              <button disabled={e.tracked} onclick={() => invoke("add_entry", { os: platform, name: e.name })}>
                {e.tracked ? "Added" : "Add"}
              </button>
            </article>
          {/each}
        </div>
      {/if}
    </section>

    {#if detail && tab === "apps"}
      <aside>
        <div class="row"><div class="who">{@render icon(detail.icon_url, detail.name, 64)}<h2>{detail.name}</h2></div><button class="x" onclick={() => (selected = null)}>✕</button></div>
        <div class="muted">by {detail.author}</div>
        <a href={detail.url} target="_blank" class="accent">{detail.url}</a>
        <dl>
          <dt>Platform</dt><dd>{label(detail.platform)}</dd>
          <dt>Installed</dt><dd>{detail.installed_version ?? "not installed"}</dd>
          <dt>Latest</dt><dd>{detail.latest_version}</dd>
          <dt>Released</dt><dd>{fmtDate(detail.release_date)}</dd>
          <dt>Download</dt><dd>{assetText(detail)}</dd>
        </dl>
        <div class="toolbar">
          {#if detail.latest_asset}<button class="primary" onclick={() => invoke("download", { url: detail.url, os: detail.platform })}>⬇ Download</button>{/if}
          <button onclick={() => invoke("check", { url: detail.url, os: detail.platform })}>Check</button>
          <button title="Guess again from the catalog and the repo's GitHub topics; tags you removed stay removed"
            onclick={() => invoke("guess_tags", { targets: [appTarget(detail)] })}>Guess tags</button>
          <button class:active={versionsOpen} onclick={() => (versionsOpen ? (versionsOpen = false) : showVersions(detail))}>Versions</button>
          <button class="danger" onclick={() => { invoke("remove", { url: detail.url, os: detail.platform }); selected = null; }}>Remove</button>
        </div>
        {#if detail.health_report}
          {@const hr = detail.health_report}
          {#if hr.reasons.length && !hr.ignored}
            <div class="warn"><b>Update health</b> <button class="link" onclick={() => goSettings("health")}>Open in Settings</button>
              <ul>{#each hr.labels as l}<li>{l}</li>{/each}</ul>
              <button class="mini" onclick={() => healthIgnore([detail], "version")}>Ignore for this version</button>
              <button class="mini danger" onclick={() => healthIgnore([detail], "always")}>Ignore permanently</button></div>
          {:else if hr.ignored}
            <div class="muted">Update health checks are ignored for this app ({detail.health.enabled ? "for the current version" : "permanently"}).
              <button class="mini" onclick={() => healthIgnore([detail], "watch")}>Restore</button></div>
          {/if}
          <details class="healthover">
            <summary>Update health settings for this app</summary>
            {#each HEALTH_CHECKS as [key, def, over, text, opts, unit] (over)}
              {@const cur = detail.settings?.[over] ?? ""}
              {@const g = healthGlobal(key, def)}
              <label><span>{text} {@render help(key)}</span>
                <Select label={text} value={String(cur)}
                  options={[{ value: "", label: `Use global (${opts ? healthUnit(g, unit) : g ? "on" : "off"})` }, { value: "off", label: "Off" },
                    ...(opts ? opts.filter((n) => n > 0).map((n) => ({ value: String(n), label: healthUnit(n, unit) })) : [{ value: "on", label: "On" }])]}
                  onchange={(v) => setAppSetting(detail, over, v || null)} />
              </label>
            {/each}
          </details>
        {/if}
        {#if detail.pending_repo_rename_url}
          <div class="warn">The project seems to have moved to <b>{detail.pending_repo_rename_url}</b>.
            <button class="mini primary" onclick={() => appAction(detail, "accept_rename")}>Follow it</button>
            <button class="mini" onclick={() => appAction(detail, "dismiss_rename")}>Dismiss</button></div>
        {/if}
        {#if detail.disabled}
          <div class="warn">Checks are off for this app: it is skipped by Check all and shows no update badge.
            <button class="mini" onclick={() => appAction(detail, "enable")}>Turn checks back on</button></div>
        {/if}
        {#if detail.skipped_version}
          <div class="muted">Version {detail.skipped_version} is skipped: it shows no update badge.
            <button class="mini" onclick={() => appAction(detail, "unskip_version")}>Unskip</button></div>
        {/if}
        <div class="toolbar wrap">
          {#if detail.has_update}
            <button title="Hide this version's update; a newer one shows again" onclick={() => appAction(detail, "skip_version")}>Skip this version</button>
            <button title="Count the latest version as installed" onclick={() => appAction(detail, "mark_updated")}>Mark as updated</button>
          {/if}
          {#if detail.installed_version}
            <button title="Forget the installed version" onclick={() => appAction(detail, "reset_install_status")}>Reset install status</button>
          {/if}
          <button title={detail.pinned ? "Stop keeping this app at the top of the list" : "Keep this app at the top of the list"} onclick={() => appAction(detail, detail.pinned ? "unpin" : "pin")}>{detail.pinned ? "Unpin" : "Pin to top"}</button>
          {#if !detail.disabled}
            <button class="danger" title="Skip this app in update checks until you turn it back on" onclick={() => appAction(detail, "disable")}>Turn off checks</button>
          {/if}
        </div>
        <details class="healthover appopts">
          <summary>{VIEW?.app_options_heading ?? "Options for this app"}</summary>
          {#each APP_OPTION_SECTIONS.filter((s) => optsFor(detail).some((o) => o.section === s)) as sec (sec)}
            <h4>{sec}</h4>
            {#each optsFor(detail).filter((o) => o.section === sec) as o (o.key)}
              {@const raw = detail.option_text?.[o.key] ?? detail.settings?.[o.key]}
              <label><span>{o.label} <span class="help" role="img" tabindex="0" aria-label="Help" aria-description={o.help} title={o.help}
                onclick={(e) => e.preventDefault()} onkeydown={(e) => e.key === " " && e.preventDefault()}>i</span></span>
                {#if o.kind === "switch"}
                  <input type="checkbox" checked={raw == null ? o.default_on : raw === true || raw === "true"}
                    onchange={(e) => setAppSetting(detail, o.key, e.currentTarget.checked === o.default_on ? null : e.currentTarget.checked)} />
                {:else if o.kind === "choice"}
                  <Select label={o.label} value={raw == null ? "" : String(raw)} options={o.choices.map(([value, label]) => ({ value, label }))}
                    onchange={(v) => setAppSetting(detail, o.key, v === "" ? null : o.key === "minimumUpdateAgeDays" ? Number(v) : v)} />
                {:else}
                  <input class="optext" spellcheck="false" placeholder={o.placeholder} value={raw == null ? "" : String(raw)}
                    oninput={(e) => setAppSetting(detail, o.key, e.currentTarget.value || null)}
                    onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
                {/if}
              </label>
            {/each}
          {/each}
          <small class="muted">Saved as you change them, and used from the next check.</small>
        </details>
        {#if detail.held}
          <div class="warn">Held at {detail.installed_version ?? "this version"}: no update badge, and "With updates" / "Update selected" skip it.
            <button class="mini" onclick={() => invoke("set_hold", { url: detail.url, os: detail.platform, hold: false })}>Release hold</button></div>
        {/if}
        {#if dl}
          <div class="form">
            <div><b>Downloaded {dl.version}</b>: {fileName(dl.path)}</div>
            <small class="muted">{dl.verified ? "✔ Checksum verified against the release" : "The release publishes no checksum, so it couldn't be verified"}</small>
            <div class="toolbar">
              {#if dl.kind === "installer"}
                <button class="primary" title="Opens the installer. Discoverium doesn't install or uninstall anything by itself." onclick={() => openDownload(detail)}>Run installer</button>
              {:else}
                <button onclick={() => openDownload(detail)}>Show in folder</button>
                <small class="muted">{dl.kind === "archive" ? "Portable: unpack it where you like; nothing to install." : ""}</small>
              {/if}
              {#if !detail.held && dl.version !== detail.latest_version}
                <button title="Hide the update badge for this app until you release it" onclick={() => invoke("set_hold", { url: detail.url, os: detail.platform, hold: true })}>Stay on this version</button>
              {/if}
            </div>
            {#if openError}<div class="warn">{openError}</div>{/if}
          </div>
        {/if}
        {#if versionsOpen}
          <h3>Versions</h3>
          {#if confirmVersion}
            <div class="warn">
              <b>Going back from {detail.installed_version} to {confirmVersion.version}.</b>
              Some installers refuse to install an older version over a newer one, so you may need to uninstall first (Discoverium never uninstalls anything).
              Settings saved by the newer version may not work in the older one.
              <div class="toolbar" style="margin:8px 0 0">
                <button class="primary" onclick={() => getVersion(detail, confirmVersion)}>Download {confirmVersion.version}</button>
                <button onclick={() => (confirmVersion = null)}>Cancel</button>
              </div>
            </div>
          {/if}
          {#if vl?.error}<div class="warn">{vl.error}</div>{/if}
          <ul class="versions">
            {#each (vl?.items ?? []).filter((v) => ui.show_prereleases || !v.prerelease || v.installed) as v (v.version)}
              <li class:off={!v.asset}>
                <div class="v">
                  <b>{v.version}</b>
                  {#if v.installed}<span class="badge">installed</span>{/if}
                  {#if v.latest}<span class="badge">latest</span>{/if}
                  {#if v.prerelease}<span class="badge held">pre-release</span>{/if}
                  <br /><small class="muted">{fmtDate(v.date)}{v.asset ? ` · ${v.asset.name}` : ""}{v.asset?.digest ? " · checksum" : ""}</small>
                  {#if !v.asset}<br /><small class="muted">{v.no_file}</small>{/if}
                  {#if openNotes === v.version}<pre>{v.notes || "No release notes."}</pre>{/if}
                </div>
                <button class="mini" onclick={() => (openNotes = openNotes === v.version ? null : v.version)}>{openNotes === v.version ? "Hide notes" : "Notes"}</button>
                <button class="mini" disabled={!v.asset} title={v.asset ? `Download ${v.asset.name}` : v.no_file}
                  onclick={() => (v.older ? (confirmVersion = v) : getVersion(detail, v))}>Download</button>
              </li>
            {/each}
          </ul>
          {#if vl?.loading}<p class="muted"><span class="spin"></span> Loading releases…</p>
          {:else if vl?.more}<button onclick={() => invoke("load_versions", { url: detail.url, os: detail.platform, more: true })}>Load more (one GitHub request)</button>
          {:else if vl && !vl.items.length && !vl.error}<p class="muted">No releases found.</p>{/if}
          {#if !ui.show_prereleases && (vl?.items ?? []).some((v) => v.prerelease && !v.installed)}
            <p class="muted">Pre-releases are hidden; turn them on in Settings.</p>
          {/if}
        {:else}
          <h3>Changelog</h3>
          <pre>{detail.changelog ?? "—"}</pre>
        {/if}
      </aside>
    {/if}
  </div>

  {#if tab === "apps"}
    <!-- Material 3's floating action button: jumps to the add field. -->
    <button class="fab" aria-label="Add app" title="Add an app from its project URL" onclick={() => { const f = document.getElementById("addurl"); f?.focus(); f?.scrollIntoView({ block: "center" }); }}>{@render matIcon("add")}<span>Add app</span></button>
  {/if}
  {#if tip}<div class="tip" role="tooltip" id="apptip" style="left:{tip.x}px; top:{tip.y}px">{tip.text}</div>{/if}
  <footer>{#if snap.busy > 0}<span class="spin"></span>{/if}{snap.status}</footer>
</main>

<style>
  /* Colors come from the theme variables in index.html; spacing from the
     density below ("compact" in Settings). */
  :global(:root) { --gap: 8px; --pad-btn: 6px 12px; --pad-cell: 8px; --pad-main: 12px 16px; --font: 14px; }
  :global([data-density="compact"]) { --gap: 4px; --pad-btn: 4px 8px; --pad-cell: 4px 8px; --pad-main: 8px 12px; --font: 13px; }
  :global(body) { margin: 0; font-family: var(--font-family, "Segoe UI"), system-ui, sans-serif; font-size: var(--font); background: var(--bg); color: var(--text); }
  main { display: flex; flex-direction: column; height: 100vh; }
  header { display: flex; gap: var(--gap); align-items: center; padding: 12px 16px; border-bottom: 1px solid var(--line-strong); }
  :global([data-density="compact"]) header { padding: 8px 12px; }
  h1 { font-size: var(--fs-p, 20px); margin: 0 12px 0 0; font-weight: 600; }
  button { background: var(--btn); color: inherit; border: 1px solid var(--btn-border, var(--border)); border-radius: var(--r, 6px); padding: var(--pad-btn); cursor: pointer; font: inherit; min-height: var(--ctl-h, 0); }
  button:hover { background: var(--btn-hover); }
  button:disabled { opacity: .5; cursor: default; }
  button:focus-visible, input:focus-visible, select:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
  button.active, button.primary { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
  button.danger { border-color: var(--danger-border); color: var(--danger-text); }
  input, select { background: var(--input); color: inherit; border: 1px solid var(--border); border-radius: var(--r-input, 6px); padding: var(--pad-btn); font: inherit; }
  input { flex: 1; }
  .body { flex: 1; display: flex; min-height: 0; }
  /* min-width 0: the list shrinks beside the details pane instead of running under it. */
  .main { flex: 1; min-width: 0; padding: var(--pad-main); overflow: auto; container: list / inline-size; }
  .rowmore { display: none; }
  .menu.rowmenu { position: fixed; min-width: 160px; }
  .menu.rowmenu > button { margin: 0; }
  @container list (max-width: 760px) {
    .rowacts { display: none; }
    .rowmore { display: inline-block; }
    td.actions { width: 44px; }
  }
  .toolbar { display: flex; gap: var(--gap); align-items: center; margin-bottom: 12px; }
  table { width: 100%; border-collapse: collapse; }
  table.progs { table-layout: fixed; } table.progs td { overflow-wrap: anywhere; vertical-align: top; }
  th { text-align: left; font-weight: 600; color: var(--heading); font-size: 13px; padding: 8px 8px; }
  td { padding: var(--pad-cell); border-top: 1px solid var(--line); vertical-align: middle; }
  tr { cursor: pointer; } tr.static { cursor: default; }
  .linked { display: flex; gap: var(--gap); align-items: center; margin-bottom: 4px; }
  .cands { list-style: none; margin: 8px 0 0; padding: 0; } .cands li { padding: 8px 0; border-top: 1px dashed var(--line-strong); }
  button.mini { padding: 2px 8px; font-size: 12px; margin-left: 8px; }
  .nowrap { white-space: nowrap; } label input[type="checkbox"] { flex: none; }
  .alt { margin: 8px 0 0; } tr:hover td, tr.sel td { background: var(--raised); }
  .actions { text-align: right; white-space: nowrap; } .actions button { margin-left: 8px; }
  .actions.wrap { white-space: normal; } .actions.wrap button { margin: 0 0 4px 4px; }
  .muted { color: var(--muted); } .accent { color: var(--accent-text); }
  a { color: var(--accent-text); }
  .badge { background: var(--accent); color: var(--on-accent); border-radius: 10px; padding: 1px 8px; font-size: 11px; margin-left: 4px; white-space: nowrap; }
  .badge.held { background: var(--warn-bg); color: var(--warn-text); border: 1px solid var(--warn-text); }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(420px, 1fr)); gap: 12px; }
  .card { display: flex; gap: 12px; align-items: center; background: var(--raised); border: 1px solid var(--line-strong); border-radius: var(--r-card, 10px); padding: 12px; box-shadow: var(--shadow, none); }
  :global([data-density="compact"]) .card { padding: 8px; gap: 8px; }
  .selbar { display: flex; gap: 8px; align-items: center; margin: -4px 0 12px; padding: 8px 8px; background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-box, 8px); flex-wrap: wrap; box-shadow: var(--shadow, none); }
  .selbar button.mini { margin-left: 0; }
  th.ck, td.ck { width: 22px; padding-right: 0; } input[type="checkbox"], input[type="radio"] { flex: none; width: 16px; height: 16px; accent-color: var(--accent); }
  .card.picked { border-color: var(--accent); }
  .groups, .tagbar { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin: 0 0 8px; }
  .tag.untagged { font-style: italic; }
  .warnbadge { background: #c77d10; color: #fff; }
  .linkbadge { border: 0; cursor: pointer; font: inherit; font-size: 0.8em; }
  .setlayout { display: flex; gap: 24px; align-items: flex-start; min-height: 100%; }
  .setpane { position: sticky; top: 0; display: flex; flex-direction: column; gap: 2px; width: var(--pane, 240px); flex: none; padding: var(--sp-xs, 4px); border-right: 1px solid var(--line); min-height: calc(100vh - 130px); }
  .setpane.collapsed { width: var(--pane-c, 56px); }
  .setitem { display: flex; align-items: center; gap: 12px; width: 100%; text-align: left; border: 0; background: transparent; color: var(--text); padding: 8px 12px; border-radius: var(--r-nav, 8px); }
  .setitem:hover:not(:disabled) { background: var(--btn-hover); }
  .setitem.active { background: color-mix(in srgb, var(--accent) 22%, transparent); color: var(--text); font-weight: 600; }
  .setitem.active .seticon { color: var(--accent); }
  .setitem:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  .setitem:disabled { opacity: 0.5; cursor: default; }
  .setpane.collapsed .setitem { justify-content: center; padding: 8px 0; }
  .settoggle { color: var(--muted); }
  .seticon { position: relative; display: inline-flex; flex: none; }
  .iconbadge { position: absolute; top: -6px; right: -9px; min-width: 16px; height: 16px; padding: 0 4px; border-radius: 8px; background: #c77d10; color: #fff; font-size: 10px; font-weight: 700; line-height: 16px; text-align: center; box-sizing: border-box; }
  .setbody { flex: 1; min-width: 0; }
  .setsec > h3 { margin-top: 4px; font-size: 1.25em; }
  .small { font-size: 0.85em; }
  .build { display: block; margin-top: 8px; }
  .healthset { display: grid; gap: 8px; max-width: 640px; }
  .healthset label, .healthover label { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .healthrow { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; padding: 8px 0; border-bottom: 1px solid var(--line); }
  .healthrow ul, .warn ul { margin: 4px 0; padding-left: 16px; }
  .healthover { margin: 8px 0; }
  .miscform { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: 8px 12px; align-items: center; max-width: 720px; margin: 8px 0; }
  .miscform > label { display: contents; }
  .miscform > label.check, .miscform > p { grid-column: 1 / -1; display: flex; }
  .miscform input:not([type="checkbox"]) { width: 100%; }
  .miscform .row { display: flex; gap: 8px; }
  tr.miscopts td { background: transparent; }
  .accenttext { color: var(--accent-text, var(--accent)); }
  .logbox { max-height: 320px; overflow: auto; font-size: 12px; line-height: 1.5; border: 1px solid var(--border); border-radius: 6px; padding: 8px 8px; }
  .row.wrap { flex-wrap: wrap; }
  tr.grouphead th { text-align: left; padding: 16px 8px 8px; font-size: 13px; font-weight: 600; color: var(--muted); border-bottom: 1px solid var(--border); background: transparent; }
  .appopts h4 { margin: 12px 0 2px; }
  .appopts input.optext { width: 13em; min-width: 0; }
  .healthover label { margin: 4px 0; font-size: 0.92em; }
  .empty { padding: 16px; text-align: center; border: 1px dashed var(--line); border-radius: 8px; margin: 8px 0; }
  .empty p { margin: 0 0 8px; color: var(--muted); }
  .groups { padding: 0 0 8px; border-bottom: 1px solid var(--line); }
  /* Show and Tags share one wrapping row. */
  .filterrow { display: flex; flex-wrap: wrap; align-items: center; column-gap: calc(var(--pad, 16px) * 1.5); row-gap: var(--gap, 8px); margin: 0 0 var(--pad, 16px); }
  .filterrow > .tagbar { margin: 0; }
  .group { display: inline-flex; align-items: center; background: var(--raised); border: 1px solid var(--border); border-radius: 6px; }
  .group.on { border-color: var(--accent); background: var(--accent-soft); }
  .chipbtn { border: none; background: none; padding: 4px 8px; font-size: 13px; }
  .tag { display: inline-flex; align-items: center; gap: 2px; background: var(--btn); border: 1px solid var(--border); border-radius: var(--r-chip, 10px); padding: 1px 8px; font-size: 12px; }
  button.tag { cursor: pointer; } button.tag small { color: var(--muted); margin-left: 4px; }
  .tag.on { background: var(--accent); border-color: var(--accent); color: var(--on-accent); } .tag.on small { color: inherit; opacity: .8; }
  .tag.auto { font-style: italic; color: var(--muted); border-style: dashed; }
  .chips { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 4px; align-items: center; }
  .chips .x, .group .x { padding: 0 4px; font-size: 12px; color: var(--muted); } .group .x.danger { color: var(--danger-text); }
  .chips button.mini { margin-left: 0; }
  /* A row's tag buttons (+, Guess tags) show on hover, focus or selection;
     their space stays, so rows never change height. */
  tbody tr .chips > button.mini { opacity: 0; transition: opacity .12s; }
  tbody tr:is(:hover, :focus-within, .sel) .chips > button.mini { opacity: 1; }
  input.small { flex: 0 1 140px; padding: 2px 8px; font-size: 12px; }
  .selbar .break { flex-basis: 100%; height: 0; }
  /* View and More: small menus under their button. */
  .menuwrap { position: relative; }
  .menu { position: absolute; right: 0; top: calc(100% + 4px); z-index: 40; display: grid; gap: 8px; min-width: 260px; padding: 12px;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-card, 8px); box-shadow: 0 8px 24px rgba(0, 0, 0, .35); }
  .menu > label { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .menu > label.mcheck { justify-content: flex-start; }
  .menu > button { text-align: left; justify-content: flex-start; }
  .menu hr { border: 0; border-top: 1px solid var(--line); margin: 2px 0; width: 100%; }
  .form { background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-box, 8px); padding: 12px; margin-bottom: 12px; box-shadow: var(--shadow, none); }
  .form .toolbar { margin: 8px 0 0; }
  .warn { background: var(--warn-bg); color: var(--warn-text); border: 1px solid var(--warn-text); border-radius: 8px; padding: 8px 12px; margin: 8px 0; }
  .ico { object-fit: contain; flex: none; }
  .who { display: flex; gap: 12px; align-items: center; }
  .ph { flex: none; display: grid; place-items: center; background: var(--accent-soft); font-weight: 700; color: var(--accent-text); }
  .card p { margin: 4px 0; font-size: 13px; } .grow { flex: 1; }
  aside { width: 380px; flex: none; border-left: 1px solid var(--line-strong); padding: 16px 16px; overflow: auto; overflow-x: hidden; overflow-wrap: anywhere; }
  aside .row { display: flex; justify-content: space-between; align-items: center; } aside h2 { margin: 0; }
  aside .toolbar { flex-wrap: wrap; }
  .x { background: none; border: none; }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 8px 12px; } dt { color: var(--muted); } dd { margin: 0; word-break: break-all; }
  pre { white-space: pre-wrap; font: 13px/1.4 inherit; background: var(--input); padding: 12px; border-radius: 8px; border: 1px solid var(--line); }
  footer { padding: 8px 16px; border-top: 1px solid var(--line-strong); font-size: 12px; color: var(--muted); display: flex; gap: 8px; align-items: center; min-height: 18px; }
  .spin { width: 12px; height: 12px; border: 2px solid var(--accent); border-top-color: transparent; border-radius: 50%; animation: s 1s linear infinite; }
  @keyframes s { to { transform: rotate(360deg); } }
  .gear { margin-left: auto; font-size: 18px; padding: 2px 12px; }
  /* Settings */
  .settings { max-width: 760px; }
  .settings h2 { margin: 4px 0 4px; font-size: 18px; } .settings h3 { margin: 24px 0 8px; font-size: 15px; }
  /* Styles (Settings › Appearance › Style): the values come from the core
     (style_look) as CSS variables; Default sets none, so the rules above
     keep today's look. */
  :global(h2), :global(h3), :global(h4) { font-weight: var(--heading-weight, 700); }
  /* Translucent toolbar and sidebar (macOS); with "glass" the window itself
     is see-through and Windows draws its material behind it. Solid when
     Transparency effects are off or the theme is High contrast. */
  :global([data-chrome="translucent"]) header, :global([data-chrome="translucent"]) .setpane {
    background: color-mix(in srgb, var(--surface) var(--chrome-alpha, 100%), transparent); backdrop-filter: blur(24px) saturate(1.6); }
  :global([data-glass="on"]), :global([data-glass="on"] body) { background: transparent !important; }
  :global([data-glass="on"]) .main, :global([data-glass="on"]) aside, :global([data-glass="on"]) footer { background: var(--bg); }
  :global([data-glass="on"]) main { background: transparent; }
  /* Only ordinary buttons take the style's button shape and height. */
  button.mini, button.tag, .chipbtn, button.x, button.link, button.dot, .setitem, button.theme, button.stylecard { min-height: 0; }
  button.theme, button.stylecard { border-radius: var(--r-card, 8px); border: 1px solid var(--border); }
  button.mini, button.tag, .chipbtn { border-radius: var(--r-chip, 10px); }
  button.dot { border-radius: 50%; }
  .styles { display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 8px; }
  .stylecard { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; text-align: left; padding: 12px 12px; }
  .stylecard.on { border-color: var(--accent); outline: 2px solid var(--accent); }
  .themes { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 12px; }
  .theme { display: flex; flex-direction: column; gap: 8px; padding: 8px; text-align: left; }
  .theme.on { border-color: var(--accent); outline: 2px solid var(--accent); }
  .swatch { display: flex; height: 38px; border-radius: 6px; overflow: hidden; border: 1px solid var(--line); }
  .swatch span { flex: 1; }
  .accents { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .dot { width: 26px; height: 26px; border-radius: 50%; padding: 0; border: 2px solid var(--border); }
  .dot.on { outline: 2px solid var(--text); outline-offset: 2px; }
  input[type="color"] { flex: none; width: 44px; height: 30px; padding: 2px; }
  .check { display: flex; gap: 8px; align-items: center; margin: 8px 0; }
  .token { display: flex; flex-direction: column; gap: 4px; margin: 12px 0 16px; }
  .token .ok { color: var(--text); } .err { color: var(--danger-text); }
  .tokenhead { display: flex; gap: 8px; align-items: center; }
  .tokenrow { display: flex; gap: 8px; align-items: center; }
  .tokenrow input { flex: 1; min-width: 0; font-family: ui-monospace, Consolas, monospace; }
  button.link { background: none; border: none; padding: 0; color: var(--accent); text-decoration: underline; cursor: pointer; font: inherit; }
  /* Versions */
  .versions { list-style: none; margin: 0; padding: 0; }
  .versions li { display: flex; gap: 12px; align-items: center; padding: 8px 0; border-top: 1px solid var(--line); }
  .versions li.off { opacity: .55; }
  .versions .v { min-width: 0; flex: 1; overflow-wrap: anywhere; }
  /* =================================================================
     Layout and sizes shared by every style. Sizes come from the core's
     Scale (style_look → --fs, --ctl, --row …), the same for all styles,
     so a style only changes colors, materials, corners, borders,
     shadows and the shape of controls. Compact has its own scale.
     ================================================================= */
  main { display: grid; grid-template-columns: var(--rail, 80px) minmax(0, 1fr); grid-template-rows: var(--bar, 56px) minmax(0, 1fr) auto; }
  header { display: contents; }
  h1 { grid-column: 2; grid-row: 1; align-self: center; margin: 0 var(--pad, 16px); font-size: var(--fs-p, 20px); font-weight: 600; }
  .body { grid-column: 2; grid-row: 2; }
  footer { grid-column: 1 / 3; font-size: var(--fs-s, 12px); }
  .main { padding: 0 var(--pad, 16px) var(--pad, 16px); }
  /* Navigation rail: Apps, Search, Installed; Settings at the bottom. */
  .tabs { display: flex; flex-direction: column; align-items: center; gap: calc(var(--gap, 8px) * 2); grid-column: 1; grid-row: 1 / 3; padding: var(--pad, 16px) 0; background: var(--surface); }
  .tabgap { display: block; flex: 1; }
  .tab, .tab.gear { display: flex; flex-direction: column; align-items: center; gap: 4px; width: var(--rail, 80px); min-height: 0; margin: 0; padding: 0;
    background: none; border: 0; border-radius: 0; color: var(--muted); font-size: var(--fs-s, 12px); font-weight: 600; }
  button.tab, button.tab.active, button.tab:hover:not(:disabled) { background: none !important; border: 0 !important; box-shadow: none !important; color: var(--muted); }
  button.tab.active { color: var(--text); }
  .tab .tabicon { display: grid; place-items: center; position: relative; width: var(--ind-w, 56px); height: var(--ind-h, 32px); border-radius: var(--r-ind, 8px); color: var(--muted); }
  .tab .tabicon :global(svg) { width: var(--ic, 20px); height: var(--ic, 20px); }
  .tab:hover .tabicon { background: color-mix(in srgb, var(--text) 8%, transparent); }
  .tab.active { color: var(--text); }
  .tab.active .tabicon { background: color-mix(in srgb, var(--accent) 22%, transparent); color: var(--accent-text); }
  .tab:focus-visible { outline: none; } .tab:focus-visible .tabicon { outline: 2px solid var(--accent); outline-offset: 2px; }
  .tabcount, .gearglyph { display: none; }
  .gear .tablabel { display: inline; }
  .fab { display: none; }
  /* Controls. */
  button { min-height: var(--ctl, 36px); padding: 0 16px; font-size: var(--fs, 14px); box-sizing: border-box; }
  button.mini, .chips button.mini { min-height: var(--ctl-s, 28px); padding: 0 12px; font-size: var(--fs-s, 12px); margin-left: 0; }
  button.link, button.x, .chipbtn { min-height: 0; padding: 0 4px; }
  button.badge { min-height: 0; padding: 1px 8px; }
  input:not([type="checkbox"]):not([type="radio"]):not([type="color"]), select { height: var(--ctl, 36px); box-sizing: border-box; padding: 0 12px; font-size: var(--fs, 14px); }
  input.small:not([type="checkbox"]) { height: var(--ctl-s, 28px); font-size: var(--fs-s, 12px); }
  .tag, button.tag { min-height: var(--ctl-s, 28px); box-sizing: border-box; padding: 0 var(--sp-m, 12px); font-size: var(--fs-s, 12px); }
  .chips .tag, .chips button.tag { min-height: 24px; padding: 0 8px; }
  .groups, .tagbar { gap: var(--gap, 8px); margin-bottom: var(--gap, 8px); }
  .toolbar { gap: var(--gap, 8px); margin-bottom: var(--pad, 16px); }
  .selbar { padding: 12px var(--pad, 16px); gap: var(--gap, 8px); margin: 0 0 var(--pad, 16px); }
  .badge { font-size: 11px; padding: 1px 8px; }
  /* Lists: one card, rows of one height. */
  table { border-collapse: separate; border-spacing: 0; background: var(--raised); border-radius: var(--r-card, 8px); overflow: hidden; }
  th { height: 36px; padding: 0 var(--pad, 16px); font-size: var(--fs-s, 12px); font-weight: 600; color: var(--muted); }
  td { height: var(--row, 56px); padding: var(--sp-m, 12px) var(--pad, 16px); }
  .who b { font-size: var(--fs, 14px); font-weight: 600; }
  .who small { font-size: var(--fs-s, 12px); }
  .card { padding: var(--pad, 16px); gap: 12px; }
  .card p { font-size: var(--fs-s, 12px); }
  /* Settings: a sidebar with a search field, groups and an "Icons only" toggle. */
  .setlayout { gap: 0; margin: 0 calc(-1 * var(--pad, 16px)) calc(-1 * var(--pad, 16px)); min-height: calc(100vh - var(--bar, 56px) - 30px); align-items: stretch; }
  .setpane { width: var(--pane, 240px); padding: 0 12px 12px; gap: 2px; border-right: 0; background: transparent; box-sizing: border-box; min-height: 0; height: calc(100vh - var(--bar, 56px) - 30px); top: 0; }
  .setpane.collapsed { width: var(--pane-c, 56px); padding: 0 8px 12px; }
  .setsearch { display: block; flex: none; width: 100%; height: var(--ctl-s, 28px) !important; margin: 0 0 var(--gap, 8px); box-sizing: border-box;
    padding: 0 12px 0 30px !important; border-radius: var(--r, 6px); font-size: var(--fs, 14px) !important; border: 1px solid var(--border);
    background: var(--input) url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='16' height='16' viewBox='0 0 24 24' fill='%23888'%3E%3Cpath d='M15.5 14h-.79l-.28-.27A6.47 6.47 0 0 0 16 9.5 6.5 6.5 0 1 0 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z'/%3E%3C/svg%3E") no-repeat 9px 50%; }
  .setgroup { display: block; margin: var(--gap, 8px) 12px 2px; font-size: var(--fs-s, 12px); font-weight: 600; color: var(--muted); }
  .setpane.collapsed .setsearch, .setpane.collapsed .setgroup { display: none; }
  .setitem { min-height: var(--pane-i, 36px); padding: 0 12px; gap: 12px; font-size: var(--fs, 14px); font-weight: 400; border-radius: var(--r-nav, 6px); position: relative; }
  .setitem .seticon { color: var(--accent-text); }
  .setitem .seticon :global(svg) { width: var(--ic, 20px); height: var(--ic, 20px); }
  .setitem.active { font-weight: 600; }
  .setpane.collapsed .setitem { padding: 0; }
  .setbody { padding: 0 var(--pad, 16px) var(--pad, 16px) 12px; max-width: 760px; }
  /* The page title: 28 semibold, 24 below (WinUI). */
  .settings h3, .setsec > h3 { font-size: var(--fs-pt, 28px); font-weight: 600; margin: 0 0 var(--sec, 24px); }
  .settings h4 { font-size: var(--fs, 14px); font-weight: 600; margin: var(--sec, 24px) 0 var(--gap, 8px); }
  .settings h3 + h4 { margin-top: 0; }
  :global(h2), :global(h3), :global(h4) { font-weight: 600; }
  .setsec p.muted, .settings .small { font-size: var(--fs-s, 12px); }
  /* On/off settings: grouped rows, label left, control right. */
  .setsec .check { display: flex; align-items: center; justify-content: space-between; flex-direction: row-reverse; gap: var(--pad, 16px);
    min-height: var(--row-set, 48px); margin: 0; padding: var(--sp-m, 12px) var(--pad, 16px); box-sizing: border-box; background: var(--raised); font-size: var(--fs, 14px); }
  .setsec h4 + .check { border-radius: var(--r-card, 8px) var(--r-card, 8px) 0 0; }
  .setsec .check:not(:has(+ .check)) { border-radius: 0 0 var(--r-card, 8px) var(--r-card, 8px); }
  .setsec h4 + .check:not(:has(+ .check)) { border-radius: var(--r-card, 8px); }
  .setsec .check + .check { box-shadow: inset 0 1px 0 var(--line); }
  /* Style and theme cards, accent swatches: same sizes in every style. */
  .stylecard, .theme { border-radius: var(--r-card, 8px); }
  .stylecard b, .theme b { font-size: var(--fs, 14px); } .stylecard small, .theme small { font-size: var(--fs-s, 12px); }
  button.dot { flex: none; box-sizing: border-box; width: var(--swatch, 28px); height: var(--swatch, 28px); min-width: 0; min-height: 0 !important; padding: 0 !important;
    border-radius: 50% !important; border: 0; position: relative; box-shadow: inset 0 0 0 1px rgba(0,0,0,.2); }
  button.dot.on { outline: 2px solid var(--text); outline-offset: 2px; }
  button.dot.on::after { content: "✓"; position: absolute; inset: 0; display: grid; place-items: center; color: var(--dot-check, #fff); font-size: 14px; font-weight: 700; text-shadow: 0 0 2px rgba(0,0,0,.6); }

  /* -------------------------------------------------------------- Default */
  :global([data-style="default"]) { --r-ind: 8px; }

  /* ------------------------------------------------------------- Material
     Tonal surfaces from the accent, pill shapes, state layers. */
  :global([data-style="material"]) { --r-ind: 999px; --r-nav: 999px; --sw-off: var(--sc-highest); --sw-off-border: var(--outline); --sw-thumb-off: var(--outline); }
  :global([data-style="material"]) .tab.active .tabicon { background: var(--secondary-container); color: var(--on-secondary-container); }
  :global([data-style="material"]) button { border-color: transparent; border-radius: 999px; }
  :global([data-style="material"]) button:hover:not(:disabled) { background: color-mix(in srgb, var(--btn) 92%, var(--text)); }
  :global([data-style="material"]) button:active:not(:disabled) { background: color-mix(in srgb, var(--btn) 88%, var(--text)); }
  :global([data-style="material"]) button.primary, :global([data-style="material"]) button.active:not(.tab):not(.setitem),
  :global([data-style="material"]) .toolbar > button:last-child { background: var(--accent); color: var(--on-accent); }
  :global([data-style="material"]) button.danger { background: transparent; border: 1px solid var(--outline); color: var(--danger-text); }
  :global([data-style="material"]) button.mini { background: transparent; border: 1px solid var(--outline); border-radius: 8px; }
  :global([data-style="material"]) button:disabled { opacity: .38; }
  :global([data-style="material"]) input:not([type="checkbox"]):not([type="color"]), :global([data-style="material"]) select { border-color: transparent; border-radius: 999px; background: var(--sc-high); }
  :global([data-style="material"]) .setsearch { border-color: transparent; background-color: var(--sc-high); border-radius: 999px; }
  :global([data-style="material"]) .tag { border: 1px solid var(--outline); background: transparent; border-radius: 8px; }
  :global([data-style="material"]) .tag.on { background: var(--secondary-container); color: var(--on-secondary-container); border-color: transparent; }
  :global([data-style="material"]) .showbar .tag { border-radius: 0; }
  :global([data-style="material"]) .showbar .tag:nth-child(2) { border-radius: 999px 0 0 999px; }
  :global([data-style="material"]) .showbar .tag:last-child { border-radius: 0 999px 999px 0; }
  :global([data-style="material"]) .selbar, :global([data-style="material"]) .form, :global([data-style="material"]) .card { background: var(--sc-low); border-color: transparent; border-radius: 12px; box-shadow: none; }
  :global([data-style="material"]) table { background: var(--sc-low); border-radius: 12px; }
  :global([data-style="material"]) td { border-top: 1px solid var(--outline-variant); }
  :global([data-style="material"]) tr:hover td { background: color-mix(in srgb, var(--text) 8%, var(--sc-low)); }
  :global([data-style="material"]) tr.sel td { background: var(--secondary-container); color: var(--on-secondary-container); }
  :global([data-style="material"]) aside { background: var(--sc-low); border-left: 0; }
  :global([data-style="material"]) .badge { border-radius: 8px; background: var(--primary-container); color: var(--on-primary-container); }
  :global([data-style="material"]) .setitem.active { background: var(--secondary-container); color: var(--on-secondary-container); }
  :global([data-style="material"]) .setitem.active .seticon { color: var(--on-secondary-container); }
  :global([data-style="material"]) .settings h4 { color: var(--accent); }
  :global([data-style="material"]) .setsec .check { background: var(--sc-low); }
  :global([data-style="material"]) .setsec { --r-card: 12px; }
  :global([data-style="material"]) .setsec .check + .check { box-shadow: inset 0 1px 0 var(--outline-variant); }
  :global([data-style="material"]) .theme, :global([data-style="material"]) .stylecard { background: var(--sc-low); border: 1px solid var(--outline-variant); border-radius: 12px; }
  :global([data-style="material"]) .theme.on, :global([data-style="material"]) .stylecard.on { background: var(--secondary-container); color: var(--on-secondary-container); outline: 0; border-color: transparent; }
  :global([data-style="material"]) .fab { display: flex; align-items: center; gap: 12px; position: fixed; right: 24px; bottom: 40px; z-index: 5; min-height: 56px; padding: 0 24px 0 16px;
    border-radius: 16px; background: var(--primary-container); color: var(--on-primary-container); box-shadow: 0 3px 6px rgba(0,0,0,.3); }
  :global([data-style="material"]) .fab:hover { background: color-mix(in srgb, var(--primary-container) 92%, var(--on-primary-container)) !important; }

  /* --------------------------------------------------------------- Liquid
     Soft grays, translucent sidebar and rail, grouped rounded sections. */
  :global([data-style="liquid"]) { --r-ind: 8px; --sw-off: #39393d; --sw-shadow: 0 1px 3px rgba(0,0,0,.35); --sw-thumb-on: #fff; }
  :global([data-style="liquid"][data-theme="light"]) { --sw-off: #e3e3e6; }
  :global([data-style="liquid"]) button { border-color: transparent; border-radius: 6px; background: var(--btn); }
  :global([data-style="liquid"]) button:hover:not(:disabled) { background: var(--btn-hover); }
  :global([data-style="liquid"]) button.primary, :global([data-style="liquid"]) button.active:not(.tab):not(.setitem) { background: var(--accent); color: var(--on-accent); }
  :global([data-style="liquid"]) .tab, :global([data-style="liquid"]) .setitem { background: transparent; }
  :global([data-style="liquid"]) input:not([type="checkbox"]):not([type="color"]), :global([data-style="liquid"]) select { border-color: transparent; border-radius: 6px; background: var(--input); box-shadow: inset 0 0 0 1px var(--border); }
  :global([data-style="liquid"]) .setsearch { border-color: transparent; border-radius: 8px; background-color: color-mix(in srgb, var(--text) 9%, transparent); box-shadow: none; }
  :global([data-style="liquid"]) .tag { border-color: transparent; border-radius: 999px; background: color-mix(in srgb, var(--text) 9%, transparent); color: var(--muted); }
  :global([data-style="liquid"]) .tag.on { background: var(--accent); color: var(--on-accent); }
  :global([data-style="liquid"]) .selbar, :global([data-style="liquid"]) .form, :global([data-style="liquid"]) .card { background: var(--raised); border-color: transparent; border-radius: 12px; box-shadow: none; }
  :global([data-style="liquid"]) table, :global([data-style="liquid"]) .setsec { --r-card: 12px; }
  :global([data-style="liquid"]) table { border-radius: 12px; }
  :global([data-style="liquid"]) th { background: var(--bg); }
  :global([data-style="liquid"]) td { border-top-color: transparent; box-shadow: inset 0 1px 0 var(--line); }
  :global([data-style="liquid"]) tbody tr:first-child td { box-shadow: none; }
  :global([data-style="liquid"]) tr:hover td { background: color-mix(in srgb, var(--text) 4%, var(--raised)); }
  :global([data-style="liquid"]) tr.sel td { background: color-mix(in srgb, var(--accent) 18%, var(--raised)); }
  :global([data-style="liquid"]) .setitem.active { background: var(--accent); color: var(--on-accent); }
  :global([data-style="liquid"]) .setitem.active .seticon { color: var(--on-accent); }
  :global([data-style="liquid"]) .badge { border-radius: 999px; }
  :global([data-style="liquid"]) .theme, :global([data-style="liquid"]) .stylecard { background: var(--raised); border-color: transparent; border-radius: 12px; }
  :global([data-style="liquid"]) .theme.on, :global([data-style="liquid"]) .stylecard.on { outline: 2px solid var(--accent); outline-offset: 0; }
  /* Translucent rail and Settings sidebar; with glass Windows draws its
     material behind them. Solid when Transparency effects are off or the
     theme is High contrast (the core then sends chrome_alpha 1). */
  :global([data-chrome="translucent"]) .tabs, :global([data-chrome="translucent"]) .setpane {
    background: color-mix(in srgb, var(--surface) var(--chrome-alpha, 100%), transparent); backdrop-filter: blur(24px) saturate(1.6); }
  :global([data-chrome="translucent"]) .setpane { margin: 0; }
  :global([data-glass="on"]), :global([data-glass="on"] body) { background: transparent !important; }
  :global([data-glass="on"]) main { background: transparent; }
  :global([data-glass="on"]) h1, :global([data-glass="on"]) .main, :global([data-glass="on"]) aside, :global([data-glass="on"]) footer { background: var(--bg); }
  :global([data-glass="on"]) h1 { margin: 0; padding: 0 var(--pad, 16px); height: 100%; display: flex; align-items: center; align-self: stretch; }
  :global([data-glass="on"]) .setbody { background: var(--bg); }

  /* -------------------------------------------------------------- Redmond
     Windows 10 and 11 (WinUI 3): 4 px controls, 8 px cards with a hairline
     stroke, an accent pill beside the selected item, Windows' toggle. */
  :global([data-style="redmond"]) { --r-ind: 4px; --r-nav: 4px; --sw-off: transparent; --sw-off-border: var(--muted); --sw-thumb-off: var(--muted); }
  :global([data-style="redmond"]) button { border: 1px solid var(--line-strong); border-bottom-color: color-mix(in srgb, var(--line-strong) 70%, #000); border-radius: 4px; background: var(--btn); }
  :global([data-style="redmond"][data-theme="dark"]) button { border-color: #353535; border-top-color: #3d3d3d; }
  :global([data-style="redmond"]) button:hover:not(:disabled) { background: var(--btn-hover); }
  :global([data-style="redmond"]) button.primary, :global([data-style="redmond"]) button.active:not(.tab):not(.setitem) { background: var(--accent); color: var(--on-accent); border-color: color-mix(in srgb, var(--accent) 80%, #000); }
  :global([data-style="redmond"]) .tab, :global([data-style="redmond"]) .setitem { border-color: transparent; background: transparent; }
  :global([data-style="redmond"]) .tab.active .tabicon, :global([data-style="redmond"]) .setitem.active { background: color-mix(in srgb, var(--text) 7%, transparent); color: var(--text); }
  :global([data-style="redmond"]) .tab.active .tabicon { color: var(--accent-text); }
  :global([data-style="redmond"]) .tab.active .tabicon::before, :global([data-style="redmond"]) .setitem.active::before {
    content: ""; position: absolute; left: 0; top: 50%; width: 3px; height: 16px; border-radius: 2px; background: var(--accent); transform: translateY(-50%); }
  :global([data-style="redmond"]) .setitem.active .seticon { color: var(--accent-text); }
  :global([data-style="redmond"]) input:not([type="checkbox"]):not([type="color"]), :global([data-style="redmond"]) select { border: 1px solid var(--line-strong); border-bottom: 1px solid var(--muted); border-radius: 4px; background: var(--input); }
  :global([data-style="redmond"]) input:not([type="checkbox"]):focus { border-bottom-color: var(--accent); box-shadow: inset 0 -1px 0 var(--accent); outline: none; }
  :global([data-style="redmond"]) .tag { border: 1px solid var(--line-strong); border-radius: 4px; background: var(--btn); }
  :global([data-style="redmond"]) .tag.on { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
  :global([data-style="redmond"]) .selbar, :global([data-style="redmond"]) .form, :global([data-style="redmond"]) .card { background: var(--raised); border: 1px solid var(--line); border-radius: 8px; box-shadow: none; }
  :global([data-style="redmond"]) table { box-shadow: 0 0 0 1px var(--line); border-radius: 8px; }
  :global([data-style="redmond"]) td { border-top: 1px solid var(--line); }
  :global([data-style="redmond"]) tr:hover td { background: color-mix(in srgb, var(--text) 4%, var(--raised)); }
  :global([data-style="redmond"]) tr.sel td { background: color-mix(in srgb, var(--text) 7%, var(--raised)); }
  :global([data-style="redmond"]) .setsec .check { box-shadow: inset 1px 0 0 var(--line), inset -1px 0 0 var(--line), inset 0 -1px 0 var(--line); }
  :global([data-style="redmond"]) .setsec h4 + .check { box-shadow: inset 0 0 0 1px var(--line); }
  :global([data-style="redmond"]) .setsec .check + .check { }
  :global([data-style="redmond"]) .badge { border-radius: 4px; }
  :global([data-style="redmond"]) .theme, :global([data-style="redmond"]) .stylecard { background: var(--raised); border: 1px solid var(--line); border-radius: 8px; }
  :global([data-style="redmond"]) .theme.on, :global([data-style="redmond"]) .stylecard.on { border-color: var(--accent); outline: 1px solid var(--accent); }
  /* Windows' focus rectangle: a 2 px outer ring in the text color. */
  :global([data-style="redmond"]) button.tab:focus-visible { outline: none; }
  :global([data-style="redmond"]) button:not(.tab):focus-visible, :global([data-style="redmond"]) input:focus-visible, :global([data-style="redmond"]) select:focus-visible,
  :global([data-style="redmond"]) .tab:focus-visible .tabicon { outline: 2px solid var(--text); outline-offset: 1px; }

  /* =================================================================
     Controls. The TYPE of a control never depends on the style: every
     on/off setting is a switch (Settings, per-app health options, the
     preview), selection uses checkboxes. Each style draws its own version
     at the same outer size (switch --sw-w x --sw-h, checkbox 18 px,
     fields --ctl), so layouts line up between styles.
     ================================================================= */
  :is(.settings, .healthover) label { cursor: pointer; }
  :is(.settings, .healthover) input[type="checkbox"]:not(.box), input.sw {
    appearance: none; flex: none; position: relative; width: var(--sw-w, 40px); height: var(--sw-h, 22px); margin: 0; padding: 0; cursor: pointer;
    box-sizing: border-box; border-radius: 999px; border: 1px solid var(--border); background: var(--btn); transition: background .15s, border-color .15s; }
  :is(.settings, .healthover) input[type="checkbox"]:not(.box)::after, input.sw::after {
    content: ""; position: absolute; top: 50%; left: 3px; width: calc(var(--sw-h, 22px) - 8px); height: calc(var(--sw-h, 22px) - 8px); border-radius: 50%;
    background: var(--muted); transform: translateY(-50%); transition: left .15s, width .15s, height .15s, background .15s; display: grid; place-items: center; }
  :is(.settings, .healthover) input[type="checkbox"]:not(.box):checked, input.sw:checked { background: var(--accent); border-color: var(--accent); }
  :is(.settings, .healthover) input[type="checkbox"]:not(.box):checked::after, input.sw:checked::after { left: calc(100% - var(--sw-h, 22px) + 5px); background: var(--on-accent); }
  :is(.settings, .healthover) input[type="checkbox"]:not(.box):focus-visible, input.sw:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  :is(.settings, .healthover) input[type="checkbox"]:not(.box):disabled, input.sw:disabled { opacity: .45; cursor: default; }
  /* Checkboxes (selection): 18 px in every style. */
  input[type="checkbox"].box, td.ck input[type="checkbox"], th.ck input[type="checkbox"], .card > input[type="checkbox"], label.nowrap input[type="checkbox"], .selbar input[type="checkbox"] {
    appearance: none; flex: none; position: relative; width: 18px; height: 18px; margin: 0; padding: 0; box-sizing: border-box; cursor: pointer;
    border: 1.5px solid var(--muted); border-radius: 4px; background: var(--input); }
  input[type="checkbox"].box:checked, td.ck input[type="checkbox"]:checked, th.ck input[type="checkbox"]:checked, .card > input[type="checkbox"]:checked, label.nowrap input[type="checkbox"]:checked, .selbar input[type="checkbox"]:checked {
    background: var(--accent); border-color: var(--accent); }
  input[type="checkbox"].box:checked::after, td.ck input[type="checkbox"]:checked::after, th.ck input[type="checkbox"]:checked::after, .card > input[type="checkbox"]:checked::after, label.nowrap input[type="checkbox"]:checked::after, .selbar input[type="checkbox"]:checked::after {
    content: ""; position: absolute; left: 5px; top: 1px; width: 4px; height: 9px; border: solid var(--on-accent); border-width: 0 2px 2px 0; transform: rotate(45deg); }
  input[type="checkbox"]:disabled { opacity: .5; cursor: default; }
  input[type="checkbox"]:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  /* Dropdowns: one height, each style its own chevron and field. */
  select { appearance: none; padding-right: 32px !important; background-repeat: no-repeat; background-position: right 10px center; background-size: 12px;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12'%3E%3Cpath d='M2 4l4 4 4-4' fill='none' stroke='%23888' stroke-width='1.6'/%3E%3C/svg%3E"); }
  select { background-repeat: no-repeat !important; background-position: right 10px center !important; background-size: 12px !important; }
  select option { background: var(--raised); color: var(--text); }
  /* Preview of the controls (Settings › Appearance). */
  .preview { display: grid; gap: 12px; margin: 12px 0 4px; padding: var(--pad, 16px); background: var(--raised); border-radius: var(--r-card, 8px); border: 1px solid var(--line); pointer-events: none; }
  .pvrow { display: flex; flex-wrap: wrap; gap: 12px; align-items: center; margin: 0 !important; }
  .pvrow > input { flex: 1 1 200px; }
  .pvsw, .pvck { display: inline-flex; gap: 8px; align-items: center; font-size: var(--fs, 14px); }
  .pvrow .setsearch.pvsearch { display: block; flex: 1 1 200px; width: auto; height: var(--ctl, 36px) !important; margin: 0; }

  /* Default: flat pill track, round thumb; square-ish checkbox. */

  /* Material: outlined track and a small thumb when off; on, the thumb
     grows and shows a check. Checkbox 2 px radius, 2 px outline.
     Outlined text fields and dropdowns (4 px, accent ring on focus). */
  :global([data-style="material"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box), :global([data-style="material"]) input.sw {
    background: var(--sc-highest); border: 2px solid var(--outline); }
  :global([data-style="material"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box)::after, :global([data-style="material"]) input.sw::after {
    left: 4px; width: calc(var(--sw-h, 22px) - 12px); height: calc(var(--sw-h, 22px) - 12px); background: var(--outline); }
  :global([data-style="material"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):checked, :global([data-style="material"]) input.sw:checked { background: var(--accent); border-color: var(--accent); }
  :global([data-style="material"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):checked::after, :global([data-style="material"]) input.sw:checked::after {
    left: calc(100% - var(--sw-h, 22px) + 2px); width: calc(var(--sw-h, 22px) - 4px); height: calc(var(--sw-h, 22px) - 4px); background: var(--on-accent);
    content: "✓"; color: var(--accent); font-size: 11px; font-weight: 700; line-height: 1; }
  :global([data-style="material"]) :is(input[type="checkbox"].box, td.ck input[type="checkbox"], th.ck input[type="checkbox"], .card > input[type="checkbox"], label.nowrap input[type="checkbox"], .selbar input[type="checkbox"]) {
    border: 2px solid var(--muted); border-radius: 2px; background: transparent; }
  :global([data-style="material"]) input:not([type="checkbox"]):not([type="color"]):not(.setsearch):not(.small), :global([data-style="material"]) select {
    border: 1px solid var(--outline); border-radius: 4px; background-color: transparent; }
  :global([data-style="material"]) input:not([type="checkbox"]):not(.setsearch):focus, :global([data-style="material"]) select:focus { outline: none; border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
  :global([data-style="material"]) select { background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12'%3E%3Cpath d='M2 4h8L6 9z' fill='%23888'/%3E%3C/svg%3E"); }
  :global([data-style="material"]) select option { background: var(--sc-high); }
  :global([data-style="material"]) .pvsearch { border-color: transparent !important; border-radius: 999px !important; }

  /* Liquid: macOS switch (no outline, white knob with a shadow); rounded
     checkbox; pop-up buttons with a double chevron; glassy segments. */
  :global([data-style="liquid"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box), :global([data-style="liquid"]) input.sw { border-color: transparent; background: var(--sw-off, #39393d); }
  :global([data-style="liquid"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box)::after, :global([data-style="liquid"]) input.sw::after {
    left: 2px; width: calc(var(--sw-h, 22px) - 4px); height: calc(var(--sw-h, 22px) - 4px); background: #fff; box-shadow: 0 1px 3px rgba(0,0,0,.35), 0 0 0 .5px rgba(0,0,0,.08); }
  :global([data-style="liquid"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):checked::after, :global([data-style="liquid"]) input.sw:checked::after { left: calc(100% - var(--sw-h, 22px) + 2px); background: #fff; }
  :global([data-style="liquid"]) :is(input[type="checkbox"].box, td.ck input[type="checkbox"], th.ck input[type="checkbox"], .card > input[type="checkbox"], label.nowrap input[type="checkbox"], .selbar input[type="checkbox"]) {
    border: 0; border-radius: 5px; background: color-mix(in srgb, var(--text) 14%, transparent); box-shadow: inset 0 0 0 .5px rgba(0,0,0,.2); }
  :global([data-style="liquid"]) select { border-color: transparent; border-radius: 6px; background-color: var(--btn); box-shadow: 0 .5px 1.5px rgba(0,0,0,.25);
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12'%3E%3Cpath d='M3.5 4.5L6 2l2.5 2.5M3.5 7.5L6 10l2.5-2.5' fill='none' stroke='%23999' stroke-width='1.4'/%3E%3C/svg%3E"); }
  :global([data-style="liquid"]) .showbar { border-radius: 9px; background: color-mix(in srgb, var(--text) 8%, transparent); backdrop-filter: blur(12px); }
  :global([data-style="liquid"]) .showbar .tag { background: transparent; border-radius: 7px; }
  :global([data-style="liquid"]) .showbar .tag.on { background: var(--accent); color: var(--on-accent); box-shadow: 0 1px 2px rgba(0,0,0,.25); }
  :global([data-style="liquid"]) .pvsearch { border-radius: 8px !important; }

  /* Redmond: WinUI toggle (outlined, small dot off; accent fill, larger
     dot on); checkbox 4 px with a stroke; ComboBox with a chevron; TextBox
     with an accent underline on focus. */
  :global([data-style="redmond"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box), :global([data-style="redmond"]) input.sw { background: transparent; border: 1px solid var(--muted); }
  :global([data-style="redmond"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box)::after, :global([data-style="redmond"]) input.sw::after {
    left: 4px; width: calc(var(--sw-h, 22px) - 10px); height: calc(var(--sw-h, 22px) - 10px); background: var(--muted); }
  :global([data-style="redmond"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):hover::after, :global([data-style="redmond"]) input.sw:hover::after {
    width: calc(var(--sw-h, 22px) - 8px); height: calc(var(--sw-h, 22px) - 8px); left: 3px; }
  :global([data-style="redmond"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):checked, :global([data-style="redmond"]) input.sw:checked { background: var(--accent); border-color: var(--accent); }
  :global([data-style="redmond"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):checked::after, :global([data-style="redmond"]) input.sw:checked::after {
    left: calc(100% - var(--sw-h, 22px) + 4px); width: calc(var(--sw-h, 22px) - 8px); height: calc(var(--sw-h, 22px) - 8px); background: var(--on-accent); }
  :global([data-style="redmond"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):focus-visible, :global([data-style="redmond"]) input[type="checkbox"]:focus-visible { outline: 2px solid var(--text); outline-offset: 2px; }
  :global([data-style="redmond"]) :is(input[type="checkbox"].box, td.ck input[type="checkbox"], th.ck input[type="checkbox"], .card > input[type="checkbox"], label.nowrap input[type="checkbox"], .selbar input[type="checkbox"]) {
    border: 1px solid var(--muted); border-radius: 4px; background: color-mix(in srgb, var(--text) 4%, transparent); }
  :global([data-style="redmond"]) select { border: 1px solid var(--line-strong); border-bottom-color: var(--muted); border-radius: 4px; background-color: var(--btn);
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12'%3E%3Cpath d='M2.5 4.5L6 8l3.5-3.5' fill='none' stroke='%23999' stroke-width='1.2'/%3E%3C/svg%3E"); }
  :global([data-style="redmond"]) .pvsearch { border-radius: 4px !important; }
  /* Update health settings: the same grouped rows as the other settings. */
  .healthset { gap: 0; max-width: none; }
  .healthset > label { min-height: var(--row-set, 48px); padding: var(--sp-m, 12px) var(--pad, 16px); box-sizing: border-box; background: var(--raised); font-size: var(--fs, 14px); }
  /* A group can mix switches and dropdowns: one card, whatever the row
     holds; only the card's first and last rows are rounded. */
  .setsec .healthset > label.check { border-radius: 0; }
  .setsec .healthset > label:first-child { border-radius: var(--r-card, 8px) var(--r-card, 8px) 0 0; }
  .setsec .healthset > label:last-child { border-radius: 0 0 var(--r-card, 8px) var(--r-card, 8px); }
  .setsec .healthset > label:only-child { border-radius: var(--r-card, 8px); }
  .setsec .healthset > label + label { box-shadow: inset 0 1px 0 var(--line); }
  :global([data-style="material"]) .setsec .healthset > label + label { box-shadow: inset 0 1px 0 var(--outline-variant); }
  :global([data-style="material"]) .setsec .healthset > label { background: var(--sc-low); }
  /* Redmond outlines the whole card (the outline is drawn over the rows),
     so mixed rows don't each carry their own borders. */
  :global([data-style="redmond"]) .setsec .healthset { outline: 1px solid var(--line); outline-offset: -1px; border-radius: var(--r-card, 8px); }
  :global([data-style="redmond"]) .setsec .healthset > label, :global([data-style="redmond"]) .setsec .healthset > label.check { box-shadow: none; }
  :global([data-style="redmond"]) .setsec .healthset > label + label, :global([data-style="redmond"]) .setsec .healthset > label.check + label, :global([data-style="redmond"]) .setsec .healthset > label + label.check { box-shadow: inset 0 1px 0 var(--line); }
  .healthset > label:first-child { border-radius: var(--r-card, 8px) var(--r-card, 8px) 0 0; }
  .healthset > label:last-child { border-radius: 0 0 var(--r-card, 8px) var(--r-card, 8px); }
  .healthset > label + label { box-shadow: inset 0 1px 0 var(--line); }
  .healthset select { min-width: 140px; }
  :global([data-style="material"]) .healthset > label { background: var(--sc-low); }
  :global([data-style="material"]) .healthset, :global([data-style="liquid"]) .healthset { --r-card: 12px; }
  :global([data-style="redmond"]) .healthset { box-shadow: inset 0 0 0 1px var(--line); border-radius: 8px; overflow: hidden; }

  /* Liquid: switches are Apple's system green when on, whatever the
     accent (High contrast keeps its own colors). */
  :global([data-style="liquid"]:not([data-themekey="contrast"])) :is(.settings, .healthover) input[type="checkbox"]:not(.box):checked,
  :global([data-style="liquid"]:not([data-themekey="contrast"])) input.sw:checked { background: #30d158; border-color: #30d158; }
  :global([data-style="liquid"][data-theme="light"]:not([data-themekey="contrast"])) :is(.settings, .healthover) input[type="checkbox"]:not(.box):checked,
  :global([data-style="liquid"][data-theme="light"]:not([data-themekey="contrast"])) input.sw:checked { background: #34c759; border-color: #34c759; }
  /* =================================================================
     Color: Minimal (default), Vibrant or Custom, per element, with every
     style and theme. Never changes a size. High contrast turns all off.
     ================================================================= */
  /* Icons. */
  :global([data-c-icons="off"]) .setitem:not(.active) .seticon, :global([data-c-icons="off"]) .tab:not(.active) .tabicon { color: var(--muted); }
  :global([data-c-icons="off"]) .pvrow .seticon { color: var(--muted); }
  :global([data-c-icons="on"]) .seticon, :global([data-c-icons="on"]) .tabicon { color: lch(var(--hue-l, 62%) 55 var(--hue, 0)) !important; }
  :global([data-c-icons="on"][data-theme="dark"]) { --hue-l: 72%; }
  :global([data-c-icons="on"]) .setitem.active .seticon { color: inherit !important; }
  /* Status badges and tags. */
  :global([data-c-status="off"]) .badge:not(.held):not(.warnbadge) { background: color-mix(in srgb, var(--text) 12%, transparent); color: var(--muted); }
  :global([data-c-status="on"]) .badge { background: var(--accent); color: var(--on-accent); }
  :global([data-c-status="on"]) .badge.ok { background: #2e9d4f; color: #fff; }
  :global([data-c-status="on"]) .badge.bad, :global([data-c-status="on"]) .warnbadge { background: #d13438; color: #fff; }
  :global([data-c-status="on"]) .tag.tinted:not(.on) { background: lch(var(--tag-fill-l, 92%) 18 var(--hue, 0)); color: lch(var(--tag-l, 38%) 50 var(--hue, 0)); border-color: transparent; }
  :global([data-c-status="on"][data-theme="dark"]) { --tag-fill-l: 26%; --tag-l: 82%; }
  /* Interactive controls. Off: warning buttons red text only; checked
     checkboxes, selections and focus in the text color. */
  :global([data-c-controls="off"]) button.danger:not(:disabled) { border-color: var(--btn-border, var(--border)); }
  :global([data-c-controls="off"]) :is(input.box, td.ck input[type="checkbox"], th.ck input[type="checkbox"], .card > input[type="checkbox"], label.nowrap input[type="checkbox"], .selbar input[type="checkbox"]):checked {
    background: var(--text) !important; border-color: var(--text) !important; }
  :global([data-c-controls="off"]) :is(input.box, td.ck input[type="checkbox"], th.ck input[type="checkbox"], .card > input[type="checkbox"], label.nowrap input[type="checkbox"], .selbar input[type="checkbox"]):checked::after { border-color: var(--bg) !important; }
  :global([data-c-controls="off"]) :is(.showbar, .tagbar, .pvrow) .tag.on { background: color-mix(in srgb, var(--text) 18%, var(--btn)) !important; color: var(--text) !important; border-color: transparent !important; }
  :global([data-c-controls="off"]) :is(input, .select):focus-visible, :global([data-c-controls="off"]) .select.open { border-color: var(--text) !important; outline-color: var(--text) !important; }
  :global([data-c-controls="off"]) .selmenu li[aria-selected="true"] { color: var(--text); }
  :global([data-c-controls="off"][data-style="liquid"]) .selmenu li.active { background: color-mix(in srgb, var(--text) 14%, transparent); color: var(--text); }
  :global([data-c-controls="on"]) button.danger:not(:disabled):not(.x) { background: #d13438; border-color: #d13438; color: #fff; }
  :global([data-c-controls="on"]) :is(input, .select):focus-visible, :global([data-c-controls="on"]) .select.open { border-color: var(--accent); }
  /* Off switches red, each style its own way. */
  :global([data-c-controls="on"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):not(:checked):not(:disabled), :global([data-c-controls="on"]) input.sw:not(:checked) {
    background: color-mix(in srgb, var(--danger-text) 35%, var(--btn)); border-color: var(--danger-border); }
  :global([data-c-controls="on"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):not(:checked):not(:disabled)::after, :global([data-c-controls="on"]) input.sw:not(:checked)::after { background: var(--danger-text); }
  :global([data-c-controls="on"][data-style="liquid"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):not(:checked):not(:disabled), :global([data-c-controls="on"][data-style="liquid"]) input.sw:not(:checked) { background: #ff453a; border-color: transparent; }
  :global([data-c-controls="on"][data-style="liquid"][data-theme="light"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):not(:checked):not(:disabled), :global([data-c-controls="on"][data-style="liquid"][data-theme="light"]) input.sw:not(:checked) { background: #ff3b30; }
  :global([data-c-controls="on"][data-style="liquid"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):not(:checked):not(:disabled)::after, :global([data-c-controls="on"][data-style="liquid"]) input.sw:not(:checked)::after { background: #fff; }
  :global([data-c-controls="on"][data-style="material"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):not(:checked):not(:disabled), :global([data-c-controls="on"][data-style="material"]) input.sw:not(:checked) { background: #f9dedc; border-color: #b3261e; }
  :global([data-c-controls="on"][data-style="material"][data-theme="dark"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):not(:checked):not(:disabled), :global([data-c-controls="on"][data-style="material"][data-theme="dark"]) input.sw:not(:checked) { background: #8c1d18; border-color: #f2b8b5; }
  :global([data-c-controls="on"][data-style="material"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):not(:checked):not(:disabled)::after, :global([data-c-controls="on"][data-style="material"]) input.sw:not(:checked)::after { background: var(--danger-text); }
  :global([data-c-controls="on"][data-style="redmond"]) :is(.settings, .healthover) input[type="checkbox"]:not(.box):not(:checked):not(:disabled), :global([data-c-controls="on"][data-style="redmond"]) input.sw:not(:checked) {
    background: color-mix(in srgb, var(--danger-text) 10%, transparent); border-color: var(--danger-text); }
  /* The color switches while a preset is picked: shown, not changeable. */
  .colorset label.check.off { opacity: .55; }
  .colorset .cklabel { display: flex; flex-direction: column; gap: 2px; flex: 1; min-width: 0; }
  .colorset .cklabel small { font-size: var(--fs-s, 12px); line-height: 16px; }
  /* Accent on the title bar. */
  :global([data-c-header="on"]) h1 { margin: 0; padding: 0 var(--pad, 16px); align-self: stretch; display: flex; align-items: center;
    background: color-mix(in srgb, var(--accent) 18%, var(--bg)); color: var(--text); }
  :global([data-c-header="on"]) .tabs { background: linear-gradient(color-mix(in srgb, var(--accent) 18%, var(--surface)) var(--bar, 56px), var(--surface) var(--bar, 56px)); }

  /* App-drawn dropdowns (Select.svelte) and tooltips: each style its own
     look, the same sizes (field --ctl high, list items --ctl high). */
  :global(.select) { position: relative; display: inline-flex; align-items: center; justify-content: space-between; gap: 8px; flex: none;
    height: var(--ctl, 36px); min-height: var(--ctl, 36px); min-width: 140px; padding: 0 32px 0 12px !important; box-sizing: border-box; text-align: left;
    background: var(--input); color: var(--text); border: 1px solid var(--border); border-radius: var(--r, 6px); font-size: var(--fs, 14px); font-weight: 400; }
  :global(.select .selchev) { position: absolute; right: 10px; top: 50%; width: 12px; height: 12px; transform: translateY(-50%); background: no-repeat center / 12px;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12'%3E%3Cpath d='M2 4l4 4 4-4' fill='none' stroke='%23888' stroke-width='1.6'/%3E%3C/svg%3E"); }
  :global(.select.open .selchev) { transform: translateY(-50%) rotate(180deg); }
  :global(.selmenu) { position: fixed; z-index: 60; list-style: none; margin: 0; padding: 4px; box-sizing: border-box; max-height: 320px; overflow: auto;
    background: var(--raised); color: var(--text); border: 1px solid var(--border); border-radius: var(--r-card, 8px); box-shadow: 0 8px 24px rgba(0,0,0,.28);
    font-size: var(--fs, 14px); outline: none; }
  :global(.selmenu li) { display: flex; align-items: center; gap: 8px; height: var(--ctl, 36px); padding: 0 12px; border-radius: var(--r, 6px); cursor: pointer; white-space: nowrap; position: relative; }
  :global(.selmenu li.active) { background: var(--btn-hover); }
  :global(.selmenu li[aria-selected="true"]) { font-weight: 600; color: var(--accent-text); }
  :global(.selmenu .selmark) { display: none; width: 14px; flex: none; }

  :global([data-style="material"] .select) { border: 1px solid var(--outline); border-radius: 4px; background: transparent; }
  :global([data-style="material"] .select:focus-visible), :global([data-style="material"] .select.open) { outline: none; border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
  :global([data-style="material"] .select .selchev) { background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12'%3E%3Cpath d='M2 4h8L6 9z' fill='%23888'/%3E%3C/svg%3E"); }
  :global([data-style="material"] .selmenu) { background: var(--sc-high); border-color: transparent; border-radius: 4px; padding: 8px 0; box-shadow: 0 2px 6px rgba(0,0,0,.3), 0 1px 2px rgba(0,0,0,.2); }
  :global([data-style="material"] .selmenu li) { border-radius: 0; padding: 0 16px; }
  :global([data-style="material"] .selmenu li.active) { background: color-mix(in srgb, var(--text) 8%, var(--sc-high)); }
  :global([data-style="material"] .selmenu li[aria-selected="true"]) { background: var(--secondary-container); color: var(--on-secondary-container); font-weight: 500; }

  :global([data-style="liquid"] .select) { border-color: transparent; border-radius: 6px; background: var(--btn); box-shadow: 0 .5px 1.5px rgba(0,0,0,.25); }
  :global([data-style="liquid"] .select .selchev) { background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12'%3E%3Cpath d='M3.5 4.5L6 2l2.5 2.5M3.5 7.5L6 10l2.5-2.5' fill='none' stroke='%23999' stroke-width='1.4'/%3E%3C/svg%3E"); }
  :global([data-style="liquid"] .select.open .selchev) { transform: translateY(-50%); }
  :global([data-style="liquid"] .selmenu) { background: color-mix(in srgb, var(--raised) 82%, transparent); backdrop-filter: blur(20px) saturate(1.6); border: .5px solid var(--border); border-radius: 10px; padding: 4px; }
  :global([data-style="liquid"] .selmenu li) { border-radius: 5px; padding: 0 12px 0 8px; }
  :global([data-style="liquid"] .selmenu li.active) { background: var(--accent); color: var(--on-accent); }
  :global([data-style="liquid"] .selmenu li[aria-selected="true"]) { font-weight: 400; color: inherit; }
  :global([data-style="liquid"] .selmenu .selmark) { display: inline-block; }
  :global([data-style="liquid"] .selmenu li[aria-selected="true"] .selmark::before) { content: "✓"; font-weight: 700; }

  :global([data-style="redmond"] .select) { border: 1px solid var(--line-strong); border-bottom-color: var(--muted); border-radius: 4px; background: var(--btn); }
  :global([data-style="redmond"] .select .selchev) { background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12'%3E%3Cpath d='M2.5 4.5L6 8l3.5-3.5' fill='none' stroke='%23999' stroke-width='1.2'/%3E%3C/svg%3E"); }
  :global([data-style="redmond"] .select.open .selchev) { transform: translateY(-50%); }
  :global([data-style="redmond"] .select:focus-visible) { outline: 2px solid var(--text); outline-offset: 1px; }
  :global([data-style="redmond"] .selmenu) { border-radius: 8px; border: 1px solid var(--line-strong); background: var(--raised); box-shadow: 0 8px 16px rgba(0,0,0,.26); }
  :global([data-style="redmond"] .selmenu li) { border-radius: 4px; }
  :global([data-style="redmond"] .selmenu li.active) { background: color-mix(in srgb, var(--text) 6%, var(--raised)); }
  :global([data-style="redmond"] .selmenu li[aria-selected="true"]) { background: color-mix(in srgb, var(--text) 8%, var(--raised)); color: var(--text); font-weight: 400; }
  :global([data-style="redmond"] .selmenu li[aria-selected="true"]::before) { content: ""; position: absolute; left: 0; top: 50%; width: 3px; height: 16px; border-radius: 2px; background: var(--accent); transform: translateY(-50%); }

  /* Tooltips. */
  .tip { position: fixed; z-index: 70; max-width: 320px; padding: 8px 12px; pointer-events: none; white-space: pre-line;
    font-size: var(--fs-s, 12px); line-height: 1.4; background: var(--raised); color: var(--text); border: 1px solid var(--border);
    border-radius: 6px; box-shadow: 0 4px 12px rgba(0,0,0,.25); }
  :global([data-style="material"]) .tip { background: color-mix(in srgb, var(--text) 88%, var(--bg)); color: var(--bg); border-color: transparent; border-radius: 4px; padding: 4px 8px; box-shadow: none; }
  :global([data-style="liquid"]) .tip { background: color-mix(in srgb, var(--raised) 85%, transparent); backdrop-filter: blur(16px); border: .5px solid var(--border); border-radius: 8px; }
  :global([data-style="redmond"]) .tip { border-radius: 4px; border-color: var(--line-strong); box-shadow: 0 4px 8px rgba(0,0,0,.2); }

  /* =================================================================
     Geometry lock. Every element has the same box in every style: styles
     change colors, corners, shadows and strokes drawn inside the box
     (border colors, inset shadows), never a width, height, padding,
     margin, gap, border width, font or line height. Checked by the
     layout check (DISCOVERIUM_LAYOUT_CHECK).
     ================================================================= */
  :global(html[data-style]) :is(button, input:not([type="checkbox"]):not([type="color"]), .select, .tag, td, th, .card, .selbar, .form, .stylecard, .theme) { box-sizing: border-box; }
  :global(html[data-style]) :is(button, .tag, .select, .badge, td, th, label, small, p) { letter-spacing: normal !important; text-transform: none !important; }
  :global(html[data-style]) :is(button, .tag, .select) { font-weight: 400 !important; }
  :global(html[data-style]) :is(button.primary, button.tab, button.setitem) { font-weight: 600 !important; }
  :global(html[data-style]) :is(button.tab, button.setitem) { font-weight: 400 !important; }
  :global(html[data-style]) .setitem.active { font-weight: 600 !important; }
  :global(html[data-style]) .showbar { width: fit-content; padding: 2px !important; gap: 2px !important; margin-left: 0; }
  :global(html[data-style]) .showbar > .muted { padding: 0 8px 0 0; margin-left: -2px; }
  :global(html[data-style]) .showbar .tag { margin: 0 !important; }
  :global(html[data-style]) button:is(.tab, .setitem, .x, .link) { border-width: 0 !important; }
  :global(html[data-style]) button.dot { border-width: 2px !important; }
  :global(html[data-style]) h1 { margin: 0 !important; padding: 0 var(--pad, 16px) !important; align-self: stretch; display: flex; align-items: center; height: auto; }
  :global(html[data-style]) .stylenote { min-height: 32px; line-height: 16px; }
  /* (i) help icon: one 16 px box in every style; only its colors and corners change. */
  .help { display: inline-grid; place-items: center; box-sizing: border-box; width: 16px; height: 16px; margin-left: 4px; vertical-align: -3px;
    border: 1px solid var(--muted); border-radius: 50%; color: var(--muted); font: italic 600 11px/1 Georgia, "Times New Roman", serif; cursor: help; user-select: none; }
  .help:hover, .help:focus-visible { color: var(--text); border-color: var(--text); outline: none; }
  .help:focus-visible { box-shadow: 0 0 0 2px var(--accent); }
  :global([data-style="material"]) .help { background: var(--secondary-container); color: var(--on-secondary-container); border-color: transparent; font-style: normal; font-family: inherit; }
  :global([data-style="liquid"]) .help { background: color-mix(in srgb, var(--text) 14%, transparent); border-color: transparent; color: var(--text); font-style: normal; font-family: inherit; }
  :global([data-style="redmond"]) .help { border-radius: 3px; font-style: normal; font-family: inherit; }
  /* Material's ✓ on selected filter chips: the ✓ space is kept in every
     style and every state, and only drawn in Material on a selected chip. */
  /* Material's ✓ on a selected chip sits inside the left padding: every style keeps the
     same chip width, so nothing shifts, and no blank slot is reserved. */
  .tagbar button.tag { position: relative; }
  :global([data-style="material"]) .tagbar button.tag.on::before { content: "✓"; position: absolute; left: var(--sp-xs, 4px); font-size: 10px; font-weight: 700; }
  /* The same slot on the right, so the label stays centered. */
</style>
