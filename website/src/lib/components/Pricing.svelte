<script>
  import SectionHead from "./SectionHead.svelte";
  import { pricing } from "../content.js";
  import { Check, Minus } from "@lucide/svelte";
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
                <span class="mark" aria-hidden="true">
                  {#if extra.off}
                    <Minus size={13} strokeWidth={2.5} />
                  {:else}
                    <Check size={13} strokeWidth={2.5} />
                  {/if}
                </span>
                {extra.text}{#if extra.off}<span class="sr"> (not included)</span>{/if}
                {#if extra.soon}<span class="soon">Soon</span>{/if}
              </li>
            {/each}
          </ul>
          <a class="cta" href="#download">{plan.cta}</a>
        </article>
      {/each}
    </div>
    <p class="includes-title">{pricing.includesTitle}</p>
    <ul class="includes">
      {#each pricing.includes as item}
        <li><Check size={14} strokeWidth={2.5} class="include-check" /> <span>{item}</span></li>
      {/each}
    </ul>
    {#if pricing.note}<p class="note">{pricing.note}</p>{/if}
  </div>
</section>

<style>
  .plans { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16px; align-items: stretch; }
  .plan { background: var(--card); box-shadow: var(--card-shadow); border-radius: var(--radius); padding: 28px 24px; display: grid; gap: 10px; align-content: start; border: 2px solid transparent; }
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
  .includes-title { text-align: center; font: 600 13px var(--font); color: var(--muted); margin-top: 28px; }
  .includes { list-style: none; padding: 0; margin: 10px auto 0; display: flex; flex-wrap: wrap; justify-content: center; gap: 8px 22px; color: var(--text); font-size: 14px; }
  .includes li { display: inline-flex; align-items: center; gap: 6px; }
  :global(.include-check) { color: var(--ok); flex: none; }
  .note { color: var(--muted); font-size: 13px; text-align: center; margin-top: 14px; }
  /* Tablets keep three plans side by side, a little tighter; phones stack them. */
  @media (max-width: 1000px) {
    .plans { gap: 12px; }
    .plan { padding: 24px 18px; }
    .amount { font-size: 38px; }
  }
  @media (max-width: 820px) {
    .plans { grid-template-columns: minmax(0, 1fr); max-width: 520px; margin-inline: auto; }
    .per { min-height: 0; }
    .plan { padding: 28px 24px; }
    .amount { font-size: 44px; }
  }
</style>
