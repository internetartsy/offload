<script>
  /**
   * A shaded drawing of the camera being connected, the way a phone app shows
   * the body it is talking to. One shape per family, picked from the model
   * name; anything unrecognised gets the plain camera rather than the wrong
   * body.
   *
   * The artwork is original: simple geometry shaded with gradients, not traced
   * from anyone's product renders. The depth is a light from the upper left,
   * a darker underside and a specular on the glass — no 3D library, and it
   * costs nothing to draw.
   */
  let { model = "", size = "sm", state = "idle", label = null } = $props();

  /** Families the drawing knows. Order matters: "Osmo Nano" before "Osmo". */
  function familyOf(name) {
    const n = String(name || "").toLowerCase();
    if (/pocket/.test(n)) return "pocket";
    if (/nano/.test(n)) return "nano";
    if (/insta ?360|one ?[xr]|360/.test(n)) return "threesixty";
    if (/hover|drone|air\b/.test(n)) return "drone";
    if (/action|gopro|hero|akaso|sjcam/.test(n)) return "action";
    return "generic";
  }

  const family = $derived(familyOf(model));
  const px = $derived(size === "lg" ? 128 : size === "md" ? 48 : 34);
  const connecting = $derived(state === "connecting");
  const uid = $props.id();

  const NAMES = {
    pocket: "Pocket-style gimbal camera",
    action: "Action camera",
    nano: "Clip-on camera",
    threesixty: "360 camera",
    drone: "Flying camera",
    generic: "Camera",
  };
</script>

<span
  class={["device", size === "lg" && "lg", connecting && "connecting", state === "error" && "error"]}
  style="--px:{px}px"
>
  {#if connecting && size === "lg"}
    <!-- The link reaching out, while it is still being made. -->
    <span class="ring" aria-hidden="true"></span>
    <span class="ring delay" aria-hidden="true"></span>
  {/if}

  <svg viewBox="0 0 120 120" width={px} height={px} role="img" aria-label={label || NAMES[family]}>
    <defs>
      <linearGradient id="{uid}-body" x1="0" y1="0" x2="0.7" y2="1">
        <stop offset="0%" stop-color="var(--art-hi)" />
        <stop offset="55%" stop-color="var(--art-mid)" />
        <stop offset="100%" stop-color="var(--art-lo)" />
      </linearGradient>
      <linearGradient id="{uid}-face" x1="0" y1="0" x2="0.4" y2="1">
        <stop offset="0%" stop-color="var(--art-face-hi)" />
        <stop offset="100%" stop-color="var(--art-face-lo)" />
      </linearGradient>
      <radialGradient id="{uid}-glass" cx="0.36" cy="0.3" r="0.8">
        <stop offset="0%" stop-color="#4a5568" />
        <stop offset="45%" stop-color="#1a202c" />
        <stop offset="100%" stop-color="#0b0e13" />
      </radialGradient>
      <radialGradient id="{uid}-shadow" cx="0.5" cy="0.5" r="0.5">
        <stop offset="0%" stop-color="rgb(0 0 0 / 0.3)" />
        <stop offset="100%" stop-color="rgb(0 0 0 / 0)" />
      </radialGradient>
    </defs>

    <!-- The body sits on a soft shadow, so it reads as standing up. -->
    <ellipse cx="60" cy="107" rx="30" ry="6" fill="url(#{uid}-shadow)" />

    <g class="body">
      {#if family === "pocket"}
        <!-- Tall grip with a gimbal head: the head carries the glass. -->
        <rect x="45" y="44" width="30" height="58" rx="8" fill="url(#{uid}-body)" />
        <rect x="50" y="52" width="20" height="30" rx="3.5" fill="url(#{uid}-face)" />
        <rect x="48" y="16" width="24" height="26" rx="9" fill="url(#{uid}-body)" />
        <circle cx="60" cy="29" r="8.5" fill="url(#{uid}-glass)" />
        <circle cx="60" cy="29" r="4" fill="#0b0e13" />
        <ellipse cx="57" cy="26" rx="2.6" ry="1.8" fill="#fff" opacity="0.5" transform="rotate(-28 57 26)" />
      {:else if family === "action"}
        <!-- Squat block, lens filling most of the face. -->
        <rect x="27" y="34" width="66" height="56" rx="13" fill="url(#{uid}-body)" />
        <rect x="52" y="27" width="16" height="9" rx="3" fill="url(#{uid}-body)" />
        <circle cx="60" cy="62" r="20" fill="url(#{uid}-face)" />
        <circle cx="60" cy="62" r="15" fill="url(#{uid}-glass)" />
        <circle cx="60" cy="62" r="7" fill="#0b0e13" />
        <ellipse cx="53" cy="55" rx="4.6" ry="3" fill="#fff" opacity="0.45" transform="rotate(-30 53 55)" />
      {:else if family === "nano"}
        <!-- Small clip-on square, with its magnet puck behind. -->
        <rect x="24" y="52" width="26" height="34" rx="9" fill="url(#{uid}-body)" opacity="0.55" />
        <rect x="38" y="40" width="48" height="48" rx="13" fill="url(#{uid}-body)" />
        <circle cx="62" cy="64" r="15" fill="url(#{uid}-face)" />
        <circle cx="62" cy="64" r="10.5" fill="url(#{uid}-glass)" />
        <circle cx="62" cy="64" r="5" fill="#0b0e13" />
        <ellipse cx="57" cy="59" rx="3.2" ry="2.1" fill="#fff" opacity="0.45" transform="rotate(-30 57 59)" />
      {:else if family === "threesixty"}
        <!-- Upright body with glass on both faces. -->
        <rect x="42" y="22" width="36" height="76" rx="15" fill="url(#{uid}-body)" />
        <circle cx="60" cy="42" r="13" fill="url(#{uid}-face)" />
        <circle cx="60" cy="42" r="9.5" fill="url(#{uid}-glass)" />
        <ellipse cx="56" cy="38" rx="3" ry="2" fill="#fff" opacity="0.5" transform="rotate(-30 56 38)" />
        <rect x="50" y="66" width="20" height="24" rx="4" fill="url(#{uid}-face)" />
      {:else if family === "drone"}
        <!-- Flat body between two rotor discs. -->
        <ellipse cx="28" cy="46" rx="19" ry="5" fill="url(#{uid}-body)" opacity="0.5" />
        <ellipse cx="92" cy="46" rx="19" ry="5" fill="url(#{uid}-body)" opacity="0.5" />
        <rect x="38" y="52" width="44" height="34" rx="11" fill="url(#{uid}-body)" />
        <circle cx="60" cy="69" r="11" fill="url(#{uid}-face)" />
        <circle cx="60" cy="69" r="7.5" fill="url(#{uid}-glass)" />
        <ellipse cx="57" cy="66" rx="2.4" ry="1.6" fill="#fff" opacity="0.45" transform="rotate(-30 57 66)" />
      {:else}
        <!-- Anything the list doesn't know: a plain camera, never a guess. -->
        <rect x="26" y="40" width="68" height="50" rx="12" fill="url(#{uid}-body)" />
        <path d="M46 40l5-8h18l5 8z" fill="url(#{uid}-body)" />
        <circle cx="60" cy="66" r="17" fill="url(#{uid}-face)" />
        <circle cx="60" cy="66" r="12" fill="url(#{uid}-glass)" />
        <ellipse cx="54" cy="60" rx="3.8" ry="2.5" fill="#fff" opacity="0.45" transform="rotate(-30 54 60)" />
      {/if}
    </g>
  </svg>
</span>

<style>
  .device {
    --art-hi: #6b7280;
    --art-mid: #4b5563;
    --art-lo: #272d38;
    --art-face-hi: #3f4654;
    --art-face-lo: #1f242e;
    position: relative;
    display: inline-grid;
    place-items: center;
    width: var(--px);
    height: var(--px);
    flex: none;
  }
  /* Light mode keeps the body pale so it reads against the dark card. */
  :global(:root:not(.dark)) .device {
    --art-hi: #f3f4f6;
    --art-mid: #d6d9de;
    --art-lo: #9aa1ad;
    --art-face-hi: #c3c8d0;
    --art-face-lo: #878f9c;
  }
  .error {
    --art-hi: #e8a49d;
    --art-mid: #d47c72;
    --art-lo: #8f3a31;
  }

  .body {
    transform-origin: 60px 70px;
  }
  /* A slow turn while the link is being made, so it is clearly working. */
  .connecting.lg .body {
    animation: sway 3.4s ease-in-out infinite;
  }
  @keyframes sway {
    0%, 100% { transform: rotate(-3.5deg) translateY(0); }
    50% { transform: rotate(3.5deg) translateY(-3px); }
  }

  .ring {
    position: absolute;
    inset: 6%;
    border-radius: 50%;
    border: 1.5px solid var(--rec);
    opacity: 0;
    animation: reach 2.2s ease-out infinite;
  }
  .ring.delay {
    animation-delay: 1.1s;
  }
  @keyframes reach {
    0% { transform: scale(0.72); opacity: 0.55; }
    100% { transform: scale(1.35); opacity: 0; }
  }
</style>
