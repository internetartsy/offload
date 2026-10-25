# Offload — work plan (#1–#13)

Draft, 2026-10-25. Branch `feat/history-ui`, last commit `b2daf8c`.

Every "verified" line below was checked against the code on this branch, not
remembered. All thirteen items are now accounted for.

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
| 7 | "Done" button misleading — should read "New copy" | **Done, verified** | `OffloadView.svelte:136` |
| 8 | Paused progress bar same colour as running | **Done, verified** | `OffloadView.svelte:186` |
| 9 | `CopyField` has no copy confirmation | **Done, verified** | `CopyField.svelte:30` |
| 10 | Version number hidden behind hover | **Done, verified** | `App.svelte:147` |
| 11 | Streaming / live view, no phone in the chain | **Open — recommend not building most of it** | Your note, 2026-10-25 |
| 12 | Checkout: Stripe only, drop Razorpay | **Done** | `6897844`, 7/7 worker tests pass |
| 13 | UI: tabs, hero 3D, responsive, settings, cloud, per-model art | **Part done** | `02a4195`, `b2daf8c`, `71b5c61` (wip) |
| 14 | Make the app obtainable and payable | **Proposed — recommend next** | Four verified breaks; see [§5](#5-14--the-next-major-focus) |

---

## 1. Shipped

| Item | What landed | Commit |
| --- | --- | --- |
| #7 | "Done" renamed to "New copy" after a successful transfer | `8d2881a` |
| #8 | Paused progress bar dimmed to `muted-foreground` | `5640d03` |
| #9 | `CopyField` confirms with "Copied" for 1.5 s. It also does better than the ask: if the clipboard is blocked it reveals the secret instead, so the value can still be typed | `e749f7f` |
| #10 | Footer prints `v<version>` outright instead of hiding it in a tooltip | `f67c46b` |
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

## 4. #11 — streaming and live view

> Your note: *"stream option, connect, use desktop app — without any device to
> connect to streaming things."*

Read as: let Offload be the thing the camera streams to, with no phone in the
chain. Two different products are hiding in that sentence, and they have
opposite verdicts.

### (a) Webcam / streaming over USB — already exists, don't build

DJI ships this. Per DJI's own support, Pocket 3, Pocket 4 and Pocket 4 Pro go
into webcam mode by cable: power on, connect USB, the camera shows USB mode,
tap Webcam. The Osmo Action line has the same feature, and some models also do
HDMI out.

Once in that mode the camera is a standard UVC device — the operating system
sees it, and OBS, Zoom and QuickTime use it with no help from anyone. **There
is no gap here for Offload to fill.** Anything we built would sit beside a
free, official, already-working path and be worse than it.

### (b) Wireless live view — the real gap, and the hardest thing left

This one is genuinely unserved and it does match the product's whole line:
no cable, no phone. It is also the most expensive thing on this plan.

| Why it is hard | Detail |
| --- | --- |
| A fourth protocol | Today Offload speaks BLE (pairing, keepalive), the UDP datalink (file list) and HTTP with Range (download). A live stream is none of those — it is a separate, undocumented, reverse-engineered video path |
| Already flagged | The launch research called out that full remote control and live preview are *far* harder than media transfer. That judgement still holds |
| Failure is visible | A flaky download retries silently and the person never knows. A flaky stream stutters on screen, in front of them, every time |
| The Wi-Fi lease is load-bearing | The BLE keepalive is what holds the camera's access point open (`ble.rs`, every second). Whether that link survives a sustained video stream on the same AP is unknown and would have to be proven on hardware first |
| Nothing in the engine applies | The ledger, the save folder, copy-once-by-content, "never overwrite", verified-by-size — the whole architecture is about files that land and stay. A stream produces no file and keeps nothing |

### Recommendation

Do not build (a) at all. For (b), the honest options are:

| Option | Shape | When |
| --- | --- | --- |
| **Defer** *(suggested)* | Say "use the USB webcam mode" and spend the effort on the file path, which is the thing nobody else does | Now |
| Narrow spike | A low-rate viewfinder *inside* Offload, purely to confirm you grabbed the right camera and it is awake. Not a streaming product — a connection aid | After the bug list and the live camera re-test |
| Full streaming product | Wireless capture into OBS via a virtual camera | Its own project. Not a #13-sized item, and it changes what Offload is |

The narrow spike is the only version I would argue for, and only once the
transfer path is solid on hardware. Worth deciding which of the three you
mean before any code gets written — they differ by about two orders of
magnitude in effort.

**Sources:** [Using Osmo Series Product as a Webcam](https://support.dji.com/help/content?customId=en-us03400006962&spaceId=34&re=US&lang=en) ·
[DJI Support on webcam mode for Pocket 3 / 4 / 4P](https://x.com/DJISupport/status/2067424656274161783) ·
[Do Osmo series devices support HDMI output?](https://support.dji.com/help/content?customId=en-us03400009851&spaceId=34&re=US&lang=en&documentType=artical&paperDocType=paper)

---

## 5. #14 — the next major focus

**Nobody can currently download Offload, and nobody can pay for it.** Not as a
judgement about polish — as four verified breaks in the chain between a
visitor and a working paid install. The engine is in better shape than the
path to reach it.

### The four breaks

| # | Break | Evidence | Effect |
| --- | --- | --- | --- |
| 1 | Download form is switched off | `Download.svelte:14` — `enabled` needs `mailEndpoint && turnstileSiteKey`; both are `null` in `content.js:375` | The site cannot send anyone an installer. The front door is shut |
| 2 | Neither Worker is deployed | `id = "REPLACE_WITH_KV_NAMESPACE_ID"` in **both** `website/api/wrangler.toml` and `website/api/checkout/wrangler.toml` | No mail service, no checkout. Nothing can be sold |
| 3 | Licence keys cannot be redeemed | `license.rs:23` — `LICENSE_ENDPOINT: Option<&str> = None` | A buyer who receives `OFFL-…` by email is told keys "can't be checked yet" and asked to paste a raw token instead. The thing they were sold does not work |
| 4 | Three layers disagree on the domain | `app.html` canonical → `offload.live`; both wranglers' `SITE_URL`/`ALLOWED_ORIGINS` → `offload-osmo.vercel.app`; `desktop/src/lib/plans.js` → `offload.app` | If the site serves from `offload.live`, the checkout Worker **CORS-rejects its own pricing button with 403**, and the app's "Get a plan" opens a domain that is not yours |

Break 4 is the nastiest, because it only appears once the other three are
fixed and it looks like "checkout is broken" with no obvious cause. Reconcile
the domain *first*, in one pass, before deploying anything.

### Dev focus

| Order | Work | Note |
| --- | --- | --- |
| 1 | Pick the canonical domain and set it in all three places | One decision, three files. Do it before any deploy |
| 2 | Deploy the mail Worker | KV namespace, Resend key, Turnstile secret; then set `mailEndpoint` + `turnstileSiteKey` |
| 3 | Deploy the checkout Worker | KV namespace, Stripe keys, webhook on `/webhook/stripe`, licence signing key from `scripts/licence-keys.mjs` |
| 4 | Set `LICENSE_ENDPOINT` to the deployed Worker | Otherwise step 3 sells a key that cannot be used |
| 5 | Buy the product yourself, with a real card, on a clean machine | The only test that covers all four breaks at once |

The code for all of this already exists and is tested — 7/7 on the checkout
Worker, 7 on the mail Worker. This is deployment and configuration, not
building. It is mostly *your* accounts: Stripe, Resend, Cloudflare, a domain.

### UI focus — the first ten minutes

The matching UI work is the path a stranger walks, which nobody has walked:
install → first camera → first copy → buy → activate. Two points on it are
known-broken and two are dead ends.

| Step | State |
| --- | --- |
| First launch, no camera yet | Handled: Bluetooth permission states are all covered in `CameraPicker` |
| Save folder, before the first transfer | **Bug #3.** Fresh install, `settings()` rejects, dialog renders empty and says nothing. Directly on the critical path |
| Copying | Proven on hardware, once, on one model |
| Finished → cloud offer | Dead end today: "Get a plan" opens the wrong domain |
| Activating a key | Dead end today: see break 3 |

So the UI half of #14 is small and specific: **fix #3, then remove the two
dead ends.** Not new screens — the screens exist. What is missing is that the
path through them terminates somewhere useful.

### What #14 is not

History UI, Google Drive and #11 streaming are all *returning-user* or
*new-capability* work. They matter after someone can obtain and pay for the
app, not before. Deferring them is the point of calling this #14.

---

## 6. Verified open work, not yet numbered

| Thing | Evidence | Why it matters |
| --- | --- | --- |
| History UI | `copy_history` defined at `lib.rs:209` but **absent from `invoke_handler![]`** (`:490–510`) | Dead code today. The branch is named `feat/history-ui` — this is its unfinished purpose. Needs the handler entry, a `native.js` binding, `HistoryPanel.svelte`, and a home (a third tab, or a section in Settings) |
| Google Drive | `cloud-backup` skill, "Adding a provider" | Listed "Soon" on the site and in the add-destination tabs. Blocked on **you**: an OAuth client ID in your own Google Cloud project, plus Google's verification review before arbitrary users can grant Drive scopes. Code is routine (`opendal` has `services-gdrive`); the account work and review timeline are not |
| Live camera re-test | `desktop/CLAUDE.md` | Tabs, Settings and the device art all change the screens around the transfer flow. The last hardware run was 2026-10-13, before any of it |

---

## 7. Suggested order

| Order | Work | Why first |
| --- | --- | --- |
| 0 | **#14, break 4** — settle the domain | Blocks the three deploys and is invisible until they are done |
| 1 | #2, #4, #6 | Three small, self-contained fixes, ~40 min total, no hardware needed |
| 2 | #3 | Highest user impact of the bug list, and it sits on #14's critical path |
| 2b | **#14** deploys, then buy it yourself on a clean machine | The code is written and tested; this is accounts and configuration |
| 3 | Finish the device art | Already started; leaving it uncommitted mid-tree is the worst state for it |
| 4 | #5, #1 | Both want a real Mac and a real camera to confirm |
| 5 | History UI | Finishes what the branch is named for |
| 6 | Website copy catch-up | Cheap, but only worth doing once the new default is settled |
| 7 | Google Drive | Gated on your Google Cloud project, so start the account work early even if the code waits |
| — | #11 streaming | Deliberately unplaced. (a) should not be built; (b) needs a decision on which of the three shapes you mean before it can be ordered at all |

---

## Gaps in this plan

**All thirteen items are now accounted for.** #7–#10 were supplied on
2026-10-25 and each one turned out to be already shipped — I checked the code
rather than trusting the commit subjects, and all four hold.

One thing worth noticing in that: #7–#10 were done some time ago, and nothing
in the repo recorded it. The list lived only in chat transcripts, which is why
four finished items sat on an open backlog and five minutes of reading had to
rediscover them. That is the gap this file is meant to close — **keep it
updated in the repo rather than re-deriving the list later.**

Remaining uncertainty is now only about #11: it is my reading of one sentence
of yours, not a recovered item. If you meant something else by it — capture
straight into an editor, or restreaming footage already copied, say — then
section 4 aims at the wrong target and should be rewritten.

Two more things I could not check from this container, both needing your Mac:

- Anything requiring the packaged app — Bluetooth refuses to start outside a
  signed `.app` on macOS, so every camera-facing screen is unverified.
- The toggle interactions in Settings. Outside Tauri `api.settings()` fails,
  so the switches render disabled and their handlers never run.
