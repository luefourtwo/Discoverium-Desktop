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
  // [value, name, note, preview colours: background, surface, text, accent]
  const THEMES = [
    ["system", "Follow Windows", "Dark or Light, as Windows is set", null],
    ["dark", "Dark", "", ["#1c1d21", "#2b2d33", "#e6e6e6", "#1fa19a"]],
    ["light", "Light", "", ["#f6f7f9", "#ffffff", "#1d2025", "#0f7f79"]],
    ["oled", "OLED black", "True black background", ["#000000", "#141414", "#e8e8e8", "#1fa19a"]],
    ["contrast", "High contrast", "White on black, strong outlines", ["#000000", "#000000", "#ffffff", "#ffd400"]],
    ["warm", "Warm", "Brown and amber, easier at night", ["#221d18", "#352d25", "#efe4d6", "#d08a3c"]],
  ];
  const swatchFor = (t) => t ?? (UI?.resolve("system") === "light" ? THEMES[2][3] : THEMES[1][3]);
  const ACCENT_PRESETS = ["#1fa19a", "#3b82f6", "#8b5cf6", "#e0457b", "#e5484d", "#f08c2e", "#d08a3c", "#3fae5a", "#ffd400"];
  let themeDefaultAccent = $derived(UI?.accents[UI?.resolve(ui.theme)] ?? "#1fa19a");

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
  const SETTINGS_SECTIONS = [
    ["updates", "Updates", "update"],
    ["health", "Update health", "health"],
    ["sources", "Source-specific", "source"],
    ["appearance", "Appearance", "palette"],
    ["about", "About", "info"],
  ];
  let settingsSection = $derived(SETTINGS_SECTIONS.some(([id]) => id === ui.settings_section) ? ui.settings_section : "updates");
  let winWidth = $state(window.innerWidth);
  // Narrow windows show icons only, without changing the saved choice.
  let paneNarrow = $derived(winWidth < 820);
  let paneCollapsed = $derived(!!ui.settings_collapsed || paneNarrow);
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
  const HEALTH_DAYS = [0, 30, 60, 90, 180, 365, 730];
  const HEALTH_COUNTS = [0, 1, 2, 3, 5, 8, 10, 15, 20];
  // [global key, default, per-app key, label, options (null = on/off), unit]
  const HEALTH_CHECKS = [
    ["updateHealthStaleReleaseDays", 180, "updateHealthStaleRelease", "Flag apps whose latest release is older than", HEALTH_DAYS, "days"],
    ["updateHealthStaleVersionDays", 180, "updateHealthStaleVersion", "Flag apps that have not been updated in", HEALTH_DAYS, "days"],
    ["updateHealthFailedChecksCount", 5, "updateHealthFailedChecks", "Flag apps after this many failed checks", HEALTH_COUNTS, "checks"],
    ["updateHealthArchivedEnabled", true, "updateHealthArchived", "Flag archived sources (GitHub, GitLab, Codeberg)", null],
    ["updateHealthFilteredReleasesCount", 5, "updateHealthFilteredReleases", "Flag apps with this many newer releases hidden by filters", HEALTH_COUNTS, "releases"],
    ["updateHealthMissingCertHashEnabled", false, "updateHealthMissingCertHash", "Flag apps whose file has no published checksum", null],
    ["updateHealthMultipleApksEnabled", false, "updateHealthMultipleApks", "Flag apps where more than one file fits equally well", null],
  ];
  const healthGlobal = (key, def) => ui[key] ?? def;
  const healthUnit = (n, unit) => (n < 1 ? "Off" : `${n} ${n === 1 ? unit.replace(/s$/, "") : unit}`);
  let healthApps = $derived(snap.apps.filter((a) => !a.health_report?.hidden));
  let healthFlagged = $derived(healthApps.filter(hasHealthIssue).sort((x, y) => x.name.localeCompare(y.name)));
  let healthIgnored = $derived(healthApps.filter((a) => a.health_report?.ignored).sort((x, y) => x.name.localeCompare(y.name)));
  const healthIgnore = (apps, how) => invoke("set_health_ignore", { apps: apps.map((a) => ({ url: a.url, os: a.platform })), how });
  const setAppSetting = (app, key, value) => invoke("set_app_settings", { apps: [{ url: app.url, os: app.platform }], values: { [key]: value } });

  // "Show" filters, per tab, saved with the look (ui.show_apps, …). Picked
  // chips combine with "or"; the row combines with the text and tag filters.
  const SHOW = {
    apps: [
      ["update", "Update available", (a) => a.has_update],
      ["current", "Up to date", (a) => !!a.installed_version && !!a.latest_version && !a.has_update],
      ["notinstalled", "Not installed", (a) => !a.installed_version],
      ["held", "Held", (a) => !!a.held],
      ["failed", "Check failed", (a) => (a.consecutive_failed_checks ?? 0) > 0],
      ["health", "Health issue", (a) => hasHealthIssue(a)],
    ],
    installed: [
      ["tracked", "Tracked", (p) => p.tracked.length > 0],
      ["untracked", "Not tracked", (p) => !p.tracked.length],
      ["found", "Repo found", (p) => !p.tracked.length && p.suggestions.length > 0],
      ["norepo", "No repo found", (p) => !p.tracked.length && !p.suggestions.length && p.searched],
      ["manual", "Added by hand", (p) => !!p.manual],
    ],
    search: [
      ["added", "Already added", (e) => !!e.tracked],
      ["notadded", "Not added", (e) => !e.tracked],
    ],
  };
  const SHOW_TIPS = {
    found: "Not tracked yet, but a possible repo is known",
    norepo: "Find repo ran and found nothing, and it isn't tracked",
    failed: "The last update check failed",
    health: "Update health flagged it: it may have quietly stopped updating",
  };
  const showOn = (t) => ui[`show_${t}`] ?? [];
  const passes = (t, x) => { const on = showOn(t); return !on.length || SHOW[t].some(([k, , test]) => on.includes(k) && test(x)); };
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
  const TOKENS = [
    ["github-creds", "GitHub access token", "github_token_set",
      "Raises GitHub's limits from 60 to 5,000 requests an hour, and searches from 10 to 30 a minute, so Find repo runs about 3× faster. For public repos, a fine-grained token with no permissions is enough.",
      "https://github.com/settings/personal-access-tokens/new"],
    ["gitlab-creds", "GitLab access token", "gitlab_token_set",
      "For gitlab.com apps (only needed for private projects or heavy use). A read_api scope is enough.",
      "https://docs.gitlab.com/user/profile/personal_access_tokens/#create-a-personal-access-token"],
    ["forgejo-creds", "Codeberg access token", "forgejo_token_set",
      "For codeberg.org apps only; other Forgejo sites never get it. Only needed for private repos or heavy use.",
      "https://forgejo.org/docs/latest/user/api-usage/#authentication"],
  ];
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
    {#each SHOW[t] as [k, name, test] (k)}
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
    {#if name === "update"}<path d="M21 10.12h-6.78l2.74-2.82c-2.73-2.7-7.15-2.8-9.88-.1-2.73 2.71-2.73 7.08 0 9.79s7.15 2.71 9.88 0C18.32 15.65 19 14.08 19 12.1h2c0 1.98-.88 4.55-2.64 6.29-3.51 3.48-9.21 3.48-12.72 0-3.5-3.47-3.53-9.11-.02-12.58s9.14-3.47 12.65 0L21 3v7.12zM12.5 8v4.25l3.5 2.08-.72 1.21L11 13V8h1.5z" />
    {:else if name === "health"}<path d="M12 5.99 19.53 19H4.47L12 5.99M2.74 18c-.77 1.33.19 3 1.73 3h15.06c1.54 0 2.5-1.67 1.73-3L13.73 4.99c-.77-1.33-2.69-1.33-3.46 0L2.74 18zM11 11v2c0 .55.45 1 1 1s1-.45 1-1v-2c0-.55-.45-1-1-1s-1 .45-1 1zm0 5h2v2h-2z" />
    {:else if name === "source"}<path d="M20 6h-8l-2-2H4c-1.1 0-1.99.9-1.99 2L2 18c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V8c0-1.1-.9-2-2-2zm0 12H4V6h5.17l2 2H20v10zm-2-6H6v-2h12v2zm-4 4H6v-2h8v2z" />
    {:else if name === "palette"}<path d="M12 22C6.49 22 2 17.51 2 12S6.49 2 12 2s10 4.04 10 9c0 3.31-2.69 6-6 6h-1.77c-.28 0-.5.22-.5.5 0 .12.05.23.13.33.41.47.64 1.06.64 1.67 0 1.38-1.12 2.5-2.5 2.5zm0-18c-4.41 0-8 3.59-8 8s3.59 8 8 8c.28 0 .5-.22.5-.5 0-.16-.08-.28-.14-.35-.41-.46-.63-1.05-.63-1.65 0-1.38 1.12-2.5 2.5-2.5H16c2.21 0 4-1.79 4-4 0-3.86-3.59-7-8-7z" /><circle cx="6.5" cy="11.5" r="1.5" /><circle cx="9.5" cy="7.5" r="1.5" /><circle cx="14.5" cy="7.5" r="1.5" /><circle cx="17.5" cy="11.5" r="1.5" />
    {:else if name === "info"}<path d="M11 7h2v2h-2zm0 4h2v6h-2zm1-9C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm0 18c-4.41 0-8-3.59-8-8s3.59-8 8-8 8 3.59 8 8-3.59 8-8 8z" />
    {:else if name === "collapse"}<path d="M15.41 7.41 14 6l-6 6 6 6 1.41-1.41L10.83 12z" />
    {:else if name === "expand"}<path d="M10 6 8.59 7.41 13.17 12l-4.58 4.59L10 18l6-6z" />
    {/if}
  </svg>
{/snippet}

{#snippet tagFilterBar(tab, info, f, set)}
  {@const limit = 24}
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
    <button class:active={tab === "apps"} onclick={() => (tab = "apps")}>Apps ({snap.apps.length})</button>
    <button class:active={tab === "search"} onclick={() => (tab = "search")}>Search</button>
    <button class:active={tab === "installed"} onclick={() => (tab = "installed")}>Installed</button>
    <button class="gear" class:active={tab === "settings"} title="Settings" aria-label="Settings" onclick={() => (tab = "settings")}>⚙</button>
  </header>

  <div class="body">
    <section class="main">
      {#if tab === "apps"}
        <div class="toolbar">
          <button onclick={() => invoke("check", { url: null, os: null })}>⟳ Check all</button>
          <input placeholder="A GitHub, GitLab or Codeberg project URL" bind:value={addUrl}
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
            {#each SETTINGS_SECTIONS as [id, name, ic] (id)}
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
          </section>
          {/if}
          {#if settingsSection === "health"}
          <section class="setsec" id="set-health">
            <h3>Update health</h3>
          <p class="muted">Flags tracked apps that may have quietly stopped updating, or whose settings may be hiding updates. Checked after each update check; disabled apps are left out.</p>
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
          <p class="muted">Tokens are kept in Windows Credential Manager, not in your apps file, and each is only sent to its own site.</p>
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
            <small class="muted">Sends GitHub requests through a mirror, for networks that block GitHub. While it is set, the GitHub token isn't sent, since the proxy would see it.</small>
            {#if tokenMsg.proxy}<small class={tokenMsg.proxy.ok ? "ok" : "err"}>{tokenMsg.proxy.text}</small>{/if}
          </div>
          </section>
          {/if}
          {#if settingsSection === "appearance"}
          <section class="setsec" id="set-appearance">
            <h3>Appearance</h3>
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
            <p class="muted small">Icons: Material Icons by Google, Apache License 2.0.</p>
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

  <footer>{#if snap.busy > 0}<span class="spin"></span>{/if}{snap.status}</footer>
</main>

<style>
  /* Colours come from the theme variables in index.html; spacing from the
     density below ("compact" in Settings). */
  :global(:root) { --gap: 8px; --pad-btn: 6px 12px; --pad-cell: 8px; --pad-main: 12px 16px; --font: 14px; }
  :global([data-density="compact"]) { --gap: 5px; --pad-btn: 3px 8px; --pad-cell: 4px 6px; --pad-main: 8px 10px; --font: 13px; }
  :global(body) { margin: 0; font-family: "Segoe UI", system-ui, sans-serif; font-size: var(--font); background: var(--bg); color: var(--text); }
  main { display: flex; flex-direction: column; height: 100vh; }
  header { display: flex; gap: var(--gap); align-items: center; padding: 10px 16px; border-bottom: 1px solid var(--line-strong); }
  :global([data-density="compact"]) header { padding: 6px 10px; }
  h1 { font-size: 20px; margin: 0 12px 0 0; font-weight: 600; }
  button { background: var(--btn); color: inherit; border: 1px solid var(--border); border-radius: 6px; padding: var(--pad-btn); cursor: pointer; font: inherit; }
  button:hover { background: var(--btn-hover); }
  button:disabled { opacity: .5; cursor: default; }
  button:focus-visible, input:focus-visible, select:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
  button.active, button.primary { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
  button.danger { border-color: var(--danger-border); color: var(--danger-text); }
  input, select { background: var(--input); color: inherit; border: 1px solid var(--border); border-radius: 6px; padding: var(--pad-btn); font: inherit; }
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
  .card { display: flex; gap: 12px; align-items: center; background: var(--raised); border: 1px solid var(--line-strong); border-radius: 10px; padding: 12px; }
  :global([data-density="compact"]) .card { padding: 7px; gap: 8px; }
  .selbar { display: flex; gap: 6px; align-items: center; margin: -4px 0 10px; padding: 6px 8px; background: var(--surface); border: 1px solid var(--line); border-radius: 8px; flex-wrap: wrap; }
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
  .setitem { display: flex; align-items: center; gap: 12px; width: 100%; text-align: left; border: 0; background: transparent; color: var(--text); padding: 9px 10px; border-radius: 8px; }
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
  .tag { display: inline-flex; align-items: center; gap: 2px; background: var(--btn); border: 1px solid var(--border); border-radius: 10px; padding: 1px 8px; font-size: 12px; }
  button.tag { cursor: pointer; } button.tag small { color: var(--muted); margin-left: 3px; }
  .tag.on { background: var(--accent); border-color: var(--accent); color: var(--on-accent); } .tag.on small { color: inherit; opacity: .8; }
  .tag.auto { font-style: italic; color: var(--muted); border-style: dashed; }
  .chips { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 4px; align-items: center; }
  .chips .x, .group .x { padding: 0 4px; font-size: 12px; color: var(--muted); }
  .chips button.mini { margin-left: 0; }
  input.small { flex: 0 1 140px; padding: 2px 8px; font-size: 12px; }
  .selbar .break { flex-basis: 100%; height: 0; }
  .form { background: var(--surface); border: 1px solid var(--line); border-radius: 8px; padding: 10px; margin-bottom: 10px; }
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
  .themes { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 10px; }
  .theme { display: flex; flex-direction: column; gap: 6px; padding: 8px; text-align: left; }
  .theme.on { border-color: var(--accent); outline: 2px solid var(--accent); }
  .swatch { display: flex; height: 38px; border-radius: 6px; overflow: hidden; border: 1px solid var(--line); }
  .swatch span { flex: 1; }
  .accents { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .dot { width: 26px; height: 26px; border-radius: 50%; padding: 0; border: 2px solid var(--border); }
  .dot.on { outline: 2px solid var(--text); outline-offset: 2px; }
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
