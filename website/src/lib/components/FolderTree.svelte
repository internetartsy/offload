<script>
  import SectionHead from "./SectionHead.svelte";
  import { tree } from "../content.js";
</script>

<section class="section" id="files">
  <div class="wrap split">
    <div>
      <SectionHead
        eyebrow="Where footage goes"
        title="Already sorted when you open the folder"
        lead="Offload asks where to save before each transfer. With sorting on, every clip goes into a folder named for how it was shot, created the first time it's needed."
      />
    </div>
    <div class="tree" role="tree" aria-label="Example save folder">
      {#each tree as node}
        <div class="node" class:file={node.file} style="--d: {node.depth}" role="treeitem" aria-level={node.depth + 1} aria-selected="false">
          <span class="icon" aria-hidden="true">{node.file ? "▢" : "▸"}</span>
          {#if node.dim}<span class="dim">{node.dim}</span>{/if}{node.name}
        </div>
      {/each}
    </div>
  </div>
</section>

<style>
  .split { display: grid; grid-template-columns: 1fr 1fr; gap: 40px; align-items: center; }
  .split > * { min-width: 0; }
  .tree { background: var(--card); border-radius: var(--radius); padding: 22px 24px; font: 13px/2 var(--mono); overflow-x: auto; }
  .node { padding-left: calc(var(--d) * 22px); white-space: nowrap; }
  .file { color: var(--muted); }
  .icon { display: inline-block; width: 18px; color: var(--faint); }
  .dim { color: var(--faint); }
  @media (max-width: 860px) { .split { grid-template-columns: 1fr; gap: 0; } }
</style>
