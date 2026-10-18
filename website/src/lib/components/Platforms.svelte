<script>
  import SectionHead from "./SectionHead.svelte";
  import { platforms } from "../content.js";
</script>

<section class="section" id="platforms">
  <div class="wrap">
    <SectionHead
      eyebrow="Windows · Mac · Ubuntu"
      title="Runs on the computer you already have"
      lead="Both computer apps are the same code on all three systems. What changes is how much the system lets Offload do for you."
    />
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
    <p class="note">{platforms.note}</p>
  </div>
</section>

<style>
  .table-wrap { overflow-x: auto; background: var(--card); box-shadow: var(--card-shadow); border-radius: var(--radius); }
  table { border-collapse: collapse; width: 100%; min-width: 700px; }
  th, td { text-align: left; vertical-align: top; padding: 18px 20px; }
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
</style>
