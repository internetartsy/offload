<script>
  import { onMount } from "svelte";
  import Nav from "#lib/components/Nav.svelte";
  import Hero from "#lib/components/Hero.svelte";
  import FillText from "#lib/components/FillText.svelte";
  import Story from "#lib/components/Story.svelte";
  import Sorting from "#lib/components/Sorting.svelte";
  import Features from "#lib/components/Features.svelte";
  import Cloud from "#lib/components/Cloud.svelte";
  import Audience from "#lib/components/Audience.svelte";
  import Cameras from "#lib/components/Cameras.svelte";
  import Ways from "#lib/components/Ways.svelte";
  import Pricing from "#lib/components/Pricing.svelte";
  import Download from "#lib/components/Download.svelte";
  import Platforms from "#lib/components/Platforms.svelte";
  import Connect from "#lib/components/Connect.svelte";
  import Faq from "#lib/components/Faq.svelte";
  import Compliance from "#lib/components/Compliance.svelte";
  import FinalCta from "#lib/components/FinalCta.svelte";
  import Footer from "#lib/components/Footer.svelte";
  import { problem } from "#lib/content.js";
  import { startSmoothScroll, ScrollTrigger } from "#lib/motion.js";

  onMount(() => {
    startSmoothScroll();
    // Fonts and late layout shift positions; re-measure once everything is in.
    document.fonts?.ready.then(() => ScrollTrigger.refresh());
  });
</script>

<!--
  The page tells one story, top to bottom: the hook (hero, the window
  copying), the problem, how it works (pinned walkthrough), what you get
  (sorted folders, the details), the paid step (cloud), who and what it works
  with, then price, download and the practical reference.
-->
<Nav />
<main>
  <Hero />
  <section class="section problem"><div class="wrap"><FillText text={problem} /></div></section>
  <Story />
  <Sorting />
  <Features />
  <Cloud />
  <Audience />
  <Cameras />
  <Ways />
  <Pricing />
  <Download />
  <Platforms />
  <Connect />
  <Faq />
  <Compliance />
  <FinalCta />
</main>
<Footer />

<style>
  .problem { padding-block: 36px; }
  @media (max-width: 760px) { .problem { padding-block: 20px; } }
</style>
