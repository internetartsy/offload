<script>
  import SectionHead from "./SectionHead.svelte";
  import { faq } from "../content.js";
  let open = $state(0);
</script>

<section class="section" id="faq">
  <div class="wrap narrow">
    <SectionHead eyebrow="Questions" title="In case you're wondering" center />
    <div class="list">
      {#each faq as item, i}
        <div class="item" class:open={open === i}>
          <h3>
            <button aria-expanded={open === i} aria-controls="faq-{i}" onclick={() => (open = open === i ? -1 : i)}>
              {item.q}<span class="plus" aria-hidden="true"></span>
            </button>
          </h3>
          <div id="faq-{i}" class="answer" hidden={open !== i}><p>{item.a}</p></div>
        </div>
      {/each}
    </div>
  </div>
</section>

<style>
  .narrow { max-width: 760px; }
  .list { display: grid; gap: 10px; }
  .item { background: var(--card); box-shadow: var(--card-shadow); border-radius: 18px; }
  h3 { font-size: 17px; font-weight: 600; }
  button {
    width: 100%; display: flex; justify-content: space-between; align-items: center; gap: 16px;
    background: none; border: 0; color: var(--text); font: inherit; text-align: left; padding: 20px 22px; cursor: pointer;
  }
  .plus { width: 14px; height: 14px; position: relative; flex: none; }
  .plus::before, .plus::after { content: ""; position: absolute; left: 0; top: 6px; width: 14px; height: 2px; background: var(--muted); border-radius: 2px; transition: transform 0.2s; }
  .plus::after { transform: rotate(90deg); }
  .open .plus::after { transform: rotate(0deg); }
  .answer { padding: 0 22px 20px; color: var(--muted); }
</style>
