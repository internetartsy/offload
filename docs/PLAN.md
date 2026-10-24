# Offload — work plan (#1–#13)

Draft, 2026-10-25. Branch `feat/history-ui`, last commit `b2daf8c`.

Every "verified" line below was checked against the code on this branch, not
remembered. Items marked **unrecovered** are numbers I could not reconstruct;
see [Gaps in this plan](#gaps-in-this-plan).

---

## Where the numbering stands

| # | Item | Status | How I know |
| --- | --- | --- | --- |
| 1 | Traffic-light overlap in the toolbar | Open | Original bug list |
| 2 | `disarm` timeout leaks on destroy | **Verified open** | `AppHeader.svelte:35–41`, no cleanup |
| 3 | SaveDialog fails on a fresh install | **Verified open** | `SaveDialog.svelte:21`, `.then()` with no `.catch()` |
| 4 | Filter state carries between jobs | **Verified open** | `FileList.svelte:32–34`, component not re-keyed |
| 5 | Scan error dropped silently | Open | Original bug list |
| 6 | Scan needs a double-click guard | Open | Original bug list |
| 7–11 | — | **Unrecovered** | Not in any transcript I can reach |
| 12 | Checkout: Stripe only, drop Razorpay | **Done** | `6897844`, 7/7 worker tests pass |
| 13 | UI: tabs, hero 3D, responsive, settings, cloud, per-model art | **Part done** | `02a4195`, `b2daf8c`, plus uncommitted work |

---

## 1. Shipped

| Item | What landed | Commit |
| --- | --- | --- |
| #12 | Stripe-only checkout worker; Razorpay adapter removed | `6897844` |
| #13A | Transfer / Settings tabs; grid header centred on true window centre | `02a4195` |
| #13B | Hero orb (CSS `@property`, no 3D library); tablet fixes to platforms table, audience and pricing grids | `02a4195` |
| #13C-i | Settings: save folder, day + quality switches with live preview | `b2daf8c` |
| #13C-ii | Cloud backup reachable from Settings; `CloudDestinations` shared with `CloudPanel` | `b2daf8c` |

### Correction to the `b2daf8c` commit message

That message says the four sort modes were unreachable and only the old
on/off switch was exposed. **That is wrong.** `SaveDialog.svelte:45–51`
already offers all four layouts before every transfer. What Settings actually
added is a *persistent* place to set it, reachable without starting a
transfer. The engine work (`set_sort_mode`) was already wired on both sides.

---

## 2. The bug list (#1–#6)

### #1 — Traffic-light overlap

The macOS overlay title bar draws close/minimise/zoom inside the toolbar.

Partly addressed in `02a4195`: the 96px reservation moved off the `<header>`
and onto the logo (`pl-[84px]`), so the three grid columns stay equal and the
tabs sit on the window's true centre rather than 42px right of it.

**Still to check on hardware:** whether 84px clears the buttons at every
window size, and whether the tab group collides with the logo at the minimum
window width. Needs the packaged app on a Mac — cannot be verified here.

| | |
| --- | --- |
| Files | `src/lib/components/offload/AppHeader.svelte` |
| Risk | Low; visual only |
| Effort | 15 min once someone can see it on a Mac |

### #2 — `disarm` timeout leaks on destroy

```js
let disarm;
disarm = setTimeout(() => (armed = false), 4000);   // AppHeader.svelte:41
```

Nothing clears it when the component is destroyed. In practice `AppHeader`
lives for the whole session, so this leaks at most one timer — but it fires a
state write against a dead component, which Svelte 5 will warn about.

**Fix:** wrap in `$effect` and return a cleanup, or `onDestroy(() => clearTimeout(disarm))`.

| | |
| --- | --- |
| Files | `AppHeader.svelte` |
| Risk | Very low |
| Effort | 10 min |

### #3 — SaveDialog fails on a fresh install

```js
api.settings().then((p) => { places = p; selected = p.destination; });  // :21
```

No `.catch()`. If `settings` rejects — which it does outside the app, and can
on a first run before the data folder exists — `places` stays `null`, the
dialog renders empty, and nothing tells the person why. `label()` at :26 also
dereferences `places.default` with no guard.

**Fix:** catch and surface into the existing `error` state; guard `label()`;
render a retry. Worth checking `places::ensure()` is called before the first
`settings()` on a cold start.

| | |
| --- | --- |
| Files | `SaveDialog.svelte`, possibly `src-tauri/src/camera/places.rs` |
| Risk | Medium — it is the screen in front of every transfer |
| Effort | 30–45 min |

### #4 — Filter state carries between jobs

`FileList.svelte` holds `filter`, `resolution` and `fps` as `$state` (:32–34).
`OffloadView` renders it under `{#if job.files.length}`, so when a second job
starts with files already present the component is never recreated and the
previous job's filters still apply — the person sees a filtered list and no
indication it is filtered.

**Fix:** key the block on job identity, e.g. `{#key job.started_at}`, or reset
the three on a `$effect` that watches the job. Keying is simpler and also
clears scroll position, which is the behaviour you want on a new copy.

| | |
| --- | --- |
| Files | `OffloadView.svelte`, `FileList.svelte` |
| Risk | Low |
| Effort | 20 min |

### #5 — Scan error dropped silently

`CameraPicker.scan()` sets `error` from both the throw path and `res.error`,
so the surfacing exists. Re-confirm what the original report was: likely the
case where `res.error` is set *and* `res.cameras` is non-empty, where the list
renders and the error line is easy to miss, or where `onScanned()` throwing in
`finally` swallows it.

| | |
| --- | --- |
| Files | `CameraPicker.svelte`, `src-tauri/src/lib.rs` (`scan`) |
| Risk | Low |
| Effort | 30 min, mostly reproducing it |

### #6 — Scan needs a double-click guard

`scan()` is guarded by `disabled={busy || scanning}` on the button, which
covers the pointer path but not a held Return key or an automated repeat. A
6-second BLE scan started twice is wasteful and can confuse `onScanned()`.

**Fix:** early-return in `scan()` when `scanning` is already true. One line,
and it makes the guard independent of the button.

| | |
| --- | --- |
| Files | `CameraPicker.svelte` |
| Risk | Very low |
| Effort | 10 min |

---

## 3. #13 — what is left

### Per-model device art (started, uncommitted)

Mirrors what DJI Mimo does: show the body you are connecting to, with the
link being made.

Built so far, **not committed**:

- `DeviceArt.svelte` — original geometric SVG, six families (pocket, action,
  nano, 360, drone, generic) chosen from the model name. Shading is a light
  from the upper left, a darker underside and a specular on the glass. No 3D
  library; nothing traced from anyone's product renders.
- Wired into `CameraPicker` rows and the `OffloadView` header (small), and a
  large one with a per-phase caption during the connect phases.

Remaining:

| Step | Note |
| --- | --- |
| Look at the drawings | They have never been rendered. Needs a throwaway gallery page or the running app — six shapes almost certainly need a pass |
| Check short windows | Large art is behind `roomy-only` (≤590px tall); confirm nothing clips |
| Light mode | Palette flips via `:root:not(.dark)`; unverified |
| Decide the no-match case | Insta360 / Hover / Akaso connect through the phone, not directly, so those families may never appear in the picker today |

**Legal note:** keep these as abstract geometry. A recognisable DJI product
render in the app would be someone else's artwork regardless of how it was
produced.

### Website copy now trails the app

`b2daf8c` made day + quality the default for fresh installs. `Features.svelte`
still leads with "Sorted by quality", and `SaveDialog.svelte:43` carries a
comment saying `by_quality` *is* the default. Neither is wrong for existing
installs, but they no longer describe a new one.

---

## 4. Verified open work, not yet numbered

| Thing | Evidence | Why it matters |
| --- | --- | --- |
| History UI | `copy_history` defined at `lib.rs:209` but **absent from `invoke_handler![]`** (`:490–510`) | Dead code today. The branch is named `feat/history-ui` — this is its unfinished purpose. Needs the handler entry, a `native.js` binding, `HistoryPanel.svelte`, and a home (a third tab, or a section in Settings) |
| Google Drive | `cloud-backup` skill, "Adding a provider" | Listed "Soon" on the site and in the add-destination tabs. Blocked on **you**: an OAuth client ID in your own Google Cloud project, plus Google's verification review before arbitrary users can grant Drive scopes. Code is routine (`opendal` has `services-gdrive`); the account work and review timeline are not |
| Live camera re-test | `desktop/CLAUDE.md` | Tabs, Settings and the device art all change the screens around the transfer flow. The last hardware run was 2026-10-13, before any of it |

---

## 5. Suggested order

| Order | Work | Why first |
| --- | --- | --- |
| 1 | #2, #4, #6 | Three small, self-contained fixes, ~40 min total, no hardware needed |
| 2 | #3 | Highest user impact of the bug list; sits in front of every transfer |
| 3 | Finish the device art | Already started; leaving it uncommitted mid-tree is the worst state for it |
| 4 | #5, #1 | Both want a real Mac and a real camera to confirm |
| 5 | History UI | Finishes what the branch is named for |
| 6 | Website copy catch-up | Cheap, but only worth doing once the new default is settled |
| 7 | Google Drive | Gated on your Google Cloud project, so start the account work early even if the code waits |

---

## Gaps in this plan

**#7 through #11 are missing.** They were numbered in earlier Claude Code
sessions whose transcripts are not reachable from here — this session's
transcript only goes back to #13, and the claude.ai chat history has the
market and launch research, not the numbered build list.

Paste the original list and I will fold them in. Until then this plan covers
#1–#6, #12 and #13 plus the unnumbered work found in the code, and the five
missing slots are the only thing standing between it and complete.

Two more things I could not check from this container, both needing your Mac:

- Anything requiring the packaged app — Bluetooth refuses to start outside a
  signed `.app` on macOS, so every camera-facing screen is unverified.
- The toggle interactions in Settings. Outside Tauri `api.settings()` fails,
  so the switches render disabled and their handlers never run.
