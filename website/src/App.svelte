<script>
  import Nav from "./lib/components/Nav.svelte";
  import Hero from "./lib/components/Hero.svelte";
  import FillText from "./lib/components/FillText.svelte";
  import Audience from "./lib/components/Audience.svelte";
  import Ways from "./lib/components/Ways.svelte";
  import Steps from "./lib/components/Steps.svelte";
  import Features from "./lib/components/Features.svelte";
  import Pricing from "./lib/components/Pricing.svelte";
  import Download from "./lib/components/Download.svelte";
  import Platforms from "./lib/components/Platforms.svelte";
  import Connect from "./lib/components/Connect.svelte";
  import FolderTree from "./lib/components/FolderTree.svelte";
  import Cameras from "./lib/components/Cameras.svelte";
  import Faq from "./lib/components/Faq.svelte";
  import FinalCta from "./lib/components/FinalCta.svelte";
  import Footer from "./lib/components/Footer.svelte";
  import { problem } from "./lib/content.js";
</script>

<Nav />
<main>
  <Hero />
  <section class="section problem"><div class="wrap"><FillText text={problem} /></div></section>
  <Audience />
  <Ways />
  <Steps />
  <Features />
  <Pricing />
  <Download />
  <Platforms />
  <Connect />
  <FolderTree />
  <Cameras />
  <Faq />
  <FinalCta />
</main>
<Footer />

<style>
  .problem { padding-block: 120px; }
</style>
