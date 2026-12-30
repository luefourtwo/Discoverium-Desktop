<script>
  // A dropdown drawn by the app (not the web view's own pop-up), so each
  // style can give its open list its own look. Keyboard as a listbox:
  // Arrow keys, Home and End move; Enter or Space picks; Esc closes;
  // typing jumps to the first option starting with those letters.
  let { value = "", options = [], onchange = () => {}, label = "", disabled = false, tabindex = 0 } = $props();
  let open = $state(false);
  let active = $state(0);
  let btn = $state(null);
  let list = $state(null);
  let pos = $state({ left: 0, top: 0, width: 0, up: false });
  const id = `sel${Math.random().toString(36).slice(2, 8)}`;
  let current = $derived(options.find((o) => String(o.value) === String(value)) ?? options[0]);
  let typed = "", typedAt = 0;

  function place() {
    const r = btn.getBoundingClientRect();
    const h = Math.min(options.length * 36 + 12, 320);
    const up = r.bottom + h + 8 > window.innerHeight && r.top > h;
    pos = { left: r.left, top: up ? r.top - h - 4 : r.bottom + 4, width: r.width, up };
  }
  function show() {
    if (disabled) return;
    active = Math.max(0, options.findIndex((o) => String(o.value) === String(value)));
    place();
    open = true;
    queueMicrotask(() => list?.querySelector(`[data-i="${active}"]`)?.scrollIntoView({ block: "nearest" }));
  }
  function close(focus = true) {
    open = false;
    if (focus) btn?.focus();
  }
  function pick(i) {
    const o = options[i];
    close();
    if (o && String(o.value) !== String(value)) onchange(o.value);
  }
  function move(i) {
    active = Math.max(0, Math.min(options.length - 1, i));
    list?.querySelector(`[data-i="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }
  function keys(e) {
    if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey && e.key !== " ") {
      const now = Date.now();
      typed = (now - typedAt > 700 ? "" : typed) + e.key.toLowerCase();
      typedAt = now;
      const i = options.findIndex((o) => String(o.label).toLowerCase().startsWith(typed));
      if (i >= 0) { if (!open) show(); move(i); }
      return;
    }
    if (!open) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) { e.preventDefault(); show(); }
      return;
    }
    if (e.key === "ArrowDown") { e.preventDefault(); move(active + 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); move(active - 1); }
    else if (e.key === "Home") { e.preventDefault(); move(0); }
    else if (e.key === "End") { e.preventDefault(); move(options.length - 1); }
    else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); pick(active); }
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); }
    else if (e.key === "Tab") { close(false); }
  }
  function outside(e) {
    if (open && !btn?.contains(e.target) && !list?.contains(e.target)) close(false);
  }
</script>

<svelte:window onpointerdown={outside} onresize={() => open && close(false)} />

<button bind:this={btn} type="button" class="select" class:open {disabled} {tabindex} aria-haspopup="listbox" aria-expanded={open}
  aria-controls={id} aria-label={label ? `${label}: ${current?.label ?? ""}` : undefined}
  aria-activedescendant={open ? `${id}-${active}` : undefined}
  onclick={() => (open ? close() : show())} onkeydown={keys}>
  <span class="selval">{current?.label ?? ""}</span><span class="selchev" aria-hidden="true"></span>
</button>
{#if open}
  <ul bind:this={list} class="selmenu" class:up={pos.up} role="listbox" {id} tabindex="-1" aria-label={label || undefined}
    style="left:{pos.left}px; top:{pos.top}px; min-width:{pos.width}px">
    {#each options as o, i (o.value)}
      <li id="{id}-{i}" data-i={i} role="option" aria-selected={String(o.value) === String(value)} class:active={i === active}
        onpointerenter={() => (active = i)} onpointerdown={(e) => e.preventDefault()} onclick={(e) => { e.preventDefault(); pick(i); }}>
        <span class="selmark" aria-hidden="true"></span>{o.label}
      </li>
    {/each}
  </ul>
{/if}
