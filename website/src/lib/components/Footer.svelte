<script>
  import { footer } from "../content.js";
</script>

<footer>
  <div class="wrap">
    <div class="top">
      <div class="brand">
        <span class="mark" aria-hidden="true"></span>
        <div>
          <strong>Offload</strong>
          <p class="status"><span class="dot"></span>Local only: nothing leaves your network</p>
        </div>
      </div>
      <nav aria-label="Footer">
        {#each footer.columns as col}
          <div>
            <span class="title">{col.title}</span>
            {#each col.links as link}<a href={link.href}>{link.label}</a>{/each}
          </div>
        {/each}
      </nav>
    </div>
    <p class="legal">{footer.legal}</p>
  </div>
</footer>

<style>
  footer { border-top: 1px solid var(--line); padding-block: 44px 32px; }
  .top { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 40px; }
  .brand { display: flex; gap: 12px; align-items: start; }
  .mark { width: 30px; height: 30px; border-radius: 9px; background: var(--ink); position: relative; flex: none; }
  .mark::after { content: ""; position: absolute; width: 8px; height: 8px; border-radius: 50%; background: var(--rec); top: 7px; right: 7px; }
  strong { font-size: 17px; }
  .status { display: flex; align-items: center; gap: 8px; color: var(--muted); font-size: 13.5px; margin-top: 2px; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--ok); flex: none; }
  nav { display: flex; flex-wrap: wrap; gap: 56px; }
  nav div { display: grid; gap: 8px; align-content: start; }
  .title { font: 600 13px var(--font); }
  nav a { color: var(--muted); text-decoration: none; font-size: 14px; }
  nav a:hover { color: var(--text); }
  .legal { color: var(--faint); font-size: 12.5px; margin-top: 40px; max-width: 90ch; }
</style>
