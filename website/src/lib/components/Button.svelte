<script>
  /** A pill link. `variant` is "primary" (ink) or "ghost". */
  let { href = "#", variant = "primary", children } = $props();
</script>

<a {href} class="btn {variant}">{@render children()}</a>

<style>
  .btn {
    display: inline-flex; align-items: center; gap: 8px;
    padding: 14px 24px; border-radius: 999px;
    font: 600 15px var(--font); text-decoration: none;
    transition: transform 0.15s ease, box-shadow 0.15s ease;
  }
  .primary {
    background: var(--ink); color: var(--bg);
    box-shadow: 0 10px 24px -8px var(--glow), 0 2px 4px rgb(0 0 0 / 0.12);
  }
  .primary:hover { transform: translateY(-1px); box-shadow: 0 14px 30px -8px var(--glow), 0 2px 4px rgb(0 0 0 / 0.12); }
  .ghost { background: var(--bg); color: var(--text); border: 1px solid var(--line); }
  .ghost:hover { border-color: var(--faint); }
</style>
