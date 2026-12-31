<script>
  import Check from "@lucide/svelte/icons/check";
  import Camera from "@lucide/svelte/icons/camera";
  import Video from "@lucide/svelte/icons/video";
  import * as Tabs from "$lib/components/ui/tabs/index.js";
  import { settingsCameraGroups } from "$lib/cameras.js";
  import SectionHead from "./SectionHead.svelte";
  import { api, inTauri } from "$lib/native.js";

  let cameras = $state(null);
  let failed = $state(false);

  if (inTauri) {
    api
      .supportedCameras()
      .then((res) => (cameras = res.cameras))
      .catch(() => (failed = true));
  }

  const groups = $derived(settingsCameraGroups(cameras || []));
</script>

<section class="rounded-2xl border bg-card p-5 shadow-sm" aria-labelledby="cameras-title">
  <SectionHead icon={Camera} title="Supported cameras" id="cameras-title">DJI Osmo cameras copy today; GoPro is coming. The Osmo 360, Osmo Action 3 and older, and other brands aren't supported.</SectionHead>

  {#if !inTauri}
    <p class="mt-4 text-[13px] text-muted-foreground">The camera list comes from the app.</p>
  {:else if failed}
    <p class="mt-4 text-[13px] text-rec" role="alert">Couldn't load the camera list. Reopen Settings to try again.</p>
  {:else if cameras === null}
    <p class="mt-4 text-[13px] text-muted-foreground" role="status">Loading…</p>
  {:else}
    <Tabs.Root value="DJI" class="mt-5 gap-4">
      <Tabs.List class="h-auto! w-full rounded-2xl border bg-background p-1" aria-label="Camera brands">
        {#each groups as group (group.vendor)}
          <Tabs.Trigger value={group.vendor} class="h-auto flex-col gap-1 rounded-xl px-2 py-2.5 text-[13px] data-active:bg-primary data-active:text-primary-foreground dark:data-active:border-transparent dark:data-active:bg-primary dark:data-active:text-primary-foreground">
            {#if group.vendor === "DJI"}<Camera aria-hidden="true" />{:else}<Video aria-hidden="true" />{/if}
            {group.label}
          </Tabs.Trigger>
        {/each}
      </Tabs.List>
      {#each groups as group (group.vendor)}
        <Tabs.Content value={group.vendor} class="rounded-2xl border bg-background px-5 py-4">
          <ul class="space-y-3">
            {#each group.cameras as cam (cam.name)}
              <li class="flex items-center gap-2 text-[14px]" title={cam.note || undefined}>
                {cam.name}
                {#if cam.verified}<Check class="size-3 text-emerald-600 dark:text-emerald-400" aria-label="known to copy on a real camera" />{/if}
              </li>
            {/each}
          </ul>
        </Tabs.Content>
      {/each}
    </Tabs.Root>
  {/if}
</section>
