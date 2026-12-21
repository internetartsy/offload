<script>
  import * as Dialog from "$lib/components/ui/dialog/index.js";

  /**
   * "Open-source licences": the notices for every library Offload ships.
   * Both lists are plain text written at build time: rust.txt by
   * scripts/licenses.sh (cargo-about), web.txt by `npm run build`
   * (rollup-plugin-license).
   */
  let { onClose } = $props();

  let open = $state(true);
  const LISTS = [
    { id: "rust", label: "Copy engine", file: "/licenses/rust.txt" },
    { id: "web", label: "Screens", file: "/licenses/web.txt" },
  ];
  let which = $state("rust");
  let texts = $state({});

  async function load(list) {
    if (texts[list.id] !== undefined) return;
    try {
      const res = await fetch(list.file);
      texts[list.id] = res.ok ? await res.text() : null;
    } catch {
      texts[list.id] = null;
    }
  }

  $effect(() => {
    load(LISTS.find((l) => l.id === which));
  });
</script>

<Dialog.Root bind:open onOpenChange={(o) => !o && onClose()}>
  <Dialog.Content class="flex max-h-[85vh] flex-col gap-3 p-4 sm:max-w-[720px]">
    <Dialog.Header>
      <Dialog.Title class="text-dialog font-semibold tracking-tight">Open-source licences</Dialog.Title>
      <Dialog.Description class="text-[12.5px] text-muted-foreground">
        Offload is built on open-source software. These are the libraries it ships and their licences.
      </Dialog.Description>
    </Dialog.Header>
    <div class="flex gap-1.5" role="tablist" aria-label="Which part of Offload">
      {#each LISTS as l (l.id)}
        <button
          role="tab"
          aria-selected={which === l.id}
          class="rounded-full border px-3 py-1 text-help font-medium transition-colors {which === l.id ? 'bg-foreground text-background' : 'bg-card text-muted-foreground hover:text-foreground'}"
          onclick={() => (which = l.id)}
        >{l.label}</button>
      {/each}
    </div>
    <div class="min-h-0 flex-1 overflow-auto rounded-xl border bg-muted/30 p-3" role="tabpanel">
      {#if texts[which] === undefined}
        <p class="text-[12.5px] text-muted-foreground" role="status">Loading…</p>
      {:else if texts[which] === null}
        <p class="text-[12.5px] text-muted-foreground">This list is written when Offload is built, so it isn't here in a development copy.</p>
      {:else}
        <pre class="whitespace-pre-wrap break-words font-mono text-[11px] leading-4">{texts[which]}</pre>
      {/if}
    </div>
  </Dialog.Content>
</Dialog.Root>
