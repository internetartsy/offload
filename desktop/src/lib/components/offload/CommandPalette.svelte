<script>
  import { Command } from "bits-ui";
  import Search from "@lucide/svelte/icons/search";
  import * as Dialog from "$lib/components/ui/dialog/index.js";
  import { commands, GROUPS } from "$lib/commands.js";

  /**
   * ⌘K / Ctrl+K: one search box for every action and Settings group.
   * `onRun(id)` gets the picked command's id; App.svelte does the rest.
   */
  let { busy = false, onRun, onClose } = $props();

  let open = $state(true);
  const list = $derived(commands({ busy }));

  function run(id) {
    open = false;
    onClose();
    onRun(id);
  }
</script>

<Dialog.Root bind:open onOpenChange={(o) => !o && onClose()}>
  <Dialog.Content class="overflow-hidden p-0 sm:max-w-[480px]" showCloseButton={false}>
    <Dialog.Title class="sr-only">Search Offload</Dialog.Title>
    <Dialog.Description class="sr-only">Type to find an action or a Settings group, then press Return.</Dialog.Description>
    <Command.Root class="flex flex-col" loop>
      <div class="flex items-center gap-2 border-b px-3">
        <Search class="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
        <Command.Input class="h-11 w-full bg-transparent text-[14px] outline-none placeholder:text-muted-foreground" placeholder="Search actions and settings…" aria-label="Search actions and settings" />
      </div>
      <Command.List class="max-h-[320px] overflow-y-auto p-1.5">
        <Command.Viewport>
          <Command.Empty class="px-3 py-6 text-center text-[13px] text-muted-foreground">Nothing matches that.</Command.Empty>
          {#each GROUPS as group (group)}
            <Command.Group value={group}>
              <Command.GroupHeading class="px-2 pb-1 pt-2 text-[11.5px] font-medium text-muted-foreground">{group}</Command.GroupHeading>
              <Command.GroupItems>
                {#each list.filter((c) => c.group === group) as c (c.id)}
                  <Command.Item value={c.id} keywords={[c.label, ...c.keywords]} onSelect={() => run(c.id)} class="flex cursor-default items-center rounded-md px-2 py-1.5 text-[13.5px] outline-none data-selected:bg-muted">
                    {c.label}
                  </Command.Item>
                {/each}
              </Command.GroupItems>
            </Command.Group>
          {/each}
        </Command.Viewport>
      </Command.List>
    </Command.Root>
  </Dialog.Content>
</Dialog.Root>
