<script>
  /**
   * "How it works" as one pinned scene: the section holds still while you
   * scroll through Pair → Join → Choose → Copy, and the app window plays each
   * step. Without motion it's a plain list beside the finished window.
   */
  import { onMount } from "svelte";
  import AppWindow from "./AppWindow.svelte";
  import { steps } from "../content.js";
  import { ScrollTrigger, reduced } from "../motion.js";

  let section, pin;
  let scene = $state(3);
  let p = $state(1);
  let progress = $state(1);

  onMount(() => {
    if (reduced()) return;
    scene = 0; p = 0; progress = 0;
    const st = ScrollTrigger.create({
      trigger: section,
      start: "top top",
      end: () => "+=" + window.innerHeight * 3.2,
      pin,
      scrub: true,
      onUpdate: (self) => {
        progress = self.progress;
        const x = Math.min(self.progress * steps.length, steps.length - 0.0001);
        scene = Math.floor(x);
        // Hold each step's end state for the last fifth of its stretch.
        p = Math.min(1, (x - scene) / 0.8);
      },
    });
    return () => st.kill();
  });
</script>

<section class="story" id="how" bind:this={section}>
  <div class="pin" bind:this={pin}>
    <div class="wrap grid">
      <div class="copy">
        <span class="eyebrow">When you click Connect</span>
        <h2 class="h2">Four steps.<br />About half a minute.</h2>
        <ol>
          {#each steps as s, i}
            <li class:on={i === scene} class:past={i < scene}>
              <span class="n">{i < scene ? "✓" : i + 1}</span>
              <div>
                <h3>{s.title}</h3>
                <p>{s.text}</p>
              </div>
            </li>
          {/each}
        </ol>
        <div class="track" aria-hidden="true"><span style="transform:scaleX({progress})"></span></div>
      </div>
      <div class="device"><AppWindow {scene} {p} /></div>
    </div>
  </div>
</section>

<style>
  .story { background: var(--bg); }
  .pin { min-height: 100svh; display: grid; align-items: center; padding-block: 80px 40px; }
  .grid { display: grid; grid-template-columns: 0.85fr 1.15fr; gap: 56px; align-items: center; width: 100%; }
  .grid > * { min-width: 0; }
  .copy { display: grid; gap: 18px; }
  ol { list-style: none; margin: 14px 0 0; padding: 0; display: grid; gap: 4px; }
  li {
    display: grid; grid-template-columns: 32px 1fr; gap: 14px; padding: 12px 14px; border-radius: 16px;
    opacity: 0.38; transition: opacity 0.4s, background 0.4s;
  }
  li.past { opacity: 0.6; }
  li.on { opacity: 1; background: var(--card); }
  .n { width: 30px; height: 30px; border-radius: 50%; display: grid; place-items: center; background: var(--card-2); font: 600 13px var(--font); transition: background 0.4s, color 0.4s; }
  li.on .n { background: var(--rec); color: #fff; }
  li.past .n { background: var(--ink); color: var(--bg); }
  h3 { font-size: 18px; font-weight: 600; }
  li p { color: var(--muted); font-size: 14.5px; line-height: 1.5; max-height: 0; overflow: hidden; transition: max-height 0.5s ease, margin 0.5s; }
  li.on p { max-height: 120px; margin-top: 4px; }
  .track { height: 3px; background: var(--card-2); border-radius: 3px; overflow: hidden; margin-top: 6px; }
  .track span { display: block; height: 100%; background: var(--rec); transform-origin: left; }
  .device { filter: drop-shadow(0 30px 50px rgb(0 0 0 / 0.12)); }

  @media (max-width: 860px) {
    .pin { padding-block: 72px 20px; align-items: start; }
    .grid { grid-template-columns: 1fr; gap: 20px; }
    .h2 { font-size: 28px; }
    .copy .eyebrow { display: none; }
    ol { margin: 0; }
    li { padding: 8px 10px; }
    li:not(.on) { display: none; }
  }
  @media (prefers-reduced-motion: reduce) {
    li { opacity: 1; }
    li p { max-height: none; margin-top: 4px; }
    li:not(.on) { display: grid; }
  }
</style>
