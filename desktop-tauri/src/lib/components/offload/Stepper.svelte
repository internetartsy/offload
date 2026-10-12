<script>
  import Bluetooth from "@lucide/svelte/icons/bluetooth";
  import Wifi from "@lucide/svelte/icons/wifi";
  import HardDrive from "@lucide/svelte/icons/hard-drive";
  import Download from "@lucide/svelte/icons/download";
  import Check from "@lucide/svelte/icons/check";
  import X from "@lucide/svelte/icons/x";
  import Loader from "@lucide/svelte/icons/loader-circle";

  /** Pair → Join → Read → Copy, each pending / active / done / error. */
  let { steps = [] } = $props();
  const ICONS = { pair: Bluetooth, wifi: Wifi, list: HardDrive, copy: Download };
</script>

<ol class="relative">
  {#each steps as step, i (step.key)}
    {@const Icon = ICONS[step.key] || Check}
    <li class="relative flex gap-3 pb-5 last:pb-0">
      {#if i < steps.length - 1}
        <span class={["absolute bottom-1 left-[13px] top-8 w-px", step.status === "done" ? "bg-foreground" : "bg-border"]}></span>
      {/if}
      <span
        class={[
          "relative z-10 flex size-7 shrink-0 items-center justify-center rounded-full border transition-colors",
          step.status === "done" && "border-primary bg-primary text-primary-foreground",
          step.status === "active" && "border-foreground bg-background text-foreground",
          step.status === "error" && "border-rec/40 bg-rec/10 text-rec",
          step.status === "pending" && "border-border bg-background text-muted-foreground/60",
        ]}
      >
        {#if step.status === "done"}<Check class="size-3.5" />
        {:else if step.status === "error"}<X class="size-3.5" />
        {:else if step.status === "active"}<Loader class="size-3.5 animate-spin" />
        {:else}<Icon class="size-3.5" />{/if}
      </span>
      <div class="min-w-0 pt-[3px]">
        <div class={["text-sm font-medium", step.status === "pending" && "text-muted-foreground/60"]}>{step.label}</div>
        {#if step.detail}
          <div class={["mt-0.5 break-words text-[13px] leading-snug", step.status === "error" ? "text-rec" : "text-muted-foreground"]}>
            {step.detail}
          </div>
        {/if}
      </div>
    </li>
  {/each}
</ol>
