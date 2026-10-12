<script>
  /** The app mid-transfer, built from real file names from a Pocket 4 Pro test. */
  import { transfer } from "../content.js";
</script>

<div class="frame" aria-label="Offload copying clips from an {transfer.camera}">
  <div class="window">
    <div class="titlebar">
      <span class="lights" aria-hidden="true"><i></i><i></i><i></i></span>
      <span class="title">Offload</span>
    </div>
    <div class="body">
      <div class="head">
        <div>
          <strong>Copying from {transfer.camera}</strong>
          <span class="sub">Saving to ~/Movies/Offload · sorted by quality</span>
        </div>
        <span class="live"><span class="dot"></span>LIVE</span>
      </div>
      <ul class="steps">
        {#each transfer.steps as step}
          <li><span class="tick">✓</span>{step.label}<span class="meta">{step.meta}</span></li>
        {/each}
      </ul>
      <ul class="files">
        {#each transfer.files as f}
          <li class:active={f.active}>
            <span class="ext">MP4</span>
            <span class="name">{f.name}</span>
            <span class="fmt">{f.format} · {f.size}</span>
            <span class="state">{f.state}</span>
            {#if f.active}<span class="bar" aria-hidden="true"><span></span></span>{/if}
          </li>
        {/each}
      </ul>
    </div>
  </div>
</div>

<style>
  .frame {
    padding: 14px; border-radius: 30px;
    background: color-mix(in srgb, var(--bg) 55%, transparent);
    box-shadow: 0 30px 80px -30px rgb(120 20 10 / 0.45);
    max-width: 920px; margin: 0 auto;
  }
  .window { background: var(--bg); border-radius: 20px; overflow: hidden; border: 1px solid var(--line); text-align: left; }
  .titlebar { display: flex; align-items: center; gap: 12px; padding: 12px 16px; border-bottom: 1px solid var(--line); }
  .lights { display: flex; gap: 7px; }
  .lights i { width: 11px; height: 11px; border-radius: 50%; background: var(--card-2); }
  .title { font: 500 13px var(--font); color: var(--muted); }
  .body { padding: 22px; display: grid; gap: 18px; }
  .head { display: flex; justify-content: space-between; gap: 16px; align-items: start; }
  .head strong { display: block; font-size: 17px; }
  .sub { display: block; color: var(--muted); font-size: 13px; margin-top: 2px; }
  .live { font: 500 12px var(--mono); color: var(--rec); display: inline-flex; gap: 6px; align-items: center; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--rec); animation: blink 1.6s steps(2, start) infinite; }
  @keyframes blink { to { visibility: hidden; } }
  .steps { list-style: none; margin: 0; padding: 0; display: grid; gap: 10px; }
  .steps li { display: grid; grid-template-columns: 20px 1fr auto; gap: 10px; align-items: center; font-size: 14px; }
  .tick { width: 18px; height: 18px; border-radius: 50%; background: var(--ink); color: var(--bg); display: grid; place-items: center; font-size: 10px; }
  .meta { color: var(--muted); font: 12px var(--mono); }
  .files { list-style: none; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: 14px; overflow: hidden; }
  .files li {
    display: grid; grid-template-columns: auto 1fr auto; gap: 2px 12px; align-items: center;
    padding: 11px 14px; font-size: 13px; position: relative;
  }
  .files li + li { border-top: 1px solid var(--line); }
  .ext { grid-row: 1 / span 2; background: var(--ink); color: var(--bg); font: 500 10px var(--mono); padding: 3px 7px; border-radius: 6px; }
  .name { font: 12.5px var(--mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .fmt { color: var(--muted); font-size: 12px; grid-column: 2; }
  .state { grid-row: 1 / span 2; grid-column: 3; font: 500 12px var(--font); color: var(--ok); }
  .active .state { color: var(--muted); }
  .bar { position: absolute; left: 0; right: 0; bottom: 0; height: 2px; background: var(--card-2); }
  .bar span { display: block; height: 100%; width: 34%; background: var(--ink); animation: grow 6s ease-in-out infinite alternate; }
  @keyframes grow { to { width: 78%; } }
  @media (max-width: 560px) { .meta { display: none; } .body { padding: 16px; } }
</style>
