<script>
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";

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
  let shownInstalled = $derived(
    onlyWithRepo ? installed.filter((p) => p.suggestions.length || p.tracked.length) : installed,
  );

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
        {#if snap.apps.length === 0}
          <p class="muted">No apps tracked yet. Find some in Search, or add a GitHub URL above.</p>
        {:else}
          <table>
            <thead><tr><th>App</th><th>Platform</th><th>Installed</th><th>Latest</th><th></th></tr></thead>
            <tbody>
              {#each snap.apps as app (app.url + app.platform)}
                <tr class:sel={selected && selected[0] === app.url && selected[1] === app.platform}
                    onclick={() => (selected = [app.url, app.platform])}>
                  <td><div class="who">{@render icon(app.icon_url, app.name, 32)}<div><b>{app.name}</b><br /><small class="muted">{app.author}</small></div></div></td>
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
        </div>
        {#if shownInstalled.length === 0}
          <p class="muted">No installed programs found{installedQuery || onlyWithRepo ? " for that filter" : ""}. (Detection works on Windows; macOS and Linux are coming.)</p>
        {/if}
        <table>
          <thead><tr><th>Program</th><th>Version</th><th>Repos</th><th></th></tr></thead>
          <tbody>
            {#each shownInstalled as p (p.key)}
              <tr class="static">
                <td><div class="who">{@render icon(p.icon_url, p.name, 32)}<div><b>{p.name}</b><br /><small class="muted">{p.publisher ?? ""}</small></div></div></td>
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
                <td class="actions">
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
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else}
        <div class="toolbar">
          <label>Platform
            <select bind:value={platform} onchange={runSearch}>
              {#each PLATFORMS as [v, l]}<option value={v}>{l}</option>{/each}
            </select>
          </label>
          <input placeholder="Search apps…" bind:value={query} oninput={runSearch} />
          <span class="muted">{results.length} apps</span>
        </div>
        <div class="cards">
          {#each results as e (e.name)}
            <article class="card">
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
  .muted { color: #8b9096; } .accent { color: #1fa19a; }
  .badge { background: #1fa19a; color: #fff; border-radius: 10px; padding: 1px 8px; font-size: 11px; margin-left: 4px; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(420px, 1fr)); gap: 10px; }
  .card { display: flex; gap: 12px; align-items: center; background: #24262b; border: 1px solid #2e3036; border-radius: 10px; padding: 12px; }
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
