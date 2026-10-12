<script>
  import { onMount } from "svelte";
  import SectionHead from "./SectionHead.svelte";
  import { downloads } from "../content.js";

  // Lead with the visitor's own system; the others stay one glance away.
  let mine = $state("mac");
  onMount(() => {
    const ua = navigator.userAgent;
    mine = /Windows/i.test(ua) ? "windows" : /Linux/i.test(ua) && !/Android/i.test(ua) ? "ubuntu" : "mac";
  });

  const href = (file) => (downloads.base ? `${downloads.base}/${file}` : null);
</script>

<section class="section" id="download">
  <div class="wrap">
    <SectionHead
      eyebrow="Download · version {downloads.version}"
      title="Install it like any other app"
      lead="A .dmg for Mac, a setup wizard for Windows, a .deb for Ubuntu. One app: it copies from the camera, and receiving from your phone is a switch in Settings."
    />
    <div class="grid">
      {#each downloads.systems as sys}
        <article class="card" class:mine={sys.id === mine}>
          <div class="top">
            <h3>{sys.name}</h3>
            {#if sys.id === mine}<span class="you">Your system</span>{/if}
          </div>
          <p class="req">{sys.req}</p>
          <div class="files">
            {#each sys.files as f}
              {#if href(f.file)}
                <a class="file" href={href(f.file)}>
                  <span class="app">{f.app}<small>{f.note}</small></span>
                  <code>{f.file}</code>
                </a>
              {:else}
                <span class="file off" aria-disabled="true">
                  <span class="app">{f.app}<small>{f.note}</small></span>
                  <code>{f.file}</code>
                </span>
              {/if}
            {/each}
          </div>
          <p class="how">{sys.how}</p>
        </article>
      {/each}
    </div>
    {#if !downloads.base}
      <p class="soon">Downloads go live with the first release. Until then, <a href="#connect">build it yourself</a> in a couple of commands.</p>
    {/if}
  </div>
</section>

<style>
  .grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16px; }
  .card { background: var(--card); border-radius: var(--radius); padding: 24px; display: grid; gap: 12px; align-content: start; border: 2px solid transparent; }
  .mine { border-color: var(--ink); }
  .top { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
  h3 { font-size: 22px; font-weight: 600; }
  .you { font: 600 12px var(--font); background: var(--ink); color: var(--bg); padding: 4px 10px; border-radius: 999px; }
  .req { color: var(--muted); font-size: 13.5px; }
  .files { display: grid; gap: 8px; margin-top: 4px; }
  .file {
    display: grid; gap: 4px; padding: 12px 14px; border-radius: 14px; background: var(--bg);
    text-decoration: none; border: 1px solid var(--line); min-width: 0;
  }
  a.file:hover { border-color: var(--ink); }
  .app { display: flex; justify-content: space-between; gap: 8px; font-weight: 600; font-size: 15px; }
  small { color: var(--muted); font-weight: 400; font-size: 12.5px; }
  code { color: var(--muted); font-size: 12px; overflow-wrap: anywhere; }
  .off { opacity: 0.6; cursor: not-allowed; }
  .how { color: var(--muted); font-size: 13.5px; }
  .soon { margin-top: 18px; color: var(--muted); font-size: 14.5px; }
  .soon a { color: var(--text); font-weight: 600; }
  @media (max-width: 900px) { .grid { grid-template-columns: 1fr; } }
</style>
