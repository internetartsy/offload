<script>
  import * as Dialog from "$lib/components/ui/dialog/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import { m } from "$lib/paraglide/messages.js";
  import { toast } from "svelte-sonner";
  import { api, copyText, inTauri } from "$lib/native.js";
  import Check from "@lucide/svelte/icons/check";
  import Copy from "@lucide/svelte/icons/copy";
  import FileArchive from "@lucide/svelte/icons/file-archive";
  import FeedbackForm from "./FeedbackForm.svelte";

  /**
   * The toolbar, footer and command palette open this: the same Send form as in
   * Settings, plus a copy of the details and a support file for when sending
   * isn't possible.
   */
  let { onClose, version = "", capabilities = null } = $props();

  let open = $state(true);
  let message = $state("");
  let copied = $state(false);

  function getDiagnostics() {
    const os = capabilities?.platform || (typeof navigator !== "undefined" ? navigator.platform : "unknown");
    const bt = capabilities?.bluetooth_permission || "unknown";
    return `### Environment
- **App Version:** Offload v${version}
- **Platform:** ${os}
- **Bluetooth Status:** ${bt}
- **Timestamp:** ${new Date().toISOString()}

### Feedback
${message.trim() || "(No additional details provided)"}
`;
  }

  async function copyDiagnostics() {
    try {
      await copyText(getDiagnostics());
      copied = true;
      toast.success("Feedback & diagnostics copied to clipboard!");
      setTimeout(() => (copied = false), 2500);
    } catch {
      toast.error("Could not copy to clipboard");
    }
  }

  let saving = $state(false);
  async function saveBundle() {
    saving = true;
    try {
      const path = await api.saveSupportBundle();
      if (path) toast.success(m.support_file_saved());
    } catch (e) {
      toast.error(e?.message ?? m.support_file_failed());
    } finally {
      saving = false;
    }
  }
</script>

<Dialog.Root bind:open onOpenChange={(value) => !value && onClose()}>
  <Dialog.Content class="gap-0 overflow-hidden rounded-2xl p-0 sm:max-w-lg">
    <Dialog.Header class="px-5 pb-3 pt-5 text-left">
      <Dialog.Title class="text-[17px] font-semibold tracking-tight">Send feedback</Dialog.Title>
      <Dialog.Description class="text-[13px]">
        Something didn't work, or could be better? It goes straight to the person who makes Offload.
      </Dialog.Description>
    </Dialog.Header>
    <!-- The preview can carry a long log, so the body scrolls rather than outgrowing the window. -->
    <div class="max-h-[min(70vh,560px)] space-y-4 overflow-y-auto px-5 pb-5">
      <FeedbackForm bind:message onSent={onClose} />

      {#if inTauri}
        <div class="flex items-start gap-3 rounded-xl border p-3 text-[11.5px] text-muted-foreground">
          <p class="flex-1">
            <span class="block font-medium text-foreground">{m.support_file_title()}</span>
            {m.support_file_body()}
          </p>
          <Button size="sm" variant="outline" onclick={saveBundle} disabled={saving} class="shrink-0 gap-1.5 text-[12px]">
            <FileArchive class="size-3.5" /> {m.support_file_save()}
          </Button>
        </div>
      {/if}

      <Button size="sm" variant="outline" onclick={copyDiagnostics} class="gap-1.5 text-[12px]">
        {#if copied}
          <Check class="size-3.5 text-emerald-500" /> Copied
        {:else}
          <Copy class="size-3.5" /> Copy details
        {/if}
      </Button>
    </div>
  </Dialog.Content>
</Dialog.Root>
