<script>
  import Images from "@lucide/svelte/icons/images";
  import { Button } from "$lib/components/ui/button/index.js";
  import { api } from "$lib/native.js";

  /**
   * Find look-alike photos in the save folder (a burst, or one shot copied
   * from two cards), so the person can pick the keeper. Only lists them, with
   * a way to show each in the file manager; it never deletes or moves one.
   */
  let { disabled = false } = $props();

  let looking = $state(false);
  let result = $state(null);
  let problem = $state("");

  async function look() {
    looking = true;
    problem = "";
    try {
      result = await api.findSimilarPhotos(null);
    } catch (e) {
      problem = e.message;
    } finally {
      looking = false;
    }
  }

  const name = (path) => path.split(/[\\/]/).pop();
</script>

<div class="grid gap-2">
  <div>
    <Button size="sm" variant="outline" onclick={look} disabled={disabled || looking}>
      <Images />{looking ? "Looking…" : "Find look-alike photos"}
    </Button>
  </div>
  {#if problem}
    <p class="text-[12.5px] text-destructive" role="alert">{problem}</p>
  {:else if result}
    <p class="text-[12.5px] text-muted-foreground tabular-nums">
      {result.groups.length === 0
        ? `No look-alikes among ${result.compared} photos.`
        : `${result.groups.length} ${result.groups.length === 1 ? "set" : "sets"} of look-alikes among ${result.compared} photos. Nothing is deleted; show one to pick the keeper.`}
    </p>
    {#if result.groups.length}
      <ul class="grid gap-1" aria-label="Look-alike photos">
        {#each result.groups.slice(0, 50) as group, i (group[0])}
          <li class="rounded-lg bg-card px-3 py-2">
            <div class="text-[12px] text-muted-foreground">Set {i + 1} · {group.length} photos</div>
            <div class="mt-1 flex flex-wrap gap-1">
              {#each group as path (path)}
                <button class="rounded-md bg-muted px-2 py-0.5 font-mono text-[12px] hover:bg-muted/70" title={path} onclick={() => api.reveal(path).catch((e) => (problem = e.message))}>{name(path)}</button>
              {/each}
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>
