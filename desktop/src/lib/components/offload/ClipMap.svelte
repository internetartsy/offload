<script>
  import "maplibre-gl/dist/maplibre-gl.css";
  import { MapLibre, GeoJSONSource, LineLayer, Marker, NavigationControl } from "svelte-maplibre-gl";
  import * as Dialog from "$lib/components/ui/dialog/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import { toast } from "svelte-sonner";
  import { api } from "$lib/native.js";
  import { describeStats, routeBounds, routeLine, routeStats } from "$lib/route.js";

  /**
   * A saved clip's GPS route on a map. Map tiles come from OpenFreeMap over
   * the internet (only once this opens); the route itself never leaves the
   * computer.
   */
  let { path, name = "", onClose } = $props();

  const STYLE = "https://tiles.openfreemap.org/styles/liberty";

  let open = $state(true);
  let route = $state(null);
  let error = $state(null);
  let saving = $state(false);

  $effect(() => {
    let live = true;
    api
      .clipRoute(path)
      .then((r) => live && (route = r))
      .catch((e) => live && (error = e?.message ?? String(e)));
    return () => (live = false);
  });

  const line = $derived(route?.length ? routeLine(route) : null);
  const bounds = $derived(route?.length ? routeBounds(route) : null);
  const travelled = $derived(route?.length ? describeStats(routeStats(route)) : "");

  async function saveGpx() {
    saving = true;
    try {
      const out = await api.saveClipGpx(path);
      toast.success("Saved the route beside the clip", { description: out });
    } catch (e) {
      toast.error(e?.message ?? String(e));
    } finally {
      saving = false;
    }
  }
</script>

<Dialog.Root bind:open onOpenChange={(o) => !o && onClose()}>
  <Dialog.Content class="gap-3 p-4 sm:max-w-[760px]">
    <Dialog.Header>
      <Dialog.Title class="truncate font-mono text-[14px]">{name}</Dialog.Title>
      <Dialog.Description class="text-[12px] text-muted-foreground">
        {route?.length ? `${route.length} GPS points${travelled ? `, ${travelled}` : ""}.` : ""} Map from OpenFreeMap and OpenStreetMap; it needs the internet.
      </Dialog.Description>
    </Dialog.Header>
    {#if error}
      <p class="py-8 text-center text-[13px] text-rec" role="alert">{error}</p>
    {:else if !route}
      <p class="py-8 text-center text-[13px] text-muted-foreground" role="status">Reading the route…</p>
    {:else if !route.length}
      <p class="py-8 text-center text-[13px] text-muted-foreground">This clip has no GPS positions.</p>
    {:else}
      <div class="h-[420px] overflow-hidden rounded-lg">
        <MapLibre class="h-full w-full" style={STYLE} {bounds} fitBoundsOptions={{ padding: 40 }} autoloadGlobalCss={false} attributionControl={{ compact: true }}>
          <NavigationControl />
          <GeoJSONSource data={line}>
            <LineLayer paint={{ "line-color": "#e5484d", "line-width": 4 }} layout={{ "line-cap": "round", "line-join": "round" }} />
          </GeoJSONSource>
          <Marker lnglat={[route[0].lon, route[0].lat]} color="#30a46c" />
          <Marker lnglat={[route[route.length - 1].lon, route[route.length - 1].lat]} color="#e5484d" />
        </MapLibre>
      </div>
      <Dialog.Footer>
        <Button size="sm" variant="outline" disabled={saving} onclick={saveGpx}>Save as .gpx</Button>
      </Dialog.Footer>
    {/if}
  </Dialog.Content>
</Dialog.Root>
