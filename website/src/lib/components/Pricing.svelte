<script>
  import SectionHead from "./SectionHead.svelte";
  import { pricing } from "../content.js";
</script>

<section class="section" id="pricing">
  <div class="wrap">
    <SectionHead
      eyebrow="Pricing"
      title="Try it free for a month"
      lead="Copying is the same on every plan. Paid plans add cloud backup once a transfer is done."
      center
    />
    <div class="plans">
      {#each pricing.plans as plan}
        <article class="plan" class:best={plan.best}>
          <div class="top">
            <h3>{plan.name}</h3>
            {#if plan.best}<span class="tag">Best value</span>{/if}
          </div>
          <p class="price"><span class="amount">{plan.price}</span> <span class="period">{plan.period}</span></p>
          <p class="per">{plan.per}</p>
          <ul class="extras">
            {#each plan.extras as extra}
              <li class:off={extra.off}>
                <span class="mark" aria-hidden="true">{extra.off ? "–" : "+"}</span>
                {extra.text}{#if extra.off}<span class="sr"> (not included)</span>{/if}
                {#if extra.soon}<span class="soon">Soon</span>{/if}
              </li>
            {/each}
          </ul>
          <a class="cta" href="#download">{plan.cta}</a>
        </article>
      {/each}
    </div>
    <aside class="cloud">
      <span class="cloud-icon" aria-hidden="true">
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M7 18a4.5 4.5 0 0 1-.6-8.96A6 6 0 0 1 18 8.5a4 4 0 0 1-.5 9.5H7Z"/><path d="m9.5 13.5 2 2 3.5-4"/></svg>
      </span>
      <div>
        <h3>{pricing.cloud.title} <span class="soon">Soon</span></h3>
        <p>{pricing.cloud.text}</p>
      </div>
    </aside>
    <p class="includes-title">{pricing.includesTitle}</p>
    <ul class="includes">
      {#each pricing.includes as item}<li>{item}</li>{/each}
    </ul>
    <p class="note">{pricing.note}</p>
  </div>
</section>

<style>
  .plans { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16px; align-items: stretch; }
  .plan { background: var(--card); border-radius: var(--radius); padding: 28px 24px; display: grid; gap: 10px; align-content: start; border: 2px solid transparent; }
  .plan.best { border-color: var(--rec); background: var(--bg); box-shadow: 0 18px 50px -24px var(--glow); }
  .top { display: flex; justify-content: space-between; align-items: center; gap: 10px; min-height: 26px; }
  h3 { font-size: 18px; font-weight: 600; }
  .tag { font: 600 12px var(--font); padding: 4px 10px; border-radius: 999px; background: var(--rec); color: #fff; white-space: nowrap; }
  .price { display: flex; align-items: baseline; gap: 8px; flex-wrap: wrap; margin-top: 6px; }
  .amount { font: 700 44px/1 var(--font); letter-spacing: -0.02em; }
  .period { color: var(--muted); font-size: 15px; }
  .per { color: var(--muted); font-size: 14px; min-height: 2.6em; }
  .cta { display: inline-flex; justify-content: center; align-items: center; height: 46px; border-radius: 999px; font: 600 15px var(--font); text-decoration: none; background: var(--ink); color: var(--bg); margin-top: 8px; }
  .best .cta { background: var(--rec); color: #fff; }
  .cta:focus-visible { outline: 2px solid var(--rec); outline-offset: 3px; }
  .extras { list-style: none; padding: 0; margin: 2px 0 0; display: grid; gap: 6px; font-size: 14px; }
  .extras li { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .extras .off { color: var(--faint); }
  .mark { width: 16px; text-align: center; font-weight: 700; color: var(--ok); }
  .off .mark { color: var(--faint); }
  .soon { font: 600 11px var(--font); padding: 2px 8px; border-radius: 999px; background: var(--sky-3); color: var(--rec); vertical-align: middle; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
  .cloud { display: flex; gap: 16px; align-items: flex-start; background: var(--card); border-radius: var(--radius); padding: 22px 24px; margin-top: 16px; }
  .cloud-icon { flex: none; display: grid; place-items: center; width: 40px; height: 40px; border-radius: 12px; background: var(--bg); color: var(--rec); }
  .cloud h3 { font-size: 16px; font-weight: 600; display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .cloud p { color: var(--muted); font-size: 14px; margin-top: 4px; max-width: 70ch; }
  .includes-title { text-align: center; font: 600 13px var(--font); color: var(--muted); margin-top: 28px; }
  .includes { list-style: none; padding: 0; margin: 10px auto 0; display: flex; flex-wrap: wrap; justify-content: center; gap: 8px 22px; color: var(--text); font-size: 14px; }
  .includes li::before { content: "✓"; color: var(--ok); font-weight: 700; margin-right: 8px; }
  .note { color: var(--muted); font-size: 13px; text-align: center; margin-top: 14px; }
  @media (max-width: 900px) { .plans { grid-template-columns: minmax(0, 1fr); } .per { min-height: 0; } }
</style>
