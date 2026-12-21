<script>
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";

  // Send uncaught UI errors to the app's log (logs/ui-errors.log).
  const logError = (what, err) =>
    invoke("log_ui_error", { message: `${what}: ${err?.stack ?? err?.message ?? err}` }).catch(() => {});
  window.addEventListener("error", (e) => logError("error", e.error ?? e.message));
  window.addEventListener("unhandledrejection", (e) => logError("unhandled rejection", e.reason));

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
  let onlyWithRepo = $state(false);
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
  let filter = $state({ tags: [], match_all: false });
  let searchFilter = $state({ tags: [], match_all: false });
  const matches = (tags, f) =>
    !f.tags.length || (f.match_all ? f.tags.every((t) => tags.includes(t)) : f.tags.some((t) => tags.includes(t)));
  const toggleTag = (f, t) => ({ ...f, tags: f.tags.includes(t) ? f.tags.filter((x) => x !== t) : [...f.tags, t] });
  const sameSet = (a, b) => a.length === b.length && a.every((x) => b.includes(x));
  let activeGroup = $derived(
    (snap.groups ?? []).find((g) => filter.tags.length && sameSet(g.tags, filter.tags) && g.match_all === filter.match_all)?.name ?? null,
  );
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
    else invoke("save_group", { group: { name: groupEdit.name, tags: filter.tags, match_all: filter.match_all } });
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

  let shownApps = $derived(snap.apps.filter((a) => matches(a.tags?.tags ?? [], filter)));
  let shownInstalled = $derived(
    installed
      .filter((p) => !onlyWithRepo || p.suggestions.length || p.tracked.length)
      .filter((p) => matches(p.tags?.tags ?? [], filter)),
  );
  let shownResults = $derived(results.filter((e) => matches(e.tags ?? [], searchFilter)));
  let searchCounts = $derived.by(() => {
    const c = {};
    for (const e of results) for (const t of e.tags ?? []) c[t] = (c[t] ?? 0) + 1;
    return Object.entries(c).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
  });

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
  let selectedApps = $derived(snap.apps.filter((a) => selApps[appKey(a)]));
  let selectedIds = $derived(selectedApps.map((a) => ({ url: a.url, os: a.platform })));
  let selectedUpdates = $derived(selectedApps.filter((a) => a.has_update && a.latest_asset).length);
  let shownProgSel = $derived(shownInstalled.filter((p) => selProgs[p.key]).length);
  function bulk(cmd, args) { invoke(cmd, args); }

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
            onclick={() => (filter = activeGroup === g.name ? { tags: [], match_all: false } : { tags: [...g.tags], match_all: g.match_all })}>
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
    {:else if filter.tags.length && !activeGroup}
      <button class="mini" onclick={() => (groupEdit = { old: null, name: "" })}>+ Save filter as group</button>
    {/if}
  </div>
{/snippet}

{#snippet tagFilterBar(counts, f, set)}
  <div class="tagbar">
    <span class="muted">Tags</span>
    {#each counts as [t, n] (t)}
      <button class="tag" class:on={f.tags.includes(t)} onclick={() => set(toggleTag(f, t))}>{t} <small>{n}</small></button>
    {:else}
      <small class="muted">no tags yet</small>
    {/each}
    {#if f.tags.length}
      <button class="mini" title="Switch between items with all of the picked tags and items with any of them"
        onclick={() => set({ ...f, match_all: !f.match_all })}>{f.match_all ? "All of these" : "Any of these"}</button>
      <button class="mini" onclick={() => set({ tags: [], match_all: f.match_all })}>Clear</button>
    {/if}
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
      <input class="small" placeholder="tag" bind:value={tagText} onclick={(e) => e.stopPropagation()}
        onkeydown={(e) => { if (e.key === "Enter") { addTag([target], tagText); tagText = ""; tagInputFor = null; } else if (e.key === "Escape") tagInputFor = null; }} />
    {:else}
      <button class="x" title="Add a tag" onclick={(e) => { e.stopPropagation(); tagInputFor = rowKey; tagText = ""; }}>+</button>
    {/if}
  </div>
{/snippet}

<main>
  <header>
    <h1>Discoverium</h1>
    <button class:active={tab === "apps"} onclick={() => (tab = "apps")}>Apps ({snap.apps.length})</button>
    <button class:active={tab === "search"} onclick={() => (tab = "search")}>Search</button>
    <button class:active={tab === "installed"} onclick={() => (tab = "installed")}>Installed</button>
  </header>

  <div class="body">
    <section class="main">
      {#if tab === "apps"}
        <div class="toolbar">
          <button onclick={() => invoke("check", { url: null, os: null })}>⟳ Check all</button>
          <input placeholder="https://github.com/owner/repo" bind:value={addUrl}
            onkeydown={(e) => e.key === "Enter" && e.currentTarget.nextElementSibling.click()} />
          <button onclick={() => { if (addUrl.trim()) { invoke("add_url", { os: platform, url: addUrl.trim() }); addUrl = ""; } }}>Add</button>
        </div>
        {@render groupsBar()}
        {@render tagFilterBar(snap.tag_counts ?? [], filter, (f) => (filter = f))}
        {#if snap.apps.length === 0}
          <p class="muted">No apps tracked yet. Find some in Search, or add a GitHub URL above.</p>
        {:else}
          <div class="selbar">
            {#if confirmRemove}
              <span>Remove {count(selApps)} apps from the list? Their files and installs stay.</span>
              <button class="danger" onclick={() => { bulk("remove_many", { apps: selectedIds }); selApps = {}; confirmRemove = false; }}>Remove</button>
              <button onclick={() => (confirmRemove = false)}>Cancel</button>
            {:else}
              <span class="muted">Select</span>
              <button class="mini" onclick={() => (selApps = pick(shownApps, appKey))}>All</button>
              <button class="mini" onclick={() => (selApps = {})}>None</button>
              <button class="mini" onclick={() => (selApps = pick(shownApps, appKey, (a) => a.has_update))}>With updates</button>
              <span class="muted nowrap">{count(selApps)} selected</span>
              <span class="grow"></span>
              <button disabled={!count(selApps)} onclick={() => bulk("check_many", { apps: selectedIds })}>Check selected</button>
              <button disabled={!selectedUpdates} onclick={() => bulk("update_many", { apps: selectedIds })}>Update selected ({selectedUpdates})</button>
              <button disabled={!count(selApps)} onclick={() => bulk("download_many", { apps: selectedIds })}>Download selected</button>
              <button class="danger" disabled={!count(selApps)} onclick={() => (confirmRemove = true)}>Remove selected</button>
              <span class="break"></span>
              <span class="muted">Tags</span>
              <input class="small" placeholder="tag" bind:value={bulkTag} />
              <button class="mini" disabled={!count(selApps) || !bulkTag.trim()} onclick={() => addTag(selectedApps.map(appTarget), bulkTag)}>Add tag to selected</button>
              <button class="mini" disabled={!count(selApps) || !bulkTag.trim()} onclick={() => invoke("remove_tag", { targets: selectedApps.map(appTarget), tag: bulkTag.trim() })}>Remove tag from selected</button>
              <button class="mini" disabled={!count(selApps)} title="Guess again from the catalog and GitHub topics (one GitHub call per app); tags you removed stay removed"
                onclick={() => invoke("guess_tags", { targets: selectedApps.map(appTarget) })}>Guess tags for selected</button>
            {/if}
          </div>
          <table>
            <thead><tr><th class="ck"></th><th>App</th><th>Platform</th><th>Installed</th><th>Latest</th><th></th></tr></thead>
            <tbody>
              {#each shownApps as app (app.url + app.platform)}
                <tr class:sel={selected && selected[0] === app.url && selected[1] === app.platform}
                    onclick={() => (selected = [app.url, app.platform])}>
                  <td class="ck" onclick={(e) => e.stopPropagation()}>
                    <input type="checkbox" checked={!!selApps[appKey(app)]} onchange={() => (selApps = toggle(selApps, appKey(app)))} />
                  </td>
                  <td><div class="who">{@render icon(app.icon_url, app.name, 32)}<div><b>{app.name}</b><br /><small class="muted">{app.author}</small>{@render tagChips(app.tags, appTarget(app), appKey(app))}</div></div></td>
                  <td>{label(app.platform)}</td>
                  <td>{app.installed_version ?? "—"}</td>
                  <td>
                    {#if app.has_update}<span class="accent">{app.latest_version} <span class="badge">update</span></span>
                    {:else}{app.latest_version || "…"}{/if}
                  </td>
                  <td class="actions">
                    <button onclick={(e) => { e.stopPropagation(); invoke("check", { url: app.url, os: app.platform }); }}>Check</button>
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
          <label class="muted nowrap"><input type="checkbox" bind:checked={onlyWithRepo} /> With a repo</label>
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
        {@render tagFilterBar(snap.tag_counts ?? [], filter, (f) => (filter = f))}
        {#if shownInstalled.length === 0}
          <p class="muted">No installed programs found{installedQuery || onlyWithRepo ? " for that filter" : ""}. (Detection works on Windows; macOS and Linux are coming.)</p>
        {/if}
        <div class="selbar">
          <span class="muted">Select</span>
          <button class="mini" onclick={() => (selProgs = { ...selProgs, ...pick(shownInstalled, (p) => p.key) })}>All</button>
          <button class="mini" onclick={() => (selProgs = {})}>None</button>
          <button class="mini" onclick={() => (selProgs = pick(shownInstalled, (p) => p.key, (p) => p.suggestions.length || p.tracked.length))}>With a repo</button>
          <button class="mini" onclick={() => (selProgs = pick(shownInstalled, (p) => p.key, (p) => !p.tracked.length))}>Untracked</button>
          <span class="muted nowrap">{count(selProgs)} selected{shownProgSel !== count(selProgs) ? ` (${shownProgSel} shown)` : ""}</span>
          <span class="grow"></span>
          <button disabled={!count(selProgs) || !!snap.finding}
            title="Homepage links first, then GitHub search (10 a minute). Stop it with the Stop button above."
            onclick={() => bulk("find_repos_many", { keys: Object.keys(selProgs) })}>Find repo for selected</button>
          <button disabled={!count(selProgs)}
            title="Only installer links, catalog matches and repos marked likely official are tracked; the rest are skipped"
            onclick={() => bulk("track_official_many", { keys: Object.keys(selProgs) })}>Track official repo for selected</button>
          <span class="break"></span>
          <span class="muted">Tags</span>
          <input class="small" placeholder="tag" bind:value={bulkTag} />
          <button class="mini" disabled={!count(selProgs) || !bulkTag.trim()}
            onclick={() => addTag(Object.keys(selProgs).map((key) => ({ kind: "program", key })), bulkTag)}>Add tag to selected</button>
          <button class="mini" disabled={!count(selProgs) || !bulkTag.trim()}
            onclick={() => invoke("remove_tag", { targets: Object.keys(selProgs).map((key) => ({ kind: "program", key })), tag: bulkTag.trim() })}>Remove tag from selected</button>
          <button class="mini" disabled={!count(selProgs)}
            onclick={() => invoke("guess_tags", { targets: Object.keys(selProgs).map((key) => ({ kind: "program", key })) })}>Guess tags for selected</button>
        </div>
        <table class="progs">
          <colgroup><col style="width: 30px" /><col /><col style="width: 120px" /><col style="width: 30%" /><col style="width: 220px" /></colgroup>
          <thead><tr><th class="ck"></th><th>Program</th><th>Version</th><th>Repos</th><th></th></tr></thead>
          <tbody>
            {#each shownInstalled as p (p.key)}
              <tr class="static">
                <td class="ck"><input type="checkbox" checked={!!selProgs[p.key]} onchange={() => (selProgs = toggle(selProgs, p.key))} /></td>
                <td><div class="who">{@render icon(p.icon_url, p.name, 32)}<div><b>{p.name}</b>{#if p.manual}<span class="badge">manual</span>{/if}<br /><small class="muted">{p.publisher ?? ""}</small>{@render tagChips(p.tags, progTarget(p), p.key)}</div></div></td>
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
                  <button onclick={() => invoke("guess_tags", { targets: [progTarget(p)] })}>Guess tags</button>
                  {#if p.manual}
                    <button onclick={() => editManual(p.key)}>Edit</button>
                    <button class="danger" onclick={() => invoke("remove_manual", { key: p.key })}>Remove program</button>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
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
        {@render tagFilterBar(searchCounts, searchFilter, (f) => { searchFilter = f; selEntries = {}; })}
        <div class="selbar">
          <span class="muted">Select</span>
          <button class="mini" onclick={() => (selEntries = pick(shownResults, (e) => e.name, (e) => !e.tracked))}>All</button>
          <button class="mini" onclick={() => (selEntries = {})}>None</button>
          <span class="muted nowrap">{count(selEntries)} selected</span>
          <span class="grow"></span>
          <button class="primary" disabled={!count(selEntries)}
            onclick={() => { bulk("add_entries", { os: platform, names: Object.keys(selEntries) }); selEntries = {}; }}>Add selected</button>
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
          <button class="danger" onclick={() => { invoke("remove", { url: detail.url, os: detail.platform }); selected = null; }}>Remove</button>
        </div>
        <h3>Changelog</h3>
        <pre>{detail.changelog ?? "—"}</pre>
      </aside>
    {/if}
  </div>

  <footer>{#if snap.busy > 0}<span class="spin"></span>{/if}{snap.status}</footer>
</main>

<style>
  :global(html) { color-scheme: dark; }
  :global(body) { margin: 0; font-family: "Segoe UI", system-ui, sans-serif; background: #1c1d21; color: #e6e6e6; }
  main { display: flex; flex-direction: column; height: 100vh; }
  header { display: flex; gap: 8px; align-items: center; padding: 10px 16px; border-bottom: 1px solid #2e3036; }
  h1 { font-size: 20px; margin: 0 12px 0 0; font-weight: 600; }
  button { background: #2b2d33; color: inherit; border: 1px solid #3a3d45; border-radius: 6px; padding: 6px 12px; cursor: pointer; font: inherit; }
  button:hover { background: #34373e; }
  button:disabled { opacity: .5; cursor: default; }
  button.active, button.primary { background: #1fa19a; border-color: #1fa19a; color: #fff; }
  button.danger { border-color: #8a3b3b; color: #f19b9b; }
  input, select { background: #15161a; color: inherit; border: 1px solid #3a3d45; border-radius: 6px; padding: 6px 10px; font: inherit; }
  input { flex: 1; }
  .body { flex: 1; display: flex; min-height: 0; }
  .main { flex: 1; padding: 12px 16px; overflow: auto; }
  .toolbar { display: flex; gap: 8px; align-items: center; margin-bottom: 12px; }
  table { width: 100%; border-collapse: collapse; }
  table.progs { table-layout: fixed; } table.progs td { overflow-wrap: anywhere; } td.repo { max-width: none; }
  th { text-align: left; font-weight: 600; color: #9aa0a6; font-size: 13px; padding: 6px 8px; }
  td { padding: 8px; border-top: 1px solid #2a2c31; }
  tr { cursor: pointer; } tr.static { cursor: default; }
  td.repo { max-width: 420px; word-break: break-all; }
  .linked { display: flex; gap: 8px; align-items: center; margin-bottom: 4px; }
  .cands { list-style: none; margin: 8px 0 0; padding: 0; } .cands li { padding: 6px 0; border-top: 1px dashed #2e3036; }
  button.mini { padding: 2px 8px; font-size: 12px; margin-left: 6px; }
  .nowrap { white-space: nowrap; } label input[type="checkbox"] { flex: none; }
  .actions { vertical-align: top; } .alt { margin: 8px 0 0; } tr:hover td, tr.sel td { background: #24262b; }
  .actions { text-align: right; white-space: nowrap; } .actions button { margin-left: 6px; }
  .actions.wrap { white-space: normal; } .actions.wrap button { margin: 0 0 4px 4px; }
  .muted { color: #8b9096; } .accent { color: #1fa19a; }
  .badge { background: #1fa19a; color: #fff; border-radius: 10px; padding: 1px 8px; font-size: 11px; margin-left: 4px; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(420px, 1fr)); gap: 10px; }
  .card { display: flex; gap: 12px; align-items: center; background: #24262b; border: 1px solid #2e3036; border-radius: 10px; padding: 12px; }
  .selbar { display: flex; gap: 6px; align-items: center; margin: -4px 0 10px; padding: 6px 8px; background: #202227; border: 1px solid #2a2c31; border-radius: 8px; flex-wrap: wrap; }
  .selbar button.mini { margin-left: 0; }
  th.ck, td.ck { width: 22px; padding-right: 0; } input[type="checkbox"] { flex: none; width: 16px; height: 16px; accent-color: #1fa19a; }
  .card.picked { border-color: #1fa19a; }
  .groups, .tagbar { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; margin: 0 0 8px; }
  .groups { padding: 4px 8px; border-bottom: 1px solid #2a2c31; }
  .group { display: inline-flex; align-items: center; background: #24262b; border: 1px solid #34373e; border-radius: 6px; }
  .group.on { border-color: #1fa19a; background: #1fa19a22; }
  .chipbtn { border: none; background: none; padding: 3px 8px; font-size: 13px; }
  .tag { display: inline-flex; align-items: center; gap: 2px; background: #2b2d33; border: 1px solid #3a3d45; border-radius: 10px; padding: 1px 8px; font-size: 12px; }
  button.tag { cursor: pointer; } button.tag small { color: #8b9096; margin-left: 3px; }
  .tag.on { background: #1fa19a; border-color: #1fa19a; color: #fff; } .tag.on small { color: #e6fffd; }
  .tag.auto { font-style: italic; color: #9aa0a6; border-style: dashed; }
  .chips { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 4px; align-items: center; }
  .chips .x, .group .x { padding: 0 4px; font-size: 12px; color: #8b9096; }
  input.small { flex: 0 1 140px; padding: 2px 8px; font-size: 12px; }
  .selbar .break { flex-basis: 100%; height: 0; }
  .form { background: #202227; border: 1px solid #2a2c31; border-radius: 8px; padding: 10px; margin-bottom: 10px; }
  .form .toolbar { margin: 8px 0 0; }
  .ico { object-fit: contain; flex: none; }
  .ph { flex: none; display: grid; place-items: center; }
  .who { display: flex; gap: 10px; align-items: center; }
  .ph { background: #1fa19a33; display: grid; place-items: center; font-weight: 700; color: #1fa19a; }
  .card p { margin: 4px 0; font-size: 13px; } .grow { flex: 1; }
  aside { width: 360px; border-left: 1px solid #2e3036; padding: 14px 16px; overflow: auto; }
  aside .row { display: flex; justify-content: space-between; align-items: center; } aside h2 { margin: 0; }
  .x { background: none; border: none; }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 6px 12px; } dt { color: #8b9096; } dd { margin: 0; word-break: break-all; }
  pre { white-space: pre-wrap; font: 13px/1.4 inherit; background: #15161a; padding: 10px; border-radius: 8px; }
  footer { padding: 6px 16px; border-top: 1px solid #2e3036; font-size: 12px; color: #8b9096; display: flex; gap: 8px; align-items: center; min-height: 18px; }
  .spin { width: 12px; height: 12px; border: 2px solid #1fa19a; border-top-color: transparent; border-radius: 50%; animation: s 1s linear infinite; }
  @keyframes s { to { transform: rotate(360deg); } }
</style>
