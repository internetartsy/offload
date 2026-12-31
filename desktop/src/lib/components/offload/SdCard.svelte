<script>
  /**
   * An SD card. Lucide has no memory-card icon — `memory-stick` is a stick of
   * computer RAM, which is the wrong object on a screen about camera cards —
   * so this is drawn to match Lucide's grid: 24×24, 2px round strokes,
   * currentColor, sized by the caller's `class`.
   */
  let { class: className = "size-6" } = $props();
</script>

<svg
  xmlns="http://www.w3.org/2000/svg"
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
  class={className}
  aria-hidden="true"
>
  <!-- The body, with the cut corner a card is recognised by. -->
  <path d="M18 4a2 2 0 0 0-2-2h-5.5L6 6.5V20a2 2 0 0 0 2 2h8a2 2 0 0 0 2-2z" />
  <!-- The contacts along the top. -->
  <path d="M10 8.5v2M13 8.5v2M16 8.5v2" />
</svg>
