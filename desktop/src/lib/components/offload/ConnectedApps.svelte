<script>
  import { toast } from "svelte-sonner";
  import Clapperboard from "@lucide/svelte/icons/clapperboard";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { api, inTauri } from "$lib/native.js";
  import { os } from "$lib/platform.js";
  import SectionHead from "./SectionHead.svelte";

  /**
   * Settings → Connected apps. Final Cut Pro and DaVinci Resolve get an
   * FCPXML of the save folder's clips, and Premiere Pro a Final Cut Pro 7 XML
   * (the engine writes it beside them and never overwrites one). CapCut and
   * Edits have no import format to write, so they get the folder shown in the
   * file manager.
   */
  let { disabled = false } = $props();
  let working = $state("");

  const APPS = [
    { id: "final_cut", name: "Final Cut Pro", how: "import", note: "Opens a new event with the clips.", mac: true },
    { id: "premiere", name: "Premiere Pro", how: "import", note: "Opens the clips in Premiere.", only: ["macos", "windows"] },
    { id: "davinci", name: "DaVinci Resolve", how: "import", note: "In Resolve: File → Import → Timeline, then pick the file." },
    { id: "capcut", name: "CapCut", how: "folder", note: "Shows the save folder so you can drag the clips in." },
    { id: "edits", name: "Edits", how: "folder", note: "Shows the save folder so you can drag the clips in." },
  ];
  const shown = $derived(APPS.filter((a) => (!a.mac || os === "macos") && (!a.only || a.only.includes(os))));

  async function send(app) {
    working = app.id;
    try {
      if (app.how === "folder") {
        await api.reveal();
        return;
      }
      const r = await api.exportToEditor(null, app.id);
      const skipped = r.skipped ? ` ${r.skipped} without a length were left out.` : "";
      if (!r.clips) toast.info(`No clips in the save folder yet.${skipped}`);
      else if (r.opened) toast.success(`Sent ${r.clips} clips to ${app.name}.${skipped}`);
      else toast.success(`Saved a file with ${r.clips} clips for ${app.name}.${skipped}`, { action: { label: "Show", onClick: () => api.reveal(r.path) } });
    } catch (e) {
      toast.error(e.message);
    } finally {
      working = "";
    }
  }
</script>

<section class="rounded-2xl border bg-card p-5 shadow-sm">
  <SectionHead icon={Clapperboard} title="Editing apps">Send the save folder's clips to the app you edit in. Your clips stay where they are.</SectionHead>
  <ul class="mt-3 grid gap-1">
    {#each shown as app (app.id)}
      <li class="flex items-center justify-between gap-4 rounded-xl px-3 py-2.5">
        <div class="min-w-0">
          <div class="flex items-center gap-2 text-[14px] font-medium">
            {app.name}
            <Badge variant={app.how === "import" ? "info" : "muted"}>{app.how === "import" ? "Direct import" : "Open folder"}</Badge>
          </div>
          <div class="text-[12.5px] text-muted-foreground">{app.note}</div>
        </div>
        <Button size="sm" variant="outline" disabled={!inTauri || disabled || working !== ""} onclick={() => send(app)}>
          {#if app.how === "folder"}<FolderOpen class="mr-1.5 size-3.5" />Open folder{:else}{working === app.id ? "Sending…" : "Send"}{/if}
        </Button>
      </li>
    {/each}
  </ul>
</section>
