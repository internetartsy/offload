<script>
  /**
   * The Offload window, drawn in HTML so it stays sharp, themes with the page
   * and can be animated. `scene` picks the screen (0 pair, 1 join, 2 choose,
   * 3 copy); `p` (0–1) is progress inside it, driven by scroll in the story
   * and by a timer in the hero. Real file names from a Pocket 4 Pro test.
   */
  import { transfer } from "../content.js";

  let { scene = 3, p = 0.5 } = $props();

  const clips = [
    { name: "DJI_20261012013118_0093_D.MP4", fmt: "1080p 30fps Portrait", size: 76.5 },
    { name: "DJI_20261009234059_0087_D.MP4", fmt: "4K 60fps Landscape", size: 710 },
    { name: "DJI_20261009200902_0085_D.MP4", fmt: "4K 120fps Slow motion", size: 412 },
    { name: "DJI_20261008181245_0081_D.MP4", fmt: "1080p 60fps Landscape", size: 188 },
  ];
  const total = clips.reduce((s, c) => s + c.size, 0);

  // How far each clip is, given overall progress: clips copy one after another.
  const done = $derived.by(() => {
    let left = p * total;
    return clips.map((c) => {
      const f = Math.max(0, Math.min(1, left / c.size));
      left -= c.size;
      return f;
    });
  });
  const ticked = $derived(Math.round(p * clips.length));
  const copiedMB = $derived(Math.round(p * total));
  const stepNames = ["Pair", "Join", "Choose", "Copy"];
</script>

<div class="window" aria-label="The Offload app copying clips from an {transfer.camera}" role="img">
  <div class="toolbar">
    <span class="lights" aria-hidden="true"><i></i><i></i><i></i></span>
    <span class="brand"><span class="mark"></span>Offload</span>
    <span class="tools" aria-hidden="true">
      <svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="4.5" /><path d="M12 2.5v2.2M12 19.3v2.2M2.5 12h2.2M19.3 12h2.2M5.3 5.3l1.6 1.6M17.1 17.1l1.6 1.6M5.3 18.7l1.6-1.6M17.1 6.9l1.6-1.6" /></svg>
      <svg viewBox="0 0 24 24"><path d="M12 3v8" /><path d="M6.4 6.6a8 8 0 1 0 11.2 0" /></svg>
    </span>
  </div>

  <ol class="stepper" aria-hidden="true">
    {#each stepNames as s, i}
      <li class:on={i <= scene} class:now={i === scene}><span>{i < scene ? "✓" : i + 1}</span>{s}</li>
    {/each}
  </ol>

  <div class="stage">
    <!-- Pair -->
    <section class="scene pair" class:show={scene === 0}>
      <div class="radar" style="--p:{p}">
        <i></i><i></i><i></i>
        <span class="cam">
          <svg viewBox="0 0 40 56" aria-hidden="true"><rect x="8" y="2" width="24" height="52" rx="8" /><circle cx="20" cy="15" r="6" /><rect x="13" y="28" width="14" height="18" rx="3" /></svg>
        </span>
      </div>
      <strong>{transfer.camera}</strong>
      <span class="hint">{p < 0.55 ? "Found over Bluetooth" : "Tap ✓ on the camera to approve this computer"}</span>
      <span class="chip" class:ok={p > 0.8}>{p > 0.8 ? "✓ Paired" : "Pairing…"}</span>
    </section>

    <!-- Join -->
    <section class="scene join" class:show={scene === 1}>
      <div class="wifi" style="--p:{p}">
        <svg viewBox="0 0 64 48" aria-hidden="true">
          <path class="a3" d="M4 16a40 40 0 0 1 56 0" /><path class="a2" d="M14 26a26 26 0 0 1 36 0" /><path class="a1" d="M24 36a12 12 0 0 1 16 0" /><circle cx="32" cy="43" r="3.5" />
        </svg>
      </div>
      <dl>
        <div><dt>Network</dt><dd>OsmoPocket4P-7A1C</dd></div>
        <div><dt>Camera</dt><dd>192.168.2.1</dd></div>
        <div><dt>Link</dt><dd>{p > 0.7 ? "Up · 3 s" : "Joining…"}</dd></div>
      </dl>
    </section>

    <!-- Choose -->
    <section class="scene choose" class:show={scene === 2}>
      <ul class="files">
        {#each clips as c, i}
          <li class:picked={i < ticked}>
            <span class="box">{i < ticked ? "✓" : ""}</span>
            <span class="name">{c.name}</span>
            <span class="fmt">{c.fmt}</span>
            <span class="size">{c.size} MB</span>
          </li>
        {/each}
      </ul>
      <div class="foot"><span>{ticked} of {clips.length} clips · {Math.round(clips.slice(0, ticked).reduce((s, c) => s + c.size, 0))} MB</span><span class="fits">Fits · 212 GB free</span></div>
    </section>

    <!-- Copy -->
    <section class="scene copy" class:show={scene === 3}>
      <div class="head">
        <div><strong>Copying from {transfer.camera}</strong><span>~/Movies/Offload · sorted by quality</span></div>
        <span class="speed"><b>37</b> MB/s</span>
      </div>
      <ul class="files">
        {#each clips as c, i}
          <li class:active={done[i] > 0 && done[i] < 1} class:finished={done[i] >= 1}>
            <span class="ext">MP4</span>
            <span class="name">{c.name}</span>
            <span class="fmt">{c.fmt}</span>
            <span class="size">{done[i] >= 1 ? "✓ Copied" : done[i] > 0 ? `${Math.round(done[i] * 100)}%` : "Waiting"}</span>
            <span class="bar"><span style="transform:scaleX({done[i]})"></span></span>
          </li>
        {/each}
      </ul>
      <div class="foot"><span>{copiedMB} of {Math.round(total)} MB</span><span>{p >= 1 ? "Done · verified" : "Pause · Stop"}</span></div>
    </section>
  </div>

  <div class="status">copy only. your camera's clips stay untouched ✌️</div>
</div>

<style>
  .window {
    --w-bg: var(--bg);
    background: var(--w-bg); border-radius: 18px; overflow: hidden; text-align: left;
    border: 1px solid var(--line);
    box-shadow: 0 1px 0 rgb(255 255 255 / 0.4) inset, 0 50px 100px -30px rgb(60 10 5 / 0.45), 0 18px 36px -18px rgb(0 0 0 / 0.3);
    display: grid; grid-template-rows: auto auto 1fr auto; aspect-ratio: 16 / 11; width: 100%;
    font-size: 13px; container-type: inline-size;
  }
  .toolbar { display: flex; align-items: center; gap: 14px; padding: 12px 16px; border-bottom: 1px solid var(--line); }
  .lights { display: flex; gap: 7px; }
  .lights i { width: 11px; height: 11px; border-radius: 50%; background: #ff5f57; }
  .lights i:nth-child(2) { background: #febc2e; }
  .lights i:nth-child(3) { background: #28c840; }
  .brand { display: flex; align-items: center; gap: 8px; font-weight: 600; font-size: 13px; }
  .mark { width: 18px; height: 18px; border-radius: 5px; background: var(--ink); position: relative; }
  .mark::after { content: ""; position: absolute; width: 5px; height: 5px; border-radius: 50%; background: var(--rec); top: 4px; right: 4px; }
  .tools { margin-left: auto; display: flex; gap: 12px; }
  .tools svg { width: 16px; height: 16px; fill: none; stroke: var(--muted); stroke-width: 1.8; stroke-linecap: round; }

  .stepper { list-style: none; margin: 0; padding: 12px 18px; display: flex; gap: 6px; border-bottom: 1px solid var(--line); }
  .stepper li { display: flex; align-items: center; gap: 7px; color: var(--faint); font-weight: 500; font-size: 12px; flex: 1; transition: color 0.4s; }
  .stepper li span { width: 20px; height: 20px; border-radius: 50%; display: grid; place-items: center; font-size: 10.5px; background: var(--card-2); color: var(--muted); transition: background 0.4s, color 0.4s; }
  .stepper li.on { color: var(--text); }
  .stepper li.on span { background: var(--ink); color: var(--bg); }
  .stepper li.now span { background: var(--rec); color: #fff; box-shadow: 0 0 0 4px color-mix(in srgb, var(--rec) 22%, transparent); }

  .stage { position: relative; min-height: 0; }
  .scene {
    position: absolute; inset: 0; padding: 18px 20px; display: grid; align-content: center; justify-items: center; gap: 10px;
    opacity: 0; transform: translateY(14px) scale(0.985); filter: blur(4px);
    transition: opacity 0.5s ease, transform 0.6s cubic-bezier(0.2, 0.7, 0.2, 1), filter 0.5s ease; pointer-events: none;
  }
  .scene.show { opacity: 1; transform: none; filter: none; }

  /* Pair */
  .radar { position: relative; width: 120px; height: 120px; display: grid; place-items: center; }
  .radar i { position: absolute; inset: 0; border-radius: 50%; border: 1.5px solid var(--rec); opacity: 0; animation: ping 2.4s cubic-bezier(0.2, 0.6, 0.3, 1) infinite; }
  .radar i:nth-child(2) { animation-delay: 0.8s; }
  .radar i:nth-child(3) { animation-delay: 1.6s; }
  @keyframes ping { 0% { transform: scale(0.35); opacity: 0.9; } 100% { transform: scale(1.15); opacity: 0; } }
  .cam { width: 52px; height: 72px; display: grid; place-items: center; background: var(--card); border-radius: 16px; z-index: 1; }
  .cam svg { width: 26px; fill: none; stroke: var(--ink); stroke-width: 2.4; }
  .pair strong { font-size: 16px; margin-top: 6px; }
  .hint { color: var(--muted); font-size: 12.5px; text-align: center; }
  .chip { font: 600 11.5px var(--font); padding: 5px 12px; border-radius: 999px; background: var(--card); color: var(--muted); transition: background 0.4s, color 0.4s; }
  .chip.ok { background: color-mix(in srgb, var(--ok) 16%, transparent); color: var(--ok); }

  /* Join */
  .wifi svg { width: 96px; fill: none; stroke-width: 4.5; stroke-linecap: round; }
  .wifi path { stroke: var(--card-2); transition: stroke 0.4s; }
  .wifi circle { fill: var(--ink); }
  .wifi .a1 { stroke: color-mix(in srgb, var(--ink) calc(min(1, var(--p) * 3) * 100%), var(--card-2)); }
  .wifi .a2 { stroke: color-mix(in srgb, var(--ink) calc(clamp(0, var(--p) * 3 - 1, 1) * 100%), var(--card-2)); }
  .wifi .a3 { stroke: color-mix(in srgb, var(--ink) calc(clamp(0, var(--p) * 3 - 2, 1) * 100%), var(--card-2)); }
  dl { margin: 6px 0 0; display: grid; gap: 6px; width: min(300px, 100%); }
  dl div { display: flex; justify-content: space-between; gap: 12px; background: var(--card); padding: 8px 12px; border-radius: 10px; }
  dt { color: var(--muted); }
  dd { margin: 0; font: 500 12px var(--mono); }

  /* Choose + Copy lists */
  .choose, .copy { justify-items: stretch; align-content: start; }
  .files { list-style: none; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: 12px; overflow: hidden; }
  .files li { display: grid; grid-template-columns: auto 1fr auto; gap: 1px 12px; align-items: center; padding: 9px 12px; position: relative; }
  .files li + li { border-top: 1px solid var(--line); }
  .box { grid-row: 1 / span 2; width: 18px; height: 18px; border-radius: 5px; border: 1.5px solid var(--faint); display: grid; place-items: center; font-size: 11px; color: var(--bg); transition: all 0.3s; }
  .picked .box { background: var(--rec); border-color: var(--rec); color: #fff; }
  .ext { grid-row: 1 / span 2; background: var(--ink); color: var(--bg); font: 500 9.5px var(--mono); padding: 3px 6px; border-radius: 5px; }
  .name { font: 12px var(--mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .fmt { color: var(--muted); font-size: 11.5px; grid-column: 2; }
  .size { grid-row: 1 / span 2; grid-column: 3; font: 500 11.5px var(--mono); color: var(--muted); }
  .finished .size { color: var(--ok); }
  .bar { position: absolute; left: 0; right: 0; bottom: 0; height: 2px; }
  .bar span { display: block; height: 100%; background: var(--rec); transform-origin: left; transition: transform 0.25s linear; }
  .finished .bar span { background: var(--ok); }
  .head { display: flex; justify-content: space-between; align-items: start; gap: 12px; }
  .head strong { display: block; font-size: 14.5px; }
  .head span { color: var(--muted); font-size: 12px; }
  .speed { font: 500 12px var(--mono); color: var(--rec) !important; white-space: nowrap; }
  .speed b { font-size: 20px; font-weight: 600; }
  .foot { display: flex; justify-content: space-between; color: var(--muted); font-size: 12px; }
  .fits { color: var(--ok); }

  .status { border-top: 1px solid var(--line); padding: 8px 16px; color: var(--faint); font-size: 11.5px; text-align: center; }

  @media (max-width: 640px) { .window { aspect-ratio: auto; height: 400px; } }
  @container (max-width: 520px) {
    .window { font-size: 12px; }
    .stepper li { font-size: 0; gap: 0; justify-content: center; }
    .fmt { display: none; }
    .scene { padding: 12px; }
    .files li { padding: 7px 10px; }
    .files li:nth-child(n + 4) { display: none; }
    .radar { width: 90px; height: 90px; }
  }
</style>
