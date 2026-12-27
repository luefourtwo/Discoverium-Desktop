<script>
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { emptyFilter, filterActive, groupFor, matches, selectAll, selectNone, tagCounts, toggleTag, toggleUntagged, visibleTags } from "./filters.js";
  import { onMount, tick } from "svelte";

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

  // Style: the core works out colours, shapes and translucency; they are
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
  let glassOn = false;
  $effect(() => {
    const key = `${ui.style}|${ui.theme}|${ui.accent}|${ui.compact}|${systemDark}`;
    invoke("style_look", { dark: systemDark }).then(async (lk) => {
      if (key !== `${ui.style}|${ui.theme}|${ui.accent}|${ui.compact}|${systemDark}`) return;
      const r = document.documentElement, s = lk.style, p = lk.palette, d = lk.density;
      r.dataset.style = s.key;
      for (const v of STYLE_VARS) r.style.removeProperty(v);
      if (s.key !== "default") {
        const set = (k, v) => r.style.setProperty(k, v);
        const colours = { "--bg": p.bg, "--surface": p.surface, "--raised": p.raised, "--btn": p.btn, "--btn-hover": p.btn_hover, "--input": p.input,
          "--border": p.border, "--line": p.line, "--line-strong": p.line_strong, "--text": p.text, "--muted": p.muted, "--heading": p.heading,
          "--danger-border": p.danger_border, "--danger-text": p.danger_text, "--warn-bg": p.warn_bg, "--warn-text": p.warn_text, "--accent-text": lk.accent_text };
        for (const [k, v] of Object.entries(colours)) set(k, v);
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
        set("--pad-btn", `${d.btn_pad_y}px ${d.btn_pad_x}px`); set("--gap", `${d.gap}px`); set("--font", `${d.font}px`);
      }
      r.dataset.theme = p.dark ? "dark" : "light";
      r.dataset.switches = s.switches ? "on" : "off";
      r.dataset.chrome = s.chrome_alpha < 1 ? "translucent" : "solid";
      const wantGlass = s.backdrop === "glass";
      if (wantGlass || glassOn) {
        const got = await invoke("set_glass", { on: wantGlass, dark: p.dark });
        glassOn = wantGlass && got !== "none";
        glassNote = wantGlass ? (got === "mica" ? " Window material: Mica." : got === "blur" ? " Window material: blur (Windows 10 has no Mica)." : " Windows did not allow a see-through window here.") : "";
      }
      r.dataset.glass = glassOn ? "on" : "off";
    });
  });
  // [value, name, note, preview colours: background, surface, text, accent]
  // Shared lists from the core (view.rs), the same ones egui, Slint and iced use.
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
  let snap = $state({ apps: [], busy: 0, status: "" });
  let platform = $state("windows");
  let query = $state("");
  let addUrl = $state("");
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
  const SET_GROUPS = { updates: "Updates", sources: "Accounts", appearance: "Personalisation", about: "Discoverium" };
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

  onMount(async () => {
    platform = await invoke("current_platform");
    hostOs = platform;
    await Promise.all([refresh(), runSearch(), loadInstalled()]);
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
          <button class="x" title="Delete group" onclick={() => invoke("delete_group", { name: g.name })}>✕</button>
        </span>
      {/if}
    {:else}
      <small class="muted">none yet: pick tags below, then save them as a group</small>
    {/each}
    {#if groupEdit && !groupEdit.old}
      <input class="small" placeholder="Group name" bind:value={groupEdit.name} onkeydown={(e) => e.key === "Enter" && saveGroup()} />
      <button class="mini primary" onclick={saveGroup}>Save</button>
      <button class="mini" onclick={() => (groupEdit = null)}>Cancel</button>
    {:else if filterActive(filter) && !activeGroup}
      <button class="mini" onclick={() => (groupEdit = { old: null, name: "" })}>+ Save filter as group</button>
    {/if}
  </div>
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
      <button class="tag" class:on={f.tags.includes(t)} onclick={() => set(toggleTag(f, t))}>{t} <small>{n}</small></button>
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
      <span class="tag" class:auto={ts.auto.includes(t)} title={ts.auto.includes(t) ? "guessed" : "added by you"}>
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

<svelte:window bind:innerWidth={winWidth} />

<main>
  <header>
    <h1>Discoverium</h1>
    <!-- Tabs: a row of buttons here; Material 3 turns this into a rail and
         macOS into a segmented control (CSS only, same buttons). -->
    <nav class="tabs" aria-label="Pages">
      <button class="tab" class:active={tab === "apps"} aria-current={tab === "apps" ? "page" : undefined} onclick={() => (tab = "apps")}><span class="tabicon">{@render matIcon("apps")}</span><span class="tablabel">Apps</span><span class="tabcount">&nbsp;({snap.apps.length})</span></button>
      <button class="tab" class:active={tab === "search"} aria-current={tab === "search" ? "page" : undefined} onclick={() => (tab = "search")}><span class="tabicon">{@render matIcon("search")}</span><span class="tablabel">Search</span></button>
      <button class="tab" class:active={tab === "installed"} aria-current={tab === "installed" ? "page" : undefined} onclick={() => (tab = "installed")}><span class="tabicon">{@render matIcon("installed")}</span><span class="tablabel">Installed</span></button>
      <span class="tabgap"></span>
      <button class="tab gear" class:active={tab === "settings"} title="Settings" aria-label="Settings" aria-current={tab === "settings" ? "page" : undefined} onclick={() => { if (tab !== "settings") pickSection("updates"); tab = "settings"; }}><span class="tabicon">{@render matIcon("settings")}</span><span class="gearglyph">⚙</span><span class="tablabel">Settings</span></button>
    </nav>
  </header>

  <div class="body">
    <section class="main">
      {#if tab === "apps"}
        <div class="toolbar">
          <button onclick={() => invoke("check", { url: null, os: null })}>⟳ Check all</button>
          <input id="addurl" placeholder="A GitHub, GitLab or Codeberg project URL" bind:value={addUrl}
            onkeydown={(e) => e.key === "Enter" && e.currentTarget.nextElementSibling.click()} />
          <button onclick={() => { if (addUrl.trim()) { invoke("add_url", { os: platform, url: addUrl.trim() }); addUrl = ""; } }}>Add</button>
        </div>
        {@render groupsBar()}
        {@render tagFilterBar("apps", appTags, filter, (f) => (filter = f))}
        {@render showBar("apps", appsBase, filterActive(filter))}
        {#if snap.apps.length === 0}
          <p class="muted">No apps tracked yet. Find some in Search, or add a GitHub, GitLab or Codeberg URL above.</p>
        {:else}
          <div class="selbar">
            {#if confirmRemove}
              <span>Remove {selectedApps.length} apps from the list? Their files and installs stay.</span>
              <button class="danger" onclick={() => { bulk("remove_many", { apps: selectedIds }); selApps = {}; confirmRemove = false; }}>Remove</button>
              <button onclick={() => (confirmRemove = false)}>Cancel</button>
            {:else}
              <span class="muted">Select</span>
              <button class="mini" onclick={() => (selApps = pick(shownApps, appKey))}>All</button>
              <button class="mini" onclick={() => (selApps = {})}>None</button>
              <button class="mini" onclick={() => (selApps = pick(shownApps, appKey, (a) => a.has_update))}>With updates</button>
              <span class="muted nowrap" title={hiddenApps ? "Hidden rows stay selected, but actions only act on the ones shown" : ""}>{selText(selectedApps.length, hiddenApps)}</span>
              <span class="grow"></span>
              <button disabled={!selectedApps.length} onclick={() => bulk("check_many", { apps: selectedIds })}>Check selected</button>
              <button disabled={!selectedUpdates} onclick={() => bulk("update_many", { apps: selectedIds })}>Update selected ({selectedUpdates})</button>
              <button disabled={!selectedApps.length} onclick={() => bulk("download_many", { apps: selectedIds })}>Download selected</button>
              <button class="danger" disabled={!selectedApps.length} onclick={() => (confirmRemove = true)}>Remove selected</button>
              <span class="break"></span>
              <span class="muted">Tags</span>
              <input class="small" placeholder="tag" bind:value={bulkTag} />
              <button class="mini" disabled={!selectedApps.length || !bulkTag.trim()} onclick={() => addTag(selectedApps.map(appTarget), bulkTag)}>Add tag to selected</button>
              <button class="mini" disabled={!selectedApps.length || !bulkTag.trim()} onclick={() => invoke("remove_tag", { targets: selectedApps.map(appTarget), tag: bulkTag.trim() })}>Remove tag from selected</button>
              <button class="mini" disabled={!selectedApps.length} title="Guess again from the catalog and GitHub topics (one GitHub call per app); tags you removed stay removed"
                onclick={() => invoke("guess_tags", { targets: selectedApps.map(appTarget) })}>Guess tags for selected</button>
            {/if}
          </div>
          {#if !shownApps.length}{@render nothingMatches("apps")}{/if}
          <table>
            <thead><tr><th class="ck"></th><th>App</th><th>Platform</th><th>Installed</th><th>Latest</th><th></th></tr></thead>
            <tbody>
              {#each shownApps as app (app.url + app.platform)}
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
                    {:else}{app.latest_version || "…"}{/if}
                    {#if (ui.showUpdateHealthIndicator ?? true) && hasHealthIssue(app)}<button class="badge warnbadge linkbadge" title={app.health_report.labels.join("\n") + "\n(click for Settings › Update health)"} onclick={(e) => { e.stopPropagation(); goSettings("health"); }}>health</button>{/if}
                  </td>
                  <td class="actions wrap">
                    <button onclick={(e) => { e.stopPropagation(); invoke("check", { url: app.url, os: app.platform }); }}>Check</button>
                    <button title="Pick a version to download, older ones included" onclick={(e) => { e.stopPropagation(); showVersions(app); }}>Versions</button>
                    {#if app.latest_asset}
                      <button onclick={(e) => { e.stopPropagation(); invoke("download", { url: app.url, os: app.platform }); }}>Download</button>
                    {/if}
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
        {@render tagFilterBar("installed", installedTags, filter, (f) => (filter = f))}
        {@render showBar("installed", installedBase, filterActive(filter) || !!installedQuery)}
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
          <button class="mini" disabled={!selProgKeys.length || !bulkTag.trim()}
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
      {:else if tab === "settings"}
        <div class="setlayout">
          <nav class="setpane" class:collapsed={paneCollapsed} aria-label="Settings categories" onkeydown={paneKeys}>
            <input class="setsearch" type="search" placeholder="Search settings" aria-label="Search settings" bind:value={setQuery} />
            {#each SETTINGS_SECTIONS.filter(([id, name]) => !setQuery.trim() || name.toLowerCase().includes(setQuery.trim().toLowerCase())) as [id, name, ic], i (id)}
              {#if SET_GROUPS[id]}<span class="setgroup">{SET_GROUPS[id]}</span>{/if}
              <button class="setitem" class:active={settingsSection === id} aria-current={settingsSection === id ? "page" : undefined}
                aria-label={id === "health" && healthFlagged.length ? `${name}, ${healthFlagged.length} flagged` : name}
                title={paneCollapsed ? name : ""} onclick={() => pickSection(id)}>
                <span class="seticon">{@render matIcon(ic)}{#if id === "health" && healthFlagged.length}<span class="iconbadge">{healthFlagged.length}</span>{/if}</span>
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
          <label class="check"><input type="checkbox" checked={!!ui.show_prereleases} onchange={(e) => setUi({ show_prereleases: e.currentTarget.checked })} /> Show pre-releases (betas, release candidates) in version lists</label>
          <h4>Window</h4>
          <label class="check"><input type="checkbox" checked={!!ui.close_to_tray} onchange={(e) => setUi({ close_to_tray: e.currentTarget.checked })} /> Keep running in the tray when the window is closed</label>
          <p class="muted small">Off: closing the window quits Discoverium. On: it stays in the tray, where you can open it again, check for updates or quit.</p>
          </section>
          {/if}
          {#if settingsSection === "health"}
          <section class="setsec" id="set-health">
            <h3>Update health</h3>
          <p class="muted">{VIEW?.health_intro ?? ""}</p>
          <div class="healthset">
            {#each HEALTH_CHECKS as [key, def, , text, opts, unit] (key)}
              <label>{text}
                {#if opts}
                  <select value={String(healthGlobal(key, def))} onchange={(e) => setUi({ [key]: Number(e.currentTarget.value) })}>
                    {#each opts as n (n)}<option value={String(n)}>{healthUnit(n, unit)}</option>{/each}
                  </select>
                {:else}
                  <input type="checkbox" checked={!!healthGlobal(key, def)} onchange={(e) => setUi({ [key]: e.currentTarget.checked })} />
                {/if}
              </label>
            {/each}
            <label>Show an indicator in the app list <input type="checkbox" checked={ui.showUpdateHealthIndicator ?? true} onchange={(e) => setUi({ showUpdateHealthIndicator: e.currentTarget.checked })} /></label>
            <label>Hide non-installed apps <input type="checkbox" checked={!!ui.updateHealthHideNonInstalled} onchange={(e) => setUi({ updateHealthHideNonInstalled: e.currentTarget.checked })} /></label>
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
                  <button onclick={() => healthIgnore([app], "always")}>Ignore permanently</button>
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
          <h4>{VIEW?.style_heading ?? "Style"}</h4>
          <div class="styles">
            {#each VIEW?.styles ?? [] as st (st.key)}
              <button class="stylecard" class:on={(ui.style ?? "default") === st.key} aria-pressed={(ui.style ?? "default") === st.key} onclick={() => setUi({ style: st.key === "default" ? null : st.key })}>
                <b>{st.name}</b><small class="muted">{st.note}</small>
              </button>
            {/each}
          </div>
          <p class="muted small">{VIEW?.style_note ?? ""}{glassNote}</p>
          <h4>Theme</h4>
          <div class="themes">
            {#each THEMES as [value, name, note, colours] (value)}
              <button class="theme" class:on={(ui.theme ?? "system") === value} onclick={() => setUi({ theme: value })}>
                <span class="swatch">{#each swatchFor(colours) as c}<span style="background:{c}"></span>{/each}</span>
                <b>{name}</b>
                {#if note}<small class="muted">{note}</small>{/if}
              </button>
            {/each}
          </div>
          <h4>Accent colour</h4>
          <div class="accents">
            {#each ACCENT_PRESETS as c (c)}
              <button class="dot" class:on={(ui.accent ?? themeDefaultAccent) === c} style="background:{c}" title={c} aria-label={`Accent ${c}`}
                onclick={() => setUi({ accent: c })}></button>
            {/each}
            <input type="color" value={ui.accent ?? themeDefaultAccent} title="Pick any colour" oninput={(e) => setUi({ accent: e.currentTarget.value })} />
            <button disabled={!ui.accent} onclick={() => setUi({ accent: null })}>Reset to the theme's colour</button>
          </div>
          <p class="muted">Text on accent-coloured buttons switches between black and white, whichever is easier to read.</p>
          <h4>Layout</h4>
          <label class="check"><input type="checkbox" checked={!!ui.compact} onchange={(e) => setUi({ compact: e.currentTarget.checked })} /> Compact: smaller spacing and icons, more rows on screen</label>
          </section>
          {/if}
          {#if settingsSection === "about"}
          <section class="setsec" id="set-about">
            <h3>About</h3>
            <p>Discoverium for desktop: tracks apps' releases on GitHub, GitLab and Codeberg, from Discoverium and Obtainium.</p>
            <p class="muted">Settings are saved with your apps and apply right away.</p>
            {#if BUILD}<p class="build">Build {BUILD}</p>{/if}
            <p class="muted small">{VIEW?.icon_licence ?? ""}</p>
          </section>
          {/if}
          </div>
        </div>
      {:else}
        <div class="toolbar">
          <label>Platform
            <select bind:value={platform} onchange={() => { selEntries = {}; runSearch(); }}>
              {#each PLATFORMS as [v, l]}<option value={v}>{l}</option>{/each}
            </select>
          </label>
          <input placeholder="Search apps…" bind:value={query} oninput={() => { selEntries = {}; runSearch(); }} />
          <span class="muted">{results.length} apps</span>
        </div>
        {@render tagFilterBar("search", searchTags, searchFilter, (f) => (searchFilter = f))}
        {@render showBar("search", resultsBase, filterActive(searchFilter))}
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

    {#if detail}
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
              <button class="mini" onclick={() => healthIgnore([detail], "always")}>Ignore permanently</button></div>
          {:else if hr.ignored}
            <div class="muted">Update health checks are ignored for this app ({detail.health.enabled ? "for the current version" : "permanently"}).
              <button class="mini" onclick={() => healthIgnore([detail], "watch")}>Restore</button></div>
          {/if}
          <details class="healthover">
            <summary>Update health settings for this app</summary>
            {#each HEALTH_CHECKS as [key, def, over, text, opts, unit] (over)}
              {@const cur = detail.settings?.[over] ?? ""}
              {@const g = healthGlobal(key, def)}
              <label>{text}
                <select value={String(cur)} onchange={(e) => setAppSetting(detail, over, e.currentTarget.value || null)}>
                  <option value="">Use global ({opts ? healthUnit(g, unit) : g ? "on" : "off"})</option>
                  <option value="off">Off</option>
                  {#if opts}{#each opts.filter((n) => n > 0) as n (n)}<option value={String(n)}>{healthUnit(n, unit)}</option>{/each}
                  {:else}<option value="on">On</option>{/if}
                </select>
              </label>
            {/each}
          </details>
        {/if}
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
  <footer>{#if snap.busy > 0}<span class="spin"></span>{/if}{snap.status}</footer>
</main>

<style>
  /* Colours come from the theme variables in index.html; spacing from the
     density below ("compact" in Settings). */
  :global(:root) { --gap: 8px; --pad-btn: 6px 12px; --pad-cell: 8px; --pad-main: 12px 16px; --font: 14px; }
  :global([data-density="compact"]) { --gap: 5px; --pad-btn: 3px 8px; --pad-cell: 4px 6px; --pad-main: 8px 10px; --font: 13px; }
  :global(body) { margin: 0; font-family: var(--font-family, "Segoe UI"), system-ui, sans-serif; font-size: var(--font); background: var(--bg); color: var(--text); }
  main { display: flex; flex-direction: column; height: 100vh; }
  header { display: flex; gap: var(--gap); align-items: center; padding: 10px 16px; border-bottom: 1px solid var(--line-strong); }
  :global([data-density="compact"]) header { padding: 6px 10px; }
  h1 { font-size: 20px; margin: 0 12px 0 0; font-weight: 600; }
  button { background: var(--btn); color: inherit; border: 1px solid var(--btn-border, var(--border)); border-radius: var(--r, 6px); padding: var(--pad-btn); cursor: pointer; font: inherit; min-height: var(--ctl-h, 0); }
  button:hover { background: var(--btn-hover); }
  button:disabled { opacity: .5; cursor: default; }
  button:focus-visible, input:focus-visible, select:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
  button.active, button.primary { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
  button.danger { border-color: var(--danger-border); color: var(--danger-text); }
  input, select { background: var(--input); color: inherit; border: 1px solid var(--border); border-radius: var(--r-input, 6px); padding: var(--pad-btn); font: inherit; }
  input { flex: 1; }
  .body { flex: 1; display: flex; min-height: 0; }
  .main { flex: 1; padding: var(--pad-main); overflow: auto; }
  .toolbar { display: flex; gap: var(--gap); align-items: center; margin-bottom: 12px; }
  table { width: 100%; border-collapse: collapse; }
  table.progs { table-layout: fixed; } table.progs td { overflow-wrap: anywhere; vertical-align: top; }
  th { text-align: left; font-weight: 600; color: var(--heading); font-size: 13px; padding: 6px 8px; }
  td { padding: var(--pad-cell); border-top: 1px solid var(--line); vertical-align: middle; }
  tr { cursor: pointer; } tr.static { cursor: default; }
  .linked { display: flex; gap: var(--gap); align-items: center; margin-bottom: 4px; }
  .cands { list-style: none; margin: 8px 0 0; padding: 0; } .cands li { padding: 6px 0; border-top: 1px dashed var(--line-strong); }
  button.mini { padding: 2px 8px; font-size: 12px; margin-left: 6px; }
  .nowrap { white-space: nowrap; } label input[type="checkbox"] { flex: none; }
  .alt { margin: 8px 0 0; } tr:hover td, tr.sel td { background: var(--raised); }
  .actions { text-align: right; white-space: nowrap; } .actions button { margin-left: 6px; }
  .actions.wrap { white-space: normal; } .actions.wrap button { margin: 0 0 4px 4px; }
  .muted { color: var(--muted); } .accent { color: var(--accent-text); }
  a { color: var(--accent-text); }
  .badge { background: var(--accent); color: var(--on-accent); border-radius: 10px; padding: 1px 8px; font-size: 11px; margin-left: 4px; white-space: nowrap; }
  .badge.held { background: var(--warn-bg); color: var(--warn-text); border: 1px solid var(--warn-text); }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(420px, 1fr)); gap: 10px; }
  .card { display: flex; gap: 12px; align-items: center; background: var(--raised); border: 1px solid var(--line-strong); border-radius: var(--r-card, 10px); padding: 12px; box-shadow: var(--shadow, none); }
  :global([data-density="compact"]) .card { padding: 7px; gap: 8px; }
  .selbar { display: flex; gap: 6px; align-items: center; margin: -4px 0 10px; padding: 6px 8px; background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-box, 8px); flex-wrap: wrap; box-shadow: var(--shadow, none); }
  .selbar button.mini { margin-left: 0; }
  th.ck, td.ck { width: 22px; padding-right: 0; } input[type="checkbox"], input[type="radio"] { flex: none; width: 16px; height: 16px; accent-color: var(--accent); }
  .card.picked { border-color: var(--accent); }
  .groups, .tagbar { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; margin: 0 0 8px; }
  .tag.untagged { font-style: italic; }
  .warnbadge { background: #c77d10; color: #fff; }
  .linkbadge { border: 0; cursor: pointer; font: inherit; font-size: 0.8em; }
  .setlayout { display: flex; gap: 20px; align-items: flex-start; min-height: 100%; }
  .setpane { position: sticky; top: 0; display: flex; flex-direction: column; gap: 2px; width: 210px; flex: none; padding: 4px; border-right: 1px solid var(--line); min-height: calc(100vh - 130px); }
  .setpane.collapsed { width: 52px; }
  .setitem { display: flex; align-items: center; gap: 12px; width: 100%; text-align: left; border: 0; background: transparent; color: var(--text); padding: 9px 10px; border-radius: var(--r-nav, 8px); }
  .setitem:hover:not(:disabled) { background: var(--btn-hover); }
  .setitem.active { background: color-mix(in srgb, var(--accent) 22%, transparent); color: var(--text); font-weight: 600; }
  .setitem.active .seticon { color: var(--accent); }
  .setitem:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  .setitem:disabled { opacity: 0.5; cursor: default; }
  .setpane.collapsed .setitem { justify-content: center; padding: 9px 0; }
  .settoggle { color: var(--muted); }
  .seticon { position: relative; display: inline-flex; flex: none; }
  .iconbadge { position: absolute; top: -6px; right: -9px; min-width: 16px; height: 16px; padding: 0 4px; border-radius: 8px; background: #c77d10; color: #fff; font-size: 10px; font-weight: 700; line-height: 16px; text-align: center; box-sizing: border-box; }
  .setbody { flex: 1; min-width: 0; }
  .setsec > h3 { margin-top: 4px; font-size: 1.25em; }
  .small { font-size: 0.85em; }
  .build { display: block; margin-top: 8px; }
  .healthset { display: grid; gap: 6px; max-width: 640px; }
  .healthset label, .healthover label { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .healthrow { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; padding: 8px 0; border-bottom: 1px solid var(--line); }
  .healthrow ul, .warn ul { margin: 4px 0; padding-left: 18px; }
  .healthover { margin: 8px 0; }
  .healthover label { margin: 4px 0; font-size: 0.92em; }
  .empty { padding: 18px; text-align: center; border: 1px dashed var(--line); border-radius: 8px; margin: 8px 0; }
  .empty p { margin: 0 0 8px; color: var(--muted); }
  .groups { padding: 4px 8px; border-bottom: 1px solid var(--line); }
  .group { display: inline-flex; align-items: center; background: var(--raised); border: 1px solid var(--border); border-radius: 6px; }
  .group.on { border-color: var(--accent); background: var(--accent-soft); }
  .chipbtn { border: none; background: none; padding: 3px 8px; font-size: 13px; }
  .tag { display: inline-flex; align-items: center; gap: 2px; background: var(--btn); border: 1px solid var(--border); border-radius: var(--r-chip, 10px); padding: 1px 8px; font-size: 12px; }
  button.tag { cursor: pointer; } button.tag small { color: var(--muted); margin-left: 3px; }
  .tag.on { background: var(--accent); border-color: var(--accent); color: var(--on-accent); } .tag.on small { color: inherit; opacity: .8; }
  .tag.auto { font-style: italic; color: var(--muted); border-style: dashed; }
  .chips { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 4px; align-items: center; }
  .chips .x, .group .x { padding: 0 4px; font-size: 12px; color: var(--muted); }
  .chips button.mini { margin-left: 0; }
  input.small { flex: 0 1 140px; padding: 2px 8px; font-size: 12px; }
  .selbar .break { flex-basis: 100%; height: 0; }
  .form { background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-box, 8px); padding: 10px; margin-bottom: 10px; box-shadow: var(--shadow, none); }
  .form .toolbar { margin: 8px 0 0; }
  .warn { background: var(--warn-bg); color: var(--warn-text); border: 1px solid var(--warn-text); border-radius: 8px; padding: 8px 10px; margin: 8px 0; }
  .ico { object-fit: contain; flex: none; }
  .who { display: flex; gap: 10px; align-items: center; }
  .ph { flex: none; display: grid; place-items: center; background: var(--accent-soft); font-weight: 700; color: var(--accent-text); }
  .card p { margin: 4px 0; font-size: 13px; } .grow { flex: 1; }
  aside { width: 380px; border-left: 1px solid var(--line-strong); padding: 14px 16px; overflow: auto; }
  aside .row { display: flex; justify-content: space-between; align-items: center; } aside h2 { margin: 0; }
  aside .toolbar { flex-wrap: wrap; }
  .x { background: none; border: none; }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 6px 12px; } dt { color: var(--muted); } dd { margin: 0; word-break: break-all; }
  pre { white-space: pre-wrap; font: 13px/1.4 inherit; background: var(--input); padding: 10px; border-radius: 8px; border: 1px solid var(--line); }
  footer { padding: 6px 16px; border-top: 1px solid var(--line-strong); font-size: 12px; color: var(--muted); display: flex; gap: 8px; align-items: center; min-height: 18px; }
  .spin { width: 12px; height: 12px; border: 2px solid var(--accent); border-top-color: transparent; border-radius: 50%; animation: s 1s linear infinite; }
  @keyframes s { to { transform: rotate(360deg); } }
  .gear { margin-left: auto; font-size: 18px; padding: 2px 10px; }
  /* Settings */
  .settings { max-width: 760px; }
  .settings h2 { margin: 4px 0 4px; font-size: 18px; } .settings h3 { margin: 22px 0 8px; font-size: 15px; }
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
  /* Default look: the tab icons, settings search/groups and FAB are hidden. */
  .tabs { display: contents; }
  .tabicon, .gear .tablabel, .tabgap, .setsearch, .setgroup, .fab { display: none; }
  .tabicon :global(svg) { display: block; }

  /* ---------------------------------------------------------- Material 3 --
     Rail navigation, top app bar, tonal surfaces, list cards, pill buttons,
     chips with checks, segmented Show filters, 52x32 switches, FAB. */
  :global([data-style="material"]) main { display: grid; grid-template-columns: 80px 1fr; grid-template-rows: 64px 1fr auto; }
  :global([data-style="material"]) header { display: contents; }
  :global([data-style="material"]) h1 { grid-column: 2; grid-row: 1; align-self: center; margin: 0 24px; font: 400 22px/28px var(--font-family); color: var(--text); }
  :global([data-style="material"]) .tabs { display: flex; flex-direction: column; align-items: center; gap: 12px; grid-column: 1; grid-row: 1 / 3; padding: 12px 0; background: var(--surface); }
  :global([data-style="material"]) .tabgap { display: block; flex: 1; }
  :global([data-style="material"]) .tab, :global([data-style="material"]) .tab.gear {
    display: flex; flex-direction: column; align-items: center; gap: 4px; width: 80px; min-height: 0; padding: 0; margin: 0;
    background: none !important; border: 0; color: var(--muted); font: 500 12px/16px var(--font-family);
  }
  :global([data-style="material"]) .tab .tabicon { display: grid; place-items: center; width: 56px; height: 32px; border-radius: 16px; color: var(--muted); }
  :global([data-style="material"]) .tab:hover .tabicon { background: color-mix(in srgb, var(--text) 8%, transparent); }
  :global([data-style="material"]) .tab.active .tabicon { background: var(--secondary-container); color: var(--on-secondary-container); }
  :global([data-style="material"]) .tab.active { color: var(--text); font-weight: 700; }
  :global([data-style="material"]) .tabcount, :global([data-style="material"]) .gearglyph { display: none; }
  :global([data-style="material"]) .gear .tablabel { display: inline; }
  :global([data-style="material"]) .body { grid-column: 2; grid-row: 2; }
  :global([data-style="material"]) footer { grid-column: 1 / 3; border-top: 0; background: var(--surface); }
  :global([data-style="material"]) .main { padding: 8px 24px 96px; }
  :global([data-style="material"]) button { border: 0; border-radius: 20px; min-height: 40px; padding: 0 24px; font-weight: 500; letter-spacing: .1px; }
  :global([data-style="material"]) button.mini, :global([data-style="material"]) .chips button.mini { min-height: 32px; padding: 0 12px; border-radius: 8px; border: 1px solid var(--outline); background: transparent; }
  :global([data-style="material"]) button:hover:not(:disabled) { background: color-mix(in srgb, var(--btn) 92%, var(--text)); }
  :global([data-style="material"]) button:active:not(:disabled) { background: color-mix(in srgb, var(--btn) 88%, var(--text)); }
  :global([data-style="material"]) button.primary, :global([data-style="material"]) button.active:not(.tab):not(.setitem) { background: var(--accent); color: var(--on-accent); }
  :global([data-style="material"]) button.primary:hover:not(:disabled) { background: color-mix(in srgb, var(--accent) 92%, var(--on-accent)); }
  :global([data-style="material"]) button.danger { background: transparent; border: 1px solid var(--outline); color: var(--danger-text); }
  :global([data-style="material"]) button:disabled { opacity: .38; }
  :global([data-style="material"]) button.link { min-height: 0; padding: 0; border-radius: 0; background: none; }
  :global([data-style="material"]) input:not([type="checkbox"]):not([type="color"]), :global([data-style="material"]) select {
    min-height: 56px; border: 0; border-radius: 28px; padding: 0 24px; background: var(--sc-high); box-sizing: border-box; }
  :global([data-style="material"]) input.small:not([type="checkbox"]) { min-height: 40px; height: 40px; border-radius: 20px; padding: 0 16px; }
  :global([data-style="material"]) .toolbar button:last-child { background: var(--accent); color: var(--on-accent); }
  :global([data-style="material"]) .tag { min-height: 32px; padding: 0 12px; border-radius: 8px; border: 1px solid var(--outline); background: transparent; font-size: 14px; font-weight: 500; box-sizing: border-box; }
  :global([data-style="material"]) .tag.on { background: var(--secondary-container); color: var(--on-secondary-container); border-color: transparent; }
  :global([data-style="material"]) button.tag.on::before { content: "✓"; margin-right: 6px; }
  :global([data-style="material"]) .tagbar, :global([data-style="material"]) .groups { gap: 8px; margin-bottom: 12px; }
  /* Show filters as one segmented button. */
  :global([data-style="material"]) .showbar { gap: 0; }
  :global([data-style="material"]) .showbar .tag { border-radius: 0; margin-left: -1px; min-height: 40px; padding: 0 16px; }
  :global([data-style="material"]) .showbar .tag:nth-child(2) { border-radius: 20px 0 0 20px; margin-left: 8px; }
  :global([data-style="material"]) .showbar .tag:last-child { border-radius: 0 20px 20px 0; }
  :global([data-style="material"]) .showbar > .muted { margin-right: 0; }
  :global([data-style="material"]) .selbar, :global([data-style="material"]) .form { background: var(--sc-low); border: 0; border-radius: 16px; padding: 12px 16px; box-shadow: none; }
  /* Lists as cards of 72 px items. */
  :global([data-style="material"]) table { border-collapse: separate; border-spacing: 0; background: var(--sc-low); border-radius: 12px; overflow: hidden; }
  :global([data-style="material"]) th { padding: 12px 16px; font: 500 14px/20px var(--font-family); color: var(--muted); }
  :global([data-style="material"]) td { padding: 8px 16px; min-height: 72px; height: 72px; border-top: 1px solid var(--outline-variant); }
  :global([data-style="material"]) tr:hover td { background: color-mix(in srgb, var(--text) 8%, var(--sc-low)); }
  :global([data-style="material"]) tr.sel td { background: var(--secondary-container); color: var(--on-secondary-container); }
  :global([data-style="material"]) .who b { font: 400 16px/24px var(--font-family); }
  :global([data-style="material"]) .who small { font-size: 14px; }
  :global([data-style="material"]) .card { background: var(--sc-low); border: 0; border-radius: 12px; padding: 16px; }
  :global([data-style="material"]) aside { background: var(--sc-low); border-left: 0; border-radius: 16px 0 0 16px; padding: 16px 20px; }
  :global([data-style="material"]) .badge { border-radius: 8px; padding: 2px 8px; background: var(--primary-container); color: var(--on-primary-container); font-weight: 500; }
  /* Settings: a drawer of 56 px fully rounded items; sections as cards. */
  :global([data-style="material"]) .setpane { width: 280px; border-right: 0; padding: 12px; gap: 0; }
  :global([data-style="material"]) .setitem { min-height: 56px; border-radius: 28px; padding: 0 16px 0 16px; font: 500 14px/20px var(--font-family); color: var(--muted); }
  :global([data-style="material"]) .setitem.active { background: var(--secondary-container); color: var(--on-secondary-container); font-weight: 700; }
  :global([data-style="material"]) .setitem.active .seticon { color: var(--on-secondary-container); }
  :global([data-style="material"]) .settings h3, :global([data-style="material"]) .setsec > h3 { font: 400 22px/28px var(--font-family); margin: 8px 0 16px; }
  :global([data-style="material"]) .settings h4 { font: 500 14px/20px var(--font-family); color: var(--accent); margin: 20px 0 8px; }
  :global([data-style="material"]) .setsec .check { min-height: 56px; padding: 0 16px; margin: 0; background: var(--sc-low); flex-direction: row-reverse; justify-content: space-between; font-size: 16px; }
  :global([data-style="material"]) .setsec h4 + .check { border-radius: 12px 12px 0 0; }
  :global([data-style="material"]) .setsec .check:not(:has(+ .check)) { border-radius: 0 0 12px 12px; }
  :global([data-style="material"]) .setsec h4 + .check:not(:has(+ .check)) { border-radius: 12px; }
  :global([data-style="material"]) .setsec .check + .check { border-top: 1px solid var(--outline-variant); }
  :global([data-style="material"]) .theme, :global([data-style="material"]) .stylecard { background: var(--sc-low); border: 1px solid var(--outline-variant); border-radius: 12px; padding: 12px; }
  :global([data-style="material"]) .theme.on, :global([data-style="material"]) .stylecard.on { background: var(--secondary-container); color: var(--on-secondary-container); outline: 0; border-color: transparent; }
  /* 52x32 switch: outlined track, 16 px thumb off; primary track, 24 px thumb on. */
  :global([data-style="material"]) .check input[type="checkbox"] {
    appearance: none; flex: none; width: 52px; height: 32px; margin: 0; border-radius: 16px; position: relative; cursor: pointer;
    background: var(--sc-highest); border: 2px solid var(--outline); box-sizing: border-box; transition: background .15s, border-color .15s; }
  :global([data-style="material"]) .check input[type="checkbox"]::after {
    content: ""; position: absolute; top: 50%; left: 6px; width: 16px; height: 16px; border-radius: 50%; background: var(--outline);
    transform: translateY(-50%); transition: left .15s, width .15s, height .15s, background .15s; }
  :global([data-style="material"]) .check input[type="checkbox"]:checked { background: var(--accent); border-color: var(--accent); }
  :global([data-style="material"]) .check input[type="checkbox"]:checked::after { left: 22px; width: 24px; height: 24px; background: var(--on-accent); }
  :global([data-style="material"]) .check input[type="checkbox"]:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  :global([data-style="material"]) .fab {
    display: flex; align-items: center; gap: 12px; position: fixed; right: 24px; bottom: 40px; z-index: 5; min-height: 56px; padding: 0 20px 0 16px;
    border-radius: 16px; background: var(--primary-container); color: var(--on-primary-container); box-shadow: 0 3px 6px rgba(0,0,0,.3); font-weight: 500; }
  :global([data-style="material"]) .fab:hover { background: color-mix(in srgb, var(--primary-container) 92%, var(--on-primary-container)) !important; }

  /* ------------------------------------------------------------ macOS 27 --
     Segmented tab bar, translucent sidebar with search and groups, grouped
     inset sections with hairlines, switches, small 6 px buttons. */
  :global([data-style="macos"]) header { padding: 10px 16px; border-bottom: 1px solid var(--line); gap: 12px; }
  :global([data-style="macos"]) h1 { font-size: 15px; font-weight: 600; }
  :global([data-style="macos"]) .tabs { display: flex; flex: 1; align-items: center; gap: 2px; }
  :global([data-style="macos"]) .tab:not(.gear) { min-height: 0; padding: 3px 14px; border-radius: 6px; background: transparent; box-shadow: none !important; font-size: 13px; }
  :global([data-style="macos"]) .tabs { background: none; }
  :global([data-style="macos"]) .tab:first-child { margin-left: 4px; }
  :global([data-style="macos"]) .tab.active:not(.gear) { background: var(--accent) !important; color: var(--on-accent); }
  :global([data-style="macos"]) .tab:not(.gear):not(.active):hover { background: color-mix(in srgb, var(--text) 8%, transparent); }
  :global([data-style="macos"]) .tabgap { display: block; flex: 1; }
  :global([data-style="macos"]) .tab.gear { background: transparent; box-shadow: none !important; padding: 4px; border-radius: 7px; min-height: 0; }
  :global([data-style="macos"]) .tab.gear .tabicon { display: grid; place-items: center; width: 26px; height: 26px; border-radius: 6px; color: var(--muted); }
  :global([data-style="macos"]) .tab.gear.active .tabicon { background: color-mix(in srgb, var(--accent) 22%, transparent); color: var(--accent); }
  :global([data-style="macos"]) .tab.gear.active { background: transparent !important; }
  :global([data-style="macos"]) .gearglyph { display: none; }
  :global([data-style="macos"]) button { border: 0; border-radius: 6px; background: var(--btn); font-size: 13px; padding: 3px 10px; }
  :global([data-style="macos"]) button.mini { padding: 1px 8px; font-size: 11px; border-radius: 5px; }
  :global([data-style="macos"]) button:hover:not(:disabled) { background: var(--btn-hover); }
  :global([data-style="macos"]) input:not([type="checkbox"]):not([type="color"]), :global([data-style="macos"]) select { border: 0; border-radius: 6px; background: var(--input); box-shadow: inset 0 0 0 0.5px var(--border); padding: 4px 10px; font-size: 13px; }
  :global([data-style="macos"]) .tag { border: 0; border-radius: 10px; background: color-mix(in srgb, var(--text) 9%, transparent); padding: 1px 8px; font-size: 11px; color: var(--muted); }
  :global([data-style="macos"]) .tag.on { background: var(--accent); color: var(--on-accent); }
  :global([data-style="macos"]) .badge { border-radius: 8px; font-size: 10px; padding: 1px 7px; }
  :global([data-style="macos"]) .selbar, :global([data-style="macos"]) .form, :global([data-style="macos"]) .card { background: var(--raised); border: 0; border-radius: 12px; box-shadow: none; padding: 12px 14px; }
  :global([data-style="macos"]) .main { padding: 18px 24px; }
  :global([data-style="macos"]) table { border-collapse: separate; border-spacing: 0; background: var(--raised); border-radius: 12px; overflow: hidden; }
  :global([data-style="macos"]) th { font-size: 11px; font-weight: 600; letter-spacing: .4px; text-transform: uppercase; color: var(--muted); padding: 8px 14px; background: var(--bg); }
  :global([data-style="macos"]) td { padding: 10px 14px; border-top: 0; box-shadow: inset 0 1px 0 var(--line); }
  :global([data-style="macos"]) td:first-child { box-shadow: inset 52px 1px 0 -51px var(--line); }
  :global([data-style="macos"]) tbody tr:first-child td { box-shadow: none; }
  :global([data-style="macos"]) tr:hover td { background: color-mix(in srgb, var(--text) 4%, var(--raised)); }
  :global([data-style="macos"]) tr.sel td { background: color-mix(in srgb, var(--accent) 18%, var(--raised)); }
  :global([data-style="macos"]) .who b { font-size: 13px; font-weight: 600; }
  :global([data-style="macos"]) .who small { font-size: 12px; }
  :global([data-style="macos"]) aside { border-left: 1px solid var(--line); }
  /* Settings sidebar. */
  :global([data-style="macos"]) .setlayout { gap: 0; margin: -18px -24px; min-height: calc(100vh - 92px); }
  :global([data-style="macos"]) .setpane { width: 240px; padding: 12px 10px; border-right: 0; min-height: calc(100vh - 92px); gap: 1px; box-sizing: border-box; }
  :global([data-style="macos"]) .setpane.collapsed { width: 60px; }
  :global([data-style="macos"]) .setsearch { display: block; flex: none; height: 28px; min-height: 0 !important; width: 100%; box-sizing: border-box; margin: 0 0 10px; border-radius: 8px !important; background: color-mix(in srgb, var(--text) 9%, transparent) !important; box-shadow: none !important; padding: 5px 10px 5px 28px !important;
    background-image: radial-gradient(circle at 12px 50%, transparent 4px, var(--muted) 4.5px, transparent 5.5px) !important; }
  :global([data-style="macos"]) .setpane.collapsed .setsearch, :global([data-style="macos"]) .setpane.collapsed .setgroup { display: none; }
  :global([data-style="macos"]) .setgroup { display: block; margin: 10px 10px 4px; font-size: 11px; font-weight: 600; color: var(--muted); }
  :global([data-style="macos"]) .setitem { padding: 5px 10px; border-radius: 7px; font-size: 13px; gap: 8px; background: transparent; }
  :global([data-style="macos"]) .setitem .seticon { color: var(--accent); }
  :global([data-style="macos"]) .setitem .seticon :global(svg) { width: 16px; height: 16px; }
  :global([data-style="macos"]) .setitem.active { background: var(--accent); color: var(--on-accent); font-weight: 400; }
  :global([data-style="macos"]) .setitem.active .seticon { color: var(--on-accent); }
  :global([data-style="macos"]) .setbody { padding: 24px 28px; max-width: 720px; }
  :global([data-style="macos"]) .settings h3, :global([data-style="macos"]) .setsec > h3 { font-size: 17px; font-weight: 600; margin: 0 0 14px; }
  :global([data-style="macos"]) .settings h4 { font-size: 13px; font-weight: 600; margin: 22px 0 6px 4px; color: var(--text); }
  /* Grouped inset rows: each run of rows under a heading is one card. */
  :global([data-style="macos"]) .setsec .check { margin: 0; padding: 10px 14px; background: var(--raised); flex-direction: row-reverse; justify-content: space-between; font-size: 13px; }
  :global([data-style="macos"]) .setsec h4 + .check { border-radius: 12px 12px 0 0; }
  :global([data-style="macos"]) .setsec .check:not(:has(+ .check)) { border-radius: 0 0 12px 12px; }
  :global([data-style="macos"]) .setsec h4 + .check:not(:has(+ .check)) { border-radius: 12px; }
  :global([data-style="macos"]) .setsec .check + .check { box-shadow: inset 0 1px 0 var(--line); }
  :global([data-style="macos"]) .setsec p.muted { font-size: 11px; margin: 6px 4px; }
  :global([data-style="macos"]) .theme, :global([data-style="macos"]) .stylecard { background: var(--raised); border: 0; border-radius: 12px; box-shadow: none !important; }
  :global([data-style="macos"]) .theme.on, :global([data-style="macos"]) .stylecard.on { outline: 2px solid var(--accent); outline-offset: 0; }
  /* Switches: pill track, white thumb with a soft shadow. */
  :global([data-style="macos"]) .check input[type="checkbox"] {
    appearance: none; flex: none; width: 38px; height: 22px; margin: 0; border-radius: 11px; position: relative; cursor: pointer;
    background: var(--switch-off, #39393d); border: 0; transition: background .15s; }
  :global([data-style="macos"]) .check input[type="checkbox"]::after {
    content: ""; position: absolute; top: 2px; left: 2px; width: 18px; height: 18px; border-radius: 50%; background: #fff;
    box-shadow: 0 1px 3px rgba(0,0,0,.35); transition: left .15s; }
  :global([data-style="macos"]) .check input[type="checkbox"]:checked { background: var(--accent); }
  :global([data-style="macos"]) .check input[type="checkbox"]:checked::after { left: 18px; }
  :global([data-style="macos"]) .check input[type="checkbox"]:focus-visible { outline: 3px solid color-mix(in srgb, var(--accent) 50%, transparent); outline-offset: 1px; }
  :global([data-style="macos"][data-theme="light"]) { --switch-off: #e3e3e6; }
  /* Only ordinary buttons take the style's button shape and height. */
  button.mini, button.tag, .chipbtn, button.x, button.link, button.dot, .setitem, button.theme, button.stylecard { min-height: 0; }
  button.theme, button.stylecard { border-radius: var(--r-card, 8px); border: 1px solid var(--border); }
  button.mini, button.tag, .chipbtn { border-radius: var(--r-chip, 10px); }
  button.dot { border-radius: 50%; }
  .styles { display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 8px; }
  .stylecard { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; text-align: left; padding: 10px 12px; }
  .stylecard.on { border-color: var(--accent); outline: 2px solid var(--accent); }
  .themes { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 10px; }
  .theme { display: flex; flex-direction: column; gap: 6px; padding: 8px; text-align: left; }
  .theme.on { border-color: var(--accent); outline: 2px solid var(--accent); }
  .swatch { display: flex; height: 38px; border-radius: 6px; overflow: hidden; border: 1px solid var(--line); }
  .swatch span { flex: 1; }
  .accents { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .dot { width: 26px; height: 26px; border-radius: 50%; padding: 0; border: 2px solid var(--border); }
  .dot.on { outline: 2px solid var(--text); outline-offset: 2px; }
  /* Accent swatches: always circles, whatever the style's button rules say. */
  button.dot { flex: none; box-sizing: border-box; aspect-ratio: 1; min-width: 0; min-height: 0 !important; padding: 0 !important; border-radius: 50% !important; position: relative; }
  :global([data-style="material"]) button.dot { width: 40px; height: 40px; border: 0; }
  :global([data-style="material"]) button.dot.on { outline: 3px solid var(--text); outline-offset: 3px; }
  :global([data-style="material"]) button.dot.on::after { content: "✓"; position: absolute; inset: 0; display: grid; place-items: center; color: var(--on-accent); font-size: 18px; font-weight: 700; text-shadow: 0 0 2px rgba(0,0,0,.5); }
  :global([data-style="macos"]) button.dot { width: 20px; height: 20px; border: 0; box-shadow: inset 0 0 0 0.5px rgba(0,0,0,.25) !important; }
  :global([data-style="macos"]) button.dot.on { outline: 2px solid var(--text); outline-offset: 2px; }
  :global([data-style="macos"]) button.dot.on::after { content: ""; position: absolute; inset: 7px; border-radius: 50%; background: #fff; }
  input[type="color"] { flex: none; width: 44px; height: 30px; padding: 2px; }
  .check { display: flex; gap: 8px; align-items: center; margin: 6px 0; }
  .token { display: flex; flex-direction: column; gap: 4px; margin: 10px 0 14px; }
  .token .ok { color: var(--text); } .err { color: var(--danger-text); }
  .tokenhead { display: flex; gap: 8px; align-items: center; }
  .tokenrow { display: flex; gap: 6px; align-items: center; }
  .tokenrow input { flex: 1; min-width: 0; font-family: ui-monospace, Consolas, monospace; }
  button.link { background: none; border: none; padding: 0; color: var(--accent); text-decoration: underline; cursor: pointer; font: inherit; }
  /* Versions */
  .versions { list-style: none; margin: 0; padding: 0; }
  .versions li { display: flex; gap: 10px; align-items: center; padding: 6px 0; border-top: 1px solid var(--line); }
  .versions li.off { opacity: .55; }
  .versions .v { min-width: 0; flex: 1; overflow-wrap: anywhere; }
</style>
