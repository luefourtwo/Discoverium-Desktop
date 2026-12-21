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
    await Promise.all([refresh(), runSearch()]);
    await listen("changed", () => {
      refresh();
      runSearch();
    });
  });

  const fmtDate = (d) => (d ? d.slice(0, 10) : "");
  const assetText = (a) =>
    a.latest_asset && a.latest_asset_info
      ? `${a.latest_asset.name} (${a.latest_asset_info.kind}, ${a.latest_asset_info.arch ?? "any"})`
      : "no file for this platform";
</script>

<main>
  <header>
    <h1>Discoverium</h1>
    <button class:active={tab === "apps"} onclick={() => (tab = "apps")}>Apps ({snap.apps.length})</button>
    <button class:active={tab === "search"} onclick={() => (tab = "search")}>Search</button>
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
                  <td><b>{app.name}</b><br /><small class="muted">{app.author}</small></td>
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
              {#if e.icon}<img src={e.icon} alt="" />{:else}<div class="ph">{e.name[0]}</div>{/if}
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
        <div class="row"><h2>{detail.name}</h2><button class="x" onclick={() => (selected = null)}>✕</button></div>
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
  tr { cursor: pointer; } tr:hover td, tr.sel td { background: #24262b; }
  .actions { text-align: right; white-space: nowrap; } .actions button { margin-left: 6px; }
  .muted { color: #8b9096; } .accent { color: #1fa19a; }
  .badge { background: #1fa19a; color: #fff; border-radius: 10px; padding: 1px 8px; font-size: 11px; margin-left: 4px; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(420px, 1fr)); gap: 10px; }
  .card { display: flex; gap: 12px; align-items: center; background: #24262b; border: 1px solid #2e3036; border-radius: 10px; padding: 12px; }
  .card img, .ph { width: 48px; height: 48px; border-radius: 10px; object-fit: cover; }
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
