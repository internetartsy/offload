<script>
  import { BarChart } from "layerchart";
  import { bytes } from "$lib/format.js";

  /** One camera's copies per month shot, as bars (LayerChart). Loaded only when History opens. */
  let { months = [], label } = $props();
</script>

<BarChart
  data={months}
  x="month"
  y="bytes"
  grid={false}
  props={{ xAxis: { format: (m) => label(m) }, yAxis: { format: (v) => bytes(v), ticks: 3 } }}
/>
