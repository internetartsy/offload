<script>
  import "lenis/dist/lenis.css";
  import "../app.css";

  let { children } = $props();

  const umamiId = import.meta.env.PUBLIC_UMAMI_WEBSITE_ID;
  const umamiSrc = import.meta.env.PUBLIC_UMAMI_SRC || "https://cloud.umami.is/script.js";
</script>

<svelte:head>
  {#if umamiId}
    <script defer src={umamiSrc} data-website-id={umamiId}></script>
  {/if}
</svelte:head>

{@render children?.()}
