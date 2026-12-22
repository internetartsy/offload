# Offload desktop — design

The visual system and layout rules for the app window. Read this before
changing anything you can see: tokens, components, spacing, responsive
behaviour. What the app *does* is in [`../docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md);
which cameras and platforms it supports is in [`../docs/PLATFORMS.md`](../docs/PLATFORMS.md).

The site has its own, in [`DESIGN.md`](https://github.com/internetartsy/offload-site/blob/main/DESIGN.md).
The two share a palette and nothing else — see [Kept in step with the site](#kept-in-step-with-the-site).

## The idea in one line

A Mac window, not a web page: warm paper lit from the top of the Transfer
screen, soft warm-grey cards,
ink-black actions, and the camera's REC red used only for recording and danger.

## Tokens

All of it lives in `src/app.css` as CSS custom properties, mapped onto the
shadcn-svelte slots in `@theme inline` so a component copied in from
shadcn-svelte picks up the Offload look with no edits.

### Brand

| Token | Light | Dark | What it is |
| --- | --- | --- | --- |
| `--sky-1` | `#f0443a` | `#8f1d17` | shared with the site; the window no longer paints a red sky |
| `--sky-2` | `#ff8a7a` | `#4a1210` | as above |
| `--sky-3` | `#ffe6e1` | `#1f0c0b` | as above |
| `--rec` | `#e5352b` | `#ff5a5a` | the REC light: recording, errors, destructive |
| `--ok` | `#22a06b` | `#4cc38a` | finished, verified |
| `--glow` | `rgb(240 68 58 / 0.4)` | `rgb(230 70 60 / 0.35)` | the red bloom under the primary button |

The Transfer screen's `.hero-sky` backdrop in `App.svelte` is
`pointer-events: none`, `aria-hidden`, and absent on Settings. It covers the
window with a white bloom and warm edges in light mode. Dark mode keeps a
black background with a soft light-orange glow at the edges, not a red wash.
Photo borders and floating icon tiles use dark surfaces in dark mode.

Below 1024px, both bundled photos sit above the headline and scale with the
window, with smaller camera and memory-card tiles beside them. On wider
windows they float at the sides; none of these decorations are hidden.

**It is a wash, not a band.** The old version was a hard red gradient that
ended in a visible line partway down the window; whatever replaces this must
keep the window reading as one sheet of paper.

### Surfaces and text

| Token | Light | Dark |
| --- | --- | --- |
| `--background` | `#faf7f5` | `#080808` |
| `--foreground` | `#16181b` | `#e8eaed` |
| `--card` | `#f2ecea` | `#15171a` |
| `--muted` | `#efe8e5` | `#1c1f23` |
| `--muted-foreground` | `#6b7178` | `#9aa0a8` |
| `--primary` | `#0e1012` | `#f2f3f5` |
| `--primary-foreground` | `#ffffff` | `#080808` |
| `--border` / `--input` | `#ebe3df` | `#262a2f` |
| `--ring` | `#0e1012` | `#f2f3f5` |

Light's surfaces are **warm**, a hair off white: the window is paper the hero's
light falls on. White is left to the things that should lift off it — the
selected toolbar tab, popovers and dialogs.

`--destructive` tracks `--rec`. `--popover` is white in light, `--card` in dark.

Dark is a `.dark` class on the root, set by `src/lib/daynight.js` — light from
07:00, dark from 19:00, and the sun/moon button flips it by hand until the
next change-over. **Appearance is not a setting**, so there is no stored
preference to respect; never add one without changing that decision first.

### Type

Geist and Geist Mono, both variable, both **bundled in the app**
(`src/fonts/*.woff2`): the window has to look right with no network. The
stacks fall back to `system-ui` / `ui-monospace`.

Sizes are set per element in the components, in pixels, not from a scale —
`text-[13px]`, `text-[17px]`, `text-[34px] sm:text-[44px]` for the one big
heading. Numbers that change while you watch them (bytes, rates, counts) carry
`tabular-nums` so they stop jittering.

### Radius

`--radius: 22px`, with `sm` = −12, `md` = −8, `lg` = −4, `xl` = the full 22.
Cards and panels use `rounded-xl`; the primary button is a full pill.

## Components

Two folders, and the line between them matters.

- **`src/lib/components/ui/`** — shadcn-svelte, copied in and **owned here**.
  Restyle them for Offload rather than wrapping them. Present: badge, button,
  card, checkbox, dialog, popover, progress, radio-group, scroll-area,
  separator, sonner, switch, tabs, tooltip. Add more with
  `npx shadcn-svelte@1.7.0 add <name> --no-deps`.
- **`src/lib/components/offload/`** — the screens, which compose the above:
  AppHeader, CameraPicker, SaveFolder, SaveDialog, OffloadView, Stepper,
  FileList, StorageSummary, HistoryPanel, CloudPanel, CloudSettings,
  CloudDestinations, SettingsPanel, SignalBars, CopyField, UpdateBanner.

The Bits UI state variants are declared at the top of `app.css`
(`data-open`, `data-closed`, `data-checked`, `data-active`, `data-horizontal`,
`data-vertical`). Style component state through those, not through class
toggles in Svelte.

### Badges carry the verdict

`success` = tested on hardware, `warning` = untested, `destructive` = not
supported. The camera picker uses all three, and they come from the camera
table in `src-tauri/src/camera/support.rs` — never hard-code a verdict in a
   component.

Settings presents only the curated DJI Osmo and GoPro models in
`src/lib/cameras.js`, in two brand tabs. GoPro is labelled "coming soon";
support and verification still come from the engine catalogue. This does
not restrict camera detection.

## Layout

### It follows the room, not the device

One set of screens for five platforms. `src/lib/tablets.js` holds the sizes,
`src/lib/layout.svelte.js` keeps the current answer on `<html data-layout>`
and `--tap`, so the stylesheet can read it without a component listening for
resizes.

| Layout | When | Column |
| --- | --- | --- |
| `compact` | shorter side < 600 | full width |
| `regular` | shorter side ≥ 600 | full width |
| `wide` | **width** ≥ 1024 | 768px, centred |

`wide` goes by width, so a tablet on its side gets the desktop layout. The
other two go by the **shorter** side, so a narrow split view stays `compact`
whichever way the tablet is held. Below `wide` the column takes all the room
there is, because there is none to give away.

Tap targets: 44px on iPadOS, 48px on Android, **0 on desktop** — a mouse needs
no minimum, so desktop keeps its tighter rows. A whole list row that is the
target gets `.tap-row`, which adds 12px to the floor.

### Height matters too

A short window gives the welcome block's room back to the content:
`.tall-only` disappears under 690px, `.roomy-only` under 590px.

### Safe areas — read this before touching `.safe-*`

The `.safe-*` rules sit **outside** Tailwind's layers, so they outrank a
`px-*` utility on the same element. A naive `padding-left: env(...)` therefore
leaves the element with **no padding at all** on every desktop, where the
insets are 0. This has broken the window once already.

So the element's own gutter comes in as a variable and the inset is *added*:

```html
<div class="safe-x" style="--gutter: 1.25rem">
```

```css
.safe-x      { padding-left:  calc(env(safe-area-inset-left,   0px) + var(--gutter, 0px)); … }
.safe-top    { padding-top:    calc(env(safe-area-inset-top,    0px) + var(--gutter-t, 0px)); }
.safe-bottom { padding-bottom: calc(env(safe-area-inset-bottom, 0px) + var(--gutter-b, 0px)); }
```

Pair `safe-top` with `min-h-*`, never `h-*`: the inset has to be able to grow
the bar instead of squashing what is in it.

## Window rules, not web rules

`src/app.css`'s base layer makes the window behave like an app:

- `html, body, #app` are `height: 100%; overflow: hidden` — **the window never
  scrolls or bounces.** Only `.pane` scrolls, with `overscroll-behavior: none`
  and `scrollbar-gutter: stable`.
- `user-select: none` on the body, re-enabled on `input`, `textarea`, `code`,
  `pre`. Text in the interface is not selectable; text the person needs to
  copy is.
- `cursor: default` everywhere, including on buttons, links and tabs. Native
  controls use the arrow, not the web's pointing hand.
- `touch-action: manipulation` on controls, so a tap acts at once instead of
  waiting 300ms for a double-tap.
- `-webkit-user-drag: none` on images and links.
- macOS draws its window buttons inside the toolbar, so the header leaves
  84px of room **on the logo, not on the bar** — Windows, Ubuntu and tablets
  get `pl-1` instead. The header is a three-column grid so the tabs sit on the
  window's true centre.
- Anything with `data-tauri-drag-region` drags the window. Keep it off
  controls.

`prefers-reduced-motion: reduce` kills every animation and transition, including
the pulse ring on the search button.

## Kept in step with the site

Only the **brand** tokens are shared: `--sky-1/2/3`, `--rec`, `--ok`,
`--glow`, and `--radius: 22px`. Change one repo, change the other. Everything
else is named differently because the two have different jobs.

| This repo | offload-site | Value (light) |
| --- | --- | --- |
| `--background` | `--bg` | `#faf7f5` here, `#ffffff` on the site |
| `--foreground` | `--text` | `#16181b` |
| `--primary` | `--ink` | `#0e1012` |
| `--muted-foreground` | `--muted` | `#6b7178` |
| `--border` | `--line` | `#ebe3df` here, `#e4e6e9` on the site |
| `--muted` | `--card-2` | `#efe8e5` here, `#eceef0` on the site |

**`--card` is the trap.** Both repos have a token by that name and the values
differ on purpose: `#f2ecea` here, `#ffffff` on the site. The window's own
background is the warm paper (close to the site's `--page`, `#f6f2ef`), so a
card here is a warm grey *on* that paper; a card on the site sits on `--page`
and so is white. Making them equal would flatten one of
them. The site also has `--page`, `--chip`, `--faint`, `--card-shadow`,
`--hero-ink` and `--hero-sub`, which the window has no use for.

## Rules

1. **Tokens, never raw hex, in components.** A colour that isn't in `app.css`
   doesn't exist. The one exception already in the tree is the shadow on the
   logo tile and the heading's text-shadow, which encode the red bloom.
2. **Restyle `ui/`, don't wrap it.** Those files are ours.
3. **Verdicts come from the engine** (`support.rs`, `capabilities.host`), not
   from the component. The app and the site must not drift from the camera
   table.
4. **Appearance follows the clock.** No stored preference, no settings row.
5. **Never let a `safe-*` class replace a gutter** — add to it, per above.
6. **Layout by available size, never by platform.** `platform.js` is for
   *words* that differ (Show in Finder / File Explorer / Files, where to turn
   Bluetooth on), not for layout decisions.
