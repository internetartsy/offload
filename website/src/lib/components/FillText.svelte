<script>
  /**
   * A big paragraph whose words fill in from grey to ink as it scrolls past.
   * At rest (no JS, reduced motion, or before scrolling) every word is readable.
   */
  import { onMount } from "svelte";

  let { text } = $props();
  const words = $derived(text.split(" "));
  let el;
  let progress = $state(0);

  onMount(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      progress = 1;
      return;
    }
    let frame = 0;
    const update = () => {
      frame = 0;
      const r = el.getBoundingClientRect();
      const vh = window.innerHeight;
      // 0 when the paragraph's top enters the lower third, 1 when its bottom reaches mid-screen
      const start = vh * 0.85;
      const end = vh * 0.45 - r.height;
      progress = Math.min(1, Math.max(0, (start - r.top) / (start - end)));
    };
    const onScroll = () => { if (!frame) frame = requestAnimationFrame(update); };
    update();
    window.addEventListener("scroll", onScroll, { passive: true });
    window.addEventListener("resize", onScroll);
    return () => {
      window.removeEventListener("scroll", onScroll);
      window.removeEventListener("resize", onScroll);
    };
  });
</script>

<p bind:this={el} class="fill">
  {#each words as word, i}
    <span class:on={i < progress * words.length}>{word}</span>{" "}
  {/each}
</p>

<style>
  .fill {
    font-size: clamp(26px, 3.6vw, 42px); font-weight: 600; line-height: 1.28;
    letter-spacing: -0.02em; max-width: 30ch; text-wrap: pretty;
  }
  span { color: var(--faint); transition: color 0.25s ease; }
  span.on { color: var(--text); }
</style>
