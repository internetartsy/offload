<script>
  import Button from "./Button.svelte";
  import TransferMock from "./TransferMock.svelte";
</script>

<section class="hero" id="top">
  <div class="wrap inner">
    <span class="tag"><span class="dot"></span>For DJI Osmo cameras · Mac, Windows, Ubuntu</span>
    <h1>Your clips, off the camera.<br />No cable, no cloud.</h1>
    <p class="sub">Offload pairs with your Osmo, joins its Wi-Fi and copies new footage straight to your computer, sorted the moment it lands.</p>
    <div class="cta">
      <Button href="#connect">Set up in 2 minutes</Button>
      <span class="aside">No camera handy? <a href="#how">See how it works</a></span>
    </div>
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
  h1 { font-size: clamp(38px, 6.2vw, 68px); font-weight: 700; color: var(--hero-ink); text-shadow: 0 2px 30px rgb(0 60 120 / 0.18); }
  .sub { color: var(--hero-sub); font-size: 18px; max-width: 50ch; }
  .cta { display: grid; justify-items: center; gap: 0; margin-top: 8px; }
  .aside {
    font-size: 13.5px; color: var(--muted); background: color-mix(in srgb, var(--bg) 85%, transparent);
    padding: 16px 18px 9px; margin-top: -8px; border-radius: 16px; z-index: 0;
  }
  .aside a { color: var(--text); font-weight: 600; }
  .shot { width: 100%; margin-top: 44px; }
  .cta > :global(.btn) { position: relative; z-index: 1; }
</style>
