<script>
  /** A one-line shell command with a Copy button that falls back to selecting it. */
  let { cmd } = $props();
  let label = $state("Copy");
  let pre;

  async function copy() {
    try {
      await navigator.clipboard.writeText(cmd);
      label = "Copied";
    } catch {
      const range = document.createRange();
      range.selectNodeContents(pre);
      const sel = window.getSelection();
      sel.removeAllRanges();
      sel.addRange(range);
      label = "Selected";
    }
    setTimeout(() => (label = "Copy"), 1500);
  }
</script>

<div class="cmd">
  <pre bind:this={pre}>{cmd}</pre>
  <button type="button" onclick={copy}>{label}</button>
</div>

<style>
  .cmd {
    display: flex; margin-top: 10px; border-radius: 12px; overflow: hidden; min-width: 0; max-width: 100%;
    background: var(--bg); border: 1px solid var(--line);
  }
  pre {
    margin: 0; padding: 10px 14px; flex: 1; min-width: 0; overflow-x: auto;
    font: 12.5px/1.55 var(--mono); color: var(--text);
  }
  button {
    border: 0; border-left: 1px solid var(--line); background: transparent;
    color: var(--muted); font: 500 12px var(--font); padding: 0 14px; cursor: pointer;
  }
  button:hover { color: var(--text); }
</style>
