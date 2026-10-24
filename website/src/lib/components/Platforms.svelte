<script>
  import SectionHead from "./SectionHead.svelte";
  import { platforms } from "../content.js";
</script>

<section class="section" id="platforms">
  <div class="wrap">
    <SectionHead
      eyebrow="Mac · iPad · Android · Windows · Ubuntu"
      title="Runs on what you already have"
      lead="The same app on Mac, iPad and Android tablets today, with Windows and Ubuntu on the way."
    />
    <div class="table-outer">
      <div class="table-wrap">
      <table>
        <thead>
          <tr>
            <th scope="col"><span class="sr">App</span></th>
            {#each platforms.columns as col}<th scope="col">{col}</th>{/each}
          </tr>
        </thead>
        <tbody>
          {#each platforms.rows as row}
            <tr>
              <th scope="row">{row.label}<small>{row.sub}</small></th>
              {#each row.cells as cell}
                <td>
                  {#if cell.status === "yes"}<span class="pill yes">Supported</span>{/if}
                  {#if cell.status === "part"}<span class="pill part">Runs, untested</span>{/if}
                  {#if cell.status === "soon"}<span class="pill soon">Coming soon</span>{/if}
                  <p>{cell.text}</p>
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
      </div>
    </div>
    <p class="hint" aria-hidden="true">Swipe the table sideways for the rest</p>
    <p class="note">{platforms.note}</p>
  </div>
</section>

<style>
  /* The outer box holds the fade; the inner one does the scrolling, so the
     fade stays pinned to the right edge instead of scrolling away with it. */
  .table-outer { position: relative; border-radius: var(--radius); }
  .table-wrap { overflow-x: auto; background: var(--card); box-shadow: var(--card-shadow); border-radius: var(--radius); }
  table { border-collapse: collapse; width: 100%; min-width: 900px; }
  th, td { text-align: left; vertical-align: top; padding: 18px 20px; }
  .hint { display: none; }
  tbody tr + tr > * { border-top: 1px solid var(--line); }
  thead th { font: 600 15px var(--font); padding-top: 22px; }
  tbody th { font-weight: 600; width: 22%; }
  small { display: block; color: var(--muted); font-weight: 400; font-size: 13px; }
  td p { color: var(--muted); font-size: 14px; margin-top: 8px; }
  .pill { display: inline-flex; align-items: center; gap: 7px; font: 600 12.5px var(--font); background: var(--chip); padding: 4px 10px; border-radius: 999px; }
  .pill::before { content: ""; width: 8px; height: 8px; border-radius: 50%; }
  .yes::before { background: var(--ok); }
  .part::before { border: 1.5px solid var(--muted); }
  .soon::before { background: var(--rec); }
  .note { color: var(--muted); font-size: 14px; margin-top: 16px; max-width: 75ch; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }

  /* Tablets: tighten the table so more of it fits, and say plainly that the
     rest is a swipe away rather than leaving the last column cut off. */
  @media (max-width: 1020px) {
    table { min-width: 760px; }
    th, td { padding: 14px 14px; }
    thead th { font-size: 14px; }
    td p { font-size: 13.5px; }
    tbody th { width: 20%; }
    .table-outer::after {
      content: ""; position: absolute; inset-block: 0; right: 0; width: 56px; pointer-events: none;
      border-radius: 0 var(--radius) var(--radius) 0;
      background: linear-gradient(to right, transparent, var(--card) 86%);
    }
    .hint { display: block; color: var(--muted); font-size: 13px; margin-top: 10px; }
  }
</style>
