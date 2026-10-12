<script>
  /** One app's setup steps for one system, with copyable commands. */
  import CommandBlock from "./CommandBlock.svelte";
  let { guide } = $props();
</script>

<div class="guide">
  <h3>{guide.title}</h3>
  <ol>
    {#each guide.steps as step}
      <li>
        <p>{step.text}</p>
        {#if step.cmd}<CommandBlock cmd={step.cmd} />{/if}
      </li>
    {/each}
  </ol>
</div>

<style>
  .guide { background: var(--card); border-radius: var(--radius); padding: 26px; display: grid; gap: 16px; align-content: start; min-width: 0; }
  h3 { font-size: 20px; font-weight: 600; }
  ol { margin: 0; padding-left: 22px; display: grid; gap: 16px; min-width: 0; }
  li { min-width: 0; }
  li::marker { font-weight: 600; color: var(--muted); }
  p { font-size: 15px; }
</style>
