<script>
  import MessageSquare from "@lucide/svelte/icons/message-square";
  import Bug from "@lucide/svelte/icons/bug";
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import Camera from "@lucide/svelte/icons/camera";
  import Copy from "@lucide/svelte/icons/copy";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import Check from "@lucide/svelte/icons/check";
  import * as Dialog from "$lib/components/ui/dialog/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import { m } from "$lib/paraglide/messages.js";
  import { toast } from "svelte-sonner";
  import { api, copyText, inTauri } from "$lib/native.js";
  import FileArchive from "@lucide/svelte/icons/file-archive";

  let { onClose, version = "", capabilities = null } = $props();

  // Where feedback goes. Both stay hidden until they're real: offload.app isn't
  // our domain, and internetartsy/offload is private, so its issue page is a 404
  // for everyone else. Set them (e.g. an @offload.live inbox, a public tracker)
  // to show the buttons. "Copy details" always works.
  const FEEDBACK_EMAIL = null;
  const ISSUES_URL = null; // e.g. "https://github.com/<owner>/<public-repo>/issues/new"

  let open = $state(true);
  let category = $state("idea"); // bug | camera | idea | general
  let message = $state("");
  let copied = $state(false);

  const CATEGORIES = [
    { id: "idea", label: "Idea / feature", icon: Sparkles },
    { id: "camera", label: "Camera support", icon: Camera },
    { id: "bug", label: "Bug report", icon: Bug },
    { id: "general", label: "Feedback", icon: MessageSquare },
  ];

  function getDiagnostics() {
    const os = capabilities?.platform || (typeof navigator !== "undefined" ? navigator.platform : "unknown");
    const bt = capabilities?.bluetooth_permission || "unknown";
    return `### Environment
- **App Version:** Offload v${version}
- **Platform:** ${os}
- **Bluetooth Status:** ${bt}
- **Timestamp:** ${new Date().toISOString()}

### Feedback (${category.toUpperCase()})
${message.trim() || "(No additional details provided)"}
`;
  }

  async function copyDiagnostics() {
    const text = getDiagnostics();
    try {
      await copyText(text);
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

  async function openGitHubIssue() {
    const titlePrefix = category === "bug" ? "[Bug]: " : category === "camera" ? "[Camera Request]: " : "[Feedback]: ";
    const summary = message.trim().slice(0, 60) || "User feedback";
    const title = encodeURIComponent(`${titlePrefix}${summary}`);
    const body = encodeURIComponent(getDiagnostics());
    const url = `${ISSUES_URL}?title=${title}&body=${body}`;

    try {
      if (inTauri) {
        const { openUrl } = await import("@tauri-apps/plugin-opener");
        await openUrl(url);
      } else {
        window.open(url, "_blank");
      }
      toast.success("Opened GitHub Issues in your browser");
      onClose();
    } catch {
      window.open(url, "_blank");
      onClose();
    }
  }

  async function sendEmail() {
    const subject = encodeURIComponent(`Offload v${version} Feedback [${category}]`);
    const body = encodeURIComponent(getDiagnostics());
    const mailto = `mailto:${FEEDBACK_EMAIL}?subject=${subject}&body=${body}`;
    if (typeof window !== "undefined") {
      window.location.href = mailto;
    }
  }
</script>

<Dialog.Root bind:open onOpenChange={(o) => !o && onClose()}>
  <Dialog.Content class="sm:max-w-[500px] p-0 overflow-hidden rounded-2xl gap-0 max-h-[85vh] flex flex-col bg-background border shadow-2xl">
    <Dialog.Header class="px-6 pt-5 pb-3 border-b bg-muted/30">
      <div class="flex items-center gap-2">
        <span class="grid size-6 place-items-center rounded-md bg-primary/10 text-primary">
          <MessageSquare class="size-3.5" />
        </span>
        <Dialog.Title class="text-dialog font-semibold tracking-tight">Send feedback</Dialog.Title>
      </div>
      <Dialog.Description class="text-[12.5px] text-muted-foreground">
        Tell us what you'd like improved, suggest camera models, or report an issue.
      </Dialog.Description>
    </Dialog.Header>

    <div class="px-6 py-4 space-y-4 overflow-y-auto flex-1">
      <div>
        <div class="text-[12px] font-medium uppercase tracking-wide text-muted-foreground mb-2">
          Feedback Type
        </div>
        <div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
          {#each CATEGORIES as cat (cat.id)}
            {@const Icon = cat.icon}
            <button
              type="button"
              class={[
                "flex flex-col items-center justify-center gap-1.5 rounded-xl border p-2.5 text-center transition-all",
                category === cat.id
                  ? "border-primary bg-primary/10 text-primary font-medium shadow-sm"
                  : "border-border hover:bg-muted/60 text-muted-foreground",
              ]}
              onclick={() => (category = cat.id)}
            >
              <Icon class="size-4" />
              <span class="text-[11.5px]">{cat.label}</span>
            </button>
          {/each}
        </div>
      </div>

      <div>
        <label for="feedback-message" class="text-[12px] font-medium uppercase tracking-wide text-muted-foreground mb-1.5 block">
          Details
        </label>
        <textarea
          id="feedback-message"
          bind:value={message}
          rows="4"
          placeholder={category === "bug"
            ? "Describe what happened, camera model, and what you expected…"
            : category === "camera"
              ? "Which camera model (e.g. Osmo Action 6, GoPro HERO13)? Has it worked with Offload?"
              : "Share your thoughts or feature recommendations…"}
          class="w-full resize-none rounded-xl border border-input bg-transparent px-3 py-2 text-[13px] shadow-sm placeholder:text-muted-foreground/60 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
        ></textarea>
      </div>

      <div class="rounded-xl border bg-muted/40 p-3 text-[11.5px] space-y-1 text-muted-foreground">
        <div class="font-medium text-foreground">Included with your message</div>
        <p>App version, system and Bluetooth permission. Nothing else: no file names, no footage.</p>
      </div>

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
    </div>

    <div class="px-6 py-3.5 border-t bg-muted/30 flex items-center justify-between gap-2">
      <Button size="sm" variant="outline" onclick={copyDiagnostics} class="gap-1.5 text-[12px]">
        {#if copied}
          <Check class="size-3.5 text-emerald-500" /> Copied
        {:else}
          <Copy class="size-3.5" /> Copy details
        {/if}
      </Button>

      <div class="flex items-center gap-2">
        {#if FEEDBACK_EMAIL}
          <Button size="sm" variant={ISSUES_URL ? "ghost" : "default"} onclick={sendEmail} class="text-[12px]">
            Email
          </Button>
        {/if}
        {#if ISSUES_URL}
          <Button size="sm" variant="default" onclick={openGitHubIssue} class="gap-1.5 text-[12px]">
            <ExternalLink class="size-3.5" /> Open issue
          </Button>
        {/if}
      </div>
    </div>
  </Dialog.Content>
</Dialog.Root>