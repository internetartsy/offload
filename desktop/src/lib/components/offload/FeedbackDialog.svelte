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
  import { toast } from "svelte-sonner";
  import { inTauri } from "$lib/native.js";

  let { onClose, version = "2.0.0", capabilities = null } = $props();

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
    { id: "idea", label: "Idea / Feature", icon: Sparkles },
    { id: "camera", label: "Camera Support", icon: Camera },
    { id: "bug", label: "Bug Report", icon: Bug },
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
      if (typeof navigator !== "undefined" && navigator.clipboard) {
        await navigator.clipboard.writeText(text);
      }
      copied = true;
      toast.success("Feedback & diagnostics copied to clipboard!");
      setTimeout(() => (copied = false), 2500);
    } catch {
      toast.error("Could not copy to clipboard");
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
        <Dialog.Title class="text-[17px] font-semibold tracking-tight">Send Feedback</Dialog.Title>
        <span class="rounded-full bg-primary/10 px-2 py-0.5 text-[10px] font-mono font-medium text-primary border border-primary/20">v{version}</span>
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
              ? "Which camera model (e.g. HoverAir Versa, Feiyu Pocket 3, AgfaPhoto, Pocket 4 Pro)? What transfer mode?"
              : "Share your thoughts or feature recommendations…"}
          class="w-full resize-none rounded-xl border border-input bg-transparent px-3 py-2 text-[13px] shadow-sm placeholder:text-muted-foreground/60 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
        ></textarea>
      </div>

      <div class="rounded-xl border bg-muted/40 p-3 text-[11.5px] space-y-1 text-muted-foreground">
        <div class="font-medium text-foreground flex items-center justify-between">
          <span>Included with your message</span>
          <span class="font-mono text-[10.5px]">Offload v{version}</span>
        </div>
        <p>App version, system and Bluetooth permission. Nothing else: no file names, no footage.</p>
      </div>
    </div>

    <div class="px-6 py-3.5 border-t bg-muted/30 flex items-center justify-between gap-2">
      <Button size="sm" variant="outline" onclick={copyDiagnostics} class="gap-1.5 text-[12px]">
        {#if copied}
          <Check class="size-3.5 text-emerald-500" /> Copied
        {:else}
          <Copy class="size-3.5" /> Copy Details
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
            <ExternalLink class="size-3.5" /> Open Issue
          </Button>
        {/if}
      </div>
    </div>
  </Dialog.Content>
</Dialog.Root>