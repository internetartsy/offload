<script>
  import { nav } from "../content.js";
  import { Download } from "@lucide/svelte";
</script>

<div class="bar">
  <nav aria-label="Main">
    <a class="brand" href="#top">
      <span class="mark" aria-hidden="true"></span>Offload
    </a>
    <div class="links">
      {#each nav as item}
        <a href={item.href}>{item.label}</a>
      {/each}
    </div>
    <a class="go" href="#download"><Download size={14} aria-hidden="true" /> Download</a>
  </nav>
</div>

<style>
  .bar {
    position: sticky; top: calc(env(safe-area-inset-top, 0px) + 12px); z-index: 20;
    padding-inline: 16px; margin-bottom: -76px;
  }
  nav {
    max-width: 760px; margin: 0 auto; /* wider on large screens, below */ height: 60px; padding: 0 10px 0 14px;
    display: flex; align-items: center; gap: 16px;
    background: color-mix(in srgb, var(--bg) 92%, transparent);
    backdrop-filter: blur(12px); border-radius: 18px;
    box-shadow: 0 1px 0 var(--line), 0 12px 32px -14px rgb(0 0 0 / 0.25);
  }
  .brand { display: flex; align-items: center; gap: 10px; font-weight: 600; text-decoration: none; }
  .mark { width: 28px; height: 28px; border-radius: 8px; background: var(--ink); position: relative; flex: none; }
  .mark::after {
    content: ""; position: absolute; width: 8px; height: 8px; border-radius: 50%;
    background: var(--rec); top: 6px; right: 6px;
  }
  .links { display: flex; gap: 24px; margin-inline: auto; font-size: 14px; }
  .links a { text-decoration: none; color: var(--muted); }
  .links a:hover { color: var(--text); }
  .go {
    display: inline-flex; align-items: center; gap: 6px;
    background: var(--ink); color: var(--bg); text-decoration: none;
    font: 600 14px var(--font); padding: 9px 16px; border-radius: 999px; white-space: nowrap;
  }
  @media (min-width: 1100px) { nav { max-width: 920px; } .links { gap: 32px; } }
  @media (max-width: 900px) { .links { gap: 18px; } }
  @media (max-width: 720px) { .links { display: none; } .go { margin-left: auto; } }
</style>
