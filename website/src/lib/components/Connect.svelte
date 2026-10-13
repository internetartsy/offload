<script>
  import { onMount } from "svelte";
  import SectionHead from "./SectionHead.svelte";
  import OsGuide from "./OsGuide.svelte";
  import { connect, source } from "../content.js";

  let active = $state("mac");

  onMount(() => {
    let saved = null;
    try { saved = localStorage.getItem("offload-os"); } catch {}
    const ua = navigator.userAgent;
    const guess = /Windows/i.test(ua) ? "windows" : /Linux/i.test(ua) && !/Android/i.test(ua) ? "ubuntu" : "mac";
    active = connect.some((c) => c.id === saved) ? saved : guess;
  });

  function pick(id, focus = false) {
    active = id;
    try { localStorage.setItem("offload-os", id); } catch {}
    if (focus) document.getElementById(`tab-${id}`)?.focus();
  }

  function onKey(e, i) {
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    const next = connect[(i + (e.key === "ArrowRight" ? 1 : connect.length - 1)) % connect.length];
    pick(next.id, true);
    e.preventDefault();
  }

  const current = $derived(connect.find((c) => c.id === active));
</script>

<section class="section" id="connect">
  <div class="wrap">
    <SectionHead
      eyebrow="Connect"
      title="Set it up on your computer"
      lead="Pick your system. Install the app, allow Bluetooth, and connect your camera."
    />
    <div class="tabs" role="tablist" aria-label="Operating system">
      {#each connect as os, i}
        <button
          role="tab" id="tab-{os.id}" aria-controls="panel-connect"
          aria-selected={active === os.id} tabindex={active === os.id ? 0 : -1}
          onclick={() => pick(os.id)} onkeydown={(e) => onKey(e, i)}
        >{os.label}</button>
      {/each}
    </div>
    <div class="guides" role="tabpanel" id="panel-connect" aria-labelledby="tab-{active}">
      <OsGuide guide={current.desktop} />
      <OsGuide guide={current.phone} />
    </div>
    <p class="source">
      {source.text}
      <a href={source.repo} target="_blank" rel="noopener">Offload on GitHub →</a>
    </p>
  </div>
</section>

<style>
  .tabs { display: inline-flex; flex-wrap: wrap; gap: 4px; padding: 5px; background: var(--card); border-radius: 999px; margin-bottom: 22px; }
  button { border: 0; background: transparent; color: var(--muted); font: 600 14px var(--font); padding: 9px 20px; border-radius: 999px; cursor: pointer; }
  button[aria-selected="true"] { background: var(--ink); color: var(--bg); }
  .source { margin-top: 18px; color: var(--muted); font-size: 14.5px; }
  .source a { color: var(--text); font-weight: 600; margin-left: 4px; }
  .guides { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 20px; }
  @media (max-width: 860px) { .guides { grid-template-columns: 1fr; } }
</style>
