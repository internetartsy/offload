<script>
  import Button from "./Button.svelte";
  import { finalCta } from "../content.js";
</script>

<section class="final">
  <div class="wrap inner">
    <h2>{finalCta.title}</h2>
    <p>{finalCta.text}</p>
    <div class="row">
      <Button href="#connect">Set it up</Button>
      <Button href="#platforms" variant="ghost">Check your system</Button>
    </div>
  </div>
</section>

<style>
  .final { padding-block: 16px 64px; }
  .inner {
    display: grid; justify-items: center; text-align: center; gap: 16px;
    background: linear-gradient(180deg, var(--sky-3), var(--card)); box-shadow: var(--card-shadow);
    border-radius: 32px; padding-block: 64px;
  }
  h2 { font-size: clamp(30px, 4.6vw, 48px); font-weight: 600; }
  p { color: var(--muted); font-size: 17px; }
  .row { display: flex; flex-wrap: wrap; justify-content: center; gap: 12px; margin-top: 8px; }
</style>
