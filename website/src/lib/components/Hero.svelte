<script>
  import Button from "./Button.svelte";
  import TransferMock from "./TransferMock.svelte";
  import { hero, proof } from "../content.js";
</script>

<section class="hero" id="top">
  <div class="wrap inner">
    <span class="tag"><span class="dot"></span>{hero.tag}</span>
    <h1>{hero.lead}<br /><span class="end">{hero.leadEnd}</span></h1>
    <p class="sub">{hero.sub}</p>
    <div class="cta">
      <Button href="#download">Download</Button>
      <span class="aside">No camera handy? <a href="#how">See how it works</a></span>
    </div>
    <ul class="proof" aria-label="Measured on a live camera">
      {#each proof as p}
        <li><strong>{p.value}</strong><span>{p.label}</span></li>
      {/each}
    </ul>
    <div class="shot"><TransferMock /></div>
  </div>
</section>

<style>
  .hero {
    padding-block: 140px 80px;
    background: linear-gradient(180deg, var(--sky-1) 0%, var(--sky-2) 38%, var(--sky-3) 72%, var(--bg) 100%);
    text-align: center; overflow: hidden;
  }
  .inner { display: grid; justify-items: center; gap: 20px; }
  .tag {
    display: inline-flex; align-items: center; gap: 8px; font: 500 13px var(--font);
    background: color-mix(in srgb, var(--bg) 70%, transparent); color: var(--text);
    padding: 6px 14px; border-radius: 999px;
  }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--rec); }
  h1 { font-size: clamp(38px, 6.2vw, 68px); font-weight: 700; color: var(--hero-ink); text-shadow: 0 2px 30px rgb(120 20 10 / 0.2); }
  h1 { max-width: 21ch; font-size: clamp(34px, 5.4vw, 60px); }
  .end { opacity: 0.82; }
  .sub { color: var(--hero-sub); font-size: 18px; max-width: 56ch; }
  .proof {
    list-style: none; margin: 28px 0 0; padding: 0; width: 100%; max-width: 860px;
    display: grid; grid-template-columns: repeat(4, 1fr); gap: 10px;
  }
  .proof li {
    display: grid; gap: 4px; text-align: left; padding: 14px 16px; border-radius: 16px;
    background: color-mix(in srgb, var(--bg) 78%, transparent);
  }
  .proof strong { font-size: 22px; font-weight: 700; color: var(--text); }
  .proof span { font-size: 13px; line-height: 1.35; color: var(--muted); }
  @media (max-width: 760px) { .proof { grid-template-columns: 1fr 1fr; } }
  .cta { display: grid; justify-items: center; gap: 0; margin-top: 8px; }
  .aside {
    font-size: 13.5px; color: var(--muted); background: color-mix(in srgb, var(--bg) 85%, transparent);
    padding: 16px 18px 9px; margin-top: -8px; border-radius: 16px; z-index: 0;
  }
  .aside a { color: var(--text); font-weight: 600; }
  .shot { width: 100%; margin-top: 44px; }
  .cta > :global(.btn) { position: relative; z-index: 1; }
</style>
