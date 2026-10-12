<script>
  /** Small line drawings for the feature cards. Colours come from theme tokens. */
  let { kind } = $props();
</script>

<svg viewBox="0 0 160 96" role="img" aria-hidden="true">
  {#if kind === "folders"}
    <rect x="28" y="26" width="104" height="52" rx="10" class="fill" />
    <path d="M28 36a10 10 0 0 1 10-10h22l8 8h54a10 10 0 0 1 10 10" class="stroke" />
    <rect x="44" y="48" width="56" height="6" rx="3" class="ink" />
    <rect x="44" y="60" width="36" height="6" rx="3" class="soft" />
    <circle cx="116" cy="51" r="7" class="ink" />
    <path d="M112.5 51l2.5 2.5 4.5-5" class="check" />
  {:else if kind === "sort"}
    <rect x="18" y="20" width="56" height="22" rx="7" class="fill" />
    <rect x="18" y="54" width="56" height="22" rx="7" class="fill" />
    <text x="26" y="35" class="label">4K 60</text>
    <text x="26" y="69" class="label">1080p 30</text>
    <path d="M92 31h18m-18 34h18" class="stroke" />
    <rect x="114" y="22" width="26" height="18" rx="4" class="ink" />
    <rect x="114" y="56" width="26" height="18" rx="4" class="soft" />
  {:else if kind === "check"}
    <rect x="30" y="18" width="100" height="60" rx="12" class="fill" />
    {#each [0, 1, 2] as i}
      <rect x="44" y={30 + i * 14} width="56" height="6" rx="3" class="soft" />
      <circle cx="112" cy={33 + i * 14} r="5" class="ok" />
    {/each}
  {:else if kind === "resume"}
    <rect x="22" y="40" width="116" height="14" rx="7" class="fill" />
    <rect x="22" y="40" width="58" height="14" rx="7" class="ink" />
    <path d="M80 30v34" class="dash" />
    <text x="62" y="80" class="label">58 MB</text>
    <path d="M96 28c10-10 26-6 30 6" class="stroke" />
    <path d="M126 34l2-8-8 2" class="stroke" />
  {:else if kind === "disk"}
    <circle cx="80" cy="48" r="30" class="fill" />
    <path d="M80 18a30 30 0 0 1 26 45" class="arc" />
    <text x="62" y="53" class="label">1 GB</text>
  {:else}
    <rect x="26" y="20" width="108" height="58" rx="10" class="fill" />
    <rect x="26" y="20" width="108" height="14" rx="10" class="soft" />
    <rect x="40" y="46" width="40" height="22" rx="5" class="ink" />
    <path d="M96 66l14-14m0 0h-10m10 0v10" class="stroke" />
  {/if}
</svg>

<style>
  svg { width: 100%; height: auto; display: block; }
  .fill { fill: var(--bg); }
  .soft { fill: var(--card-2); }
  .ink { fill: var(--ink); }
  .ok { fill: var(--ok); }
  .stroke { fill: none; stroke: var(--ink); stroke-width: 2.5; stroke-linecap: round; stroke-linejoin: round; }
  .check { fill: none; stroke: var(--bg); stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .dash { fill: none; stroke: var(--rec); stroke-width: 2; stroke-dasharray: 4 4; }
  .arc { fill: none; stroke: var(--rec); stroke-width: 6; stroke-linecap: round; }
  .label { font: 600 11px var(--mono); fill: var(--text); }
</style>
