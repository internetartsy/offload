# Offload — work plan (#1–#13)

Draft, 2026-10-25. Branch `feat/history-ui`. Updated 2026-10-25 after `d98a675`, `71e7991`, `851e0ce`.
**Rechecked 2026-11-24 against `main` (`06a1dee`), after #41–#49:** the status
table, §5 (#14), §5b (#15), §5c (#16), §6 and §7.

Every "verified" line below was checked against the code on this branch, not
remembered. All thirteen items are now accounted for.

---

## Where the numbering stands

| # | Item | Status | How I know |
| --- | --- | --- | --- |
| 1 | Traffic-light overlap in the toolbar | Open | Original bug list |
| 2 | `disarm` timeout leaks on destroy | **Done** | `d98a675` |
| 3 | SaveDialog fails on a fresh install | **Done** — lower severity than stated, see §2 | `d98a675` |
| 4 | Filter state carries between jobs | **Done** | `d98a675` |
| 5 | Scan error dropped silently | **Done** — real cause was the capabilities fallback, see §2 | `d98a675` |
| 6 | Scan needs a double-click guard | **Done** | `d98a675` |
| 7 | "Done" button misleading — should read "New copy" | **Done, verified** | `OffloadView.svelte:136` |
| 8 | Paused progress bar same colour as running | **Done, verified** | `OffloadView.svelte:186` |
| 9 | `CopyField` has no copy confirmation | **Done, verified** | `CopyField.svelte:30` |
| 10 | Version number hidden behind hover | **Done, verified** | `App.svelte:147` |
| 11 | Streaming / live view, no phone in the chain | **Open — recommend not building most of it** | Your note, 2026-10-25 |
| 12 | Checkout: Stripe only, drop Razorpay | **Done** | `6897844`, 7/7 worker tests pass |
| 13 | UI: tabs, hero 3D, responsive, settings, cloud, per-model art | **Part done** | `02a4195`, `b2daf8c`, `71b5c61` (wip) |
| 14 | Transfer speed, progress and app response speed | **App side done** — timing, ledger (10×), the whole state pushed to the window on change (no polling), "Check each copy" on by default; finding 4 measured as negligible. Next: your camera's `timing:` line | See §5 (updated 2026-11-24) |
| 15 | Make the app obtainable and payable, incl. a Verify payment button | **Open — blocks any launch.** Break 4 (domain) settled; 1–3 open and waiting on accounts; a new one: the app's "Get a plan" link has no pricing to land on | See [§5b](#5b-15--make-the-app-obtainable-and-payable) (updated 2026-11-24) |
| 16 | In-app feedback routed to Slack | **Built, not deployed.** One-way + optional email (decided 2026-10-27). App: Settings section, preview, redacted log (PR #35). Worker: offload-site PR #9. Needs a Slack webhook + KV, then `FEEDBACK_ENDPOINT` | [§5c](#5c-16--in-app-feedback-routed-to-slack) |
| 17 | Time grouping in the chooser (+ thumbnails) | **Grouping done** (PR #34): shoot-day headings, tick a whole day. Thumbnails still unstarted: the protocol work has never been done | [§5d](#5d-1722--the-2026-10-25-batch) |
| 18 | Mimo-style connect screen | **Reverted from `feat/history-ui`** before merging to main; the work is still in `71b5c61` (and on `feat/ipad-sim`) | Never rendered; needs a look on a Mac with a camera, then re-apply |
| 19 | Storage per camera — how much, from what | **Done** — checked in the installed app against your real ledger | `98fd470`; see §5d |
| 20 | Preview on a TV | **Recommend not building** | [§5d](#5d-1722--the-2026-10-25-batch) |
| 21 | iOS / Android tablet versions | **Claims removed from the site, and deployed**: offload.live says "No tablet build yet" | No tablet app exists in any repo on the account |
| 22 | Agentic repo analysis | **Done, scoped narrowly** (offload-site PR #8): `npm run check:claims` + a `claims` CI job keep the site's platform claims within `claims.json`, and with `APP_REPO_TOKEN` check that against this repo's build matrix. Blocked from running by GitHub billing | [§5d](#5d-1722--the-2026-10-25-batch) |
| 23 | Go-to-market for the first paying customers | **Research plan written** (2026-11-12). LocalSend features decided against. Funnel can't be measured until #15 lands | [§5f](#5f-23--go-to-market-for-the-first-paying-customers) |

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

> **Update, 2026-10-25:** #2–#6 are fixed in `d98a675`. Two corrections to
> what follows:
>
> - **#3 is less severe than stated.** The engine's `settings` command
>   returns a plain `Value`, and `places::load()` falls back to defaults
>   when the file is missing, so it cannot fail on a fresh install. It only
>   rejects outside the app, or after a panic poisons the state lock. The
>   `.catch()` was still worth adding: the dialog was a dead end.
> - **#5's silent drop was next door.** `scan()` surfaced its errors. The
>   real one: when `capabilities()` failed, `App.svelte` fell back to
>   `{bluetooth_permission: "unavailable"}` with no reason, and the picker
>   only shows that panel when a reason exists, so nothing rendered. Verified
>   in a browser, where `capabilities()` always fails.
>
> #3, #4 and #6 need a camera or a running job to show on screen; they are
> verified by build and reading. #1 is still open and still needs a Mac.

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

## 5. #14 — transfer speed and progress

> **Status, 2026-11-24.** Findings 1, 2 and 5 are done; 4 was measured and
> left alone; 3 waits on a measurement from a real camera (order step 3).
> The line numbers below (`job.rs:…`) are from before `job.rs` was split
> into `desktop/src-tauri/core/src/camera/job/` (`mod.rs`, `store.rs`,
> `transfer.rs` …) in #41 and moved into the `offload-core` crate in #42;
> read them as history, not as places to look.

The only number anyone has is **37 MB/s, one model, one run, three clips,
2026-10-13**. Everything below is read from the code; nothing but that one
figure has been measured. So the first task is not an optimisation.

### Finding 1 — the ledger is rewritten in full after every file

> **Done, 2026-10-25.** Measured, then fixed. Benchmark:
> `cargo test --release --test job ledger_cost -- --ignored --nocapture`
> (the 45-file simulated copy into a folder already holding 20,000 entries).
>
> | | Before | After |
> | --- | --- | --- |
> | Time writing the ledger | 1.132 s in 45 writes (~25 ms/file) | 0.114 s in 7 writes |
> | Whole copy | 1.62 s | 0.67 s |
>
> Honest scale: 25 ms/file is small beside a 700 MB clip (~19 s at 37 MB/s),
> so on a typical card this saves seconds, not minutes. It matters for
> photo-heavy cards, slow or network save folders, and old folders.
> Crash window: up to ~2 s of entries; a finished file is still recognised by
> name and size, except one saved under a clash name (`-1`), which would be
> copied again. `a_cancelled_copy_still_records_every_file_it_finished`
> covers the end-of-job write (it fails without it).
>
> **Step 1 (instrument) is also in:** every copy now logs
> `timing: N files, 1.2 GB in 2m 3s 456ms · copying … (MB/s) · ledger … · between files …`
> to `last-connection.log`. **Step 3 needs your camera:** copy a card, then
> read that line. It is the first real per-file and between-file number.

`job.rs:831–844`, `remember()`, called once per completed file:

```rust
let mut ledger = self.read_ledger();                   // full read + full JSON parse
ledger.insert(self.ledger_key(media), entry);
fs::write(&tmp, serde_json::to_string_pretty(…))       // full re-serialise, pretty-printed
fs::rename(&tmp, &path);
```

The ledger holds **every file ever copied into that destination**, and it is
read, parsed, re-serialised and rewritten after each one. That is O(N²) in a
file that grows for the life of the folder.

| Ledger size | Cost per file | Over a 112-clip card |
| --- | --- | --- |
| 100 entries (~12 KB) | negligible | negligible |
| 2 000 entries (~240 KB) | read + parse + pretty-print + write 240 KB | ~27 MB of I/O, 112 parse/serialise cycles |
| 20 000 entries (~2.4 MB) | the same on 2.4 MB | **~270 MB of I/O for nothing** |

This is the one clearly wrong thing in the transfer path. It is also dead
time *between* clips, so it is exactly the gap that makes a 112-file card
feel slower than its MB/s suggests.

**Fix:** the job already reads the ledger once up front (`mark_existing`,
`:871`). Hold it in memory, write back every few files and once at the end,
and drop `to_string_pretty` for `to_string`. Safe to batch, because a crash
cannot lose a finished file: `mark_existing` at `:890` already recognises a
complete copy by size on disk, with no ledger entry needed. The on-disk
format stays byte-compatible with the Python app — only the whitespace and
the write frequency change.

### Finding 2 — verification never runs in production

> **Done, 2026-11-23 (#42).** Decided: a Settings switch, **on by default**.
> "Check each copy" on the Settings tab sets `verify_copies` in
> `settings.json` (`places.rs`, default true); the `start` command copies it
> into `env.verify_checksum`. Checked clips are marked Verified; a clip that
> resumed part-way is saved but can't be hashed whole, and says so. The cost
> (a second read pass, about a second per GB) is stated on the switch.
> Card cleanup now needs a whole-file digest no matter what
> (`may_remove_from_card`, `job/store.rs`, #41): an unverified copy is never
> the only copy.

`verify_checksum` is `false` at `:254`, and `grep` finds it set `true` only
in `tests/job.rs`. Nothing in the UI turns it on. So in real use:

- `whole_file_digest` is always `None`; no copy is ever marked verified
- the extra safety on `cleanup_after_copy` ("verified when verification is
  on") never applies
- the cloud ledger falls back to hashing files itself later

When it *is* on it costs a full second read pass — `sha256_of` at `:805`
re-reads the finished file from disk to compare against the streamed hash.
That is deliberate and correct (it catches a bad write, not just a bad
download), but it roughly doubles read I/O on the copy.

**Decision needed, not a fix:** either expose it as a Settings switch with
the cost stated plainly, or delete the flag.

> **Decided 2026-10-27: a Settings switch.** "Check every copy", off by
> default, cost stated (PR #35). Shipping an integrity feature
that is off and unreachable is the worst of the three options.

### Finding 3 — files are strictly sequential

One file, one HTTP connection, start to finish, then the next. Between any
two clips the wire is idle for: connection setup, the unique-name search
(`:370–383`), folder creation, and the ledger write from Finding 1.

Worth measuring before touching. Parallel downloads from a camera's own
simple HTTP server often do not help and can destabilise the datalink — but
*pipelining* the next request while the current file finishes writing is
cheaper and lower-risk. Do not attempt either until Finding 1 is fixed and
the per-file gap has actually been timed.

### Not a finding — per-chunk locking

The copy loop takes about five mutex locks per 256 KB chunk (`:1069–1094`:
`check`, `file_stopped`, the paused read, the `received` write, `tick_rate`).
At 37 MB/s that is ~150 chunks/s, so ~750 uncontended locks a second —
nanoseconds in total. **Leave it alone.** Noting it here so nobody else
spends an afternoon on it.

### The order

| Order | Work | Why | Status |
| --- | --- | --- | --- |
| 1 | **Instrument.** Per-file wall time, bytes, and the gap between files, into the existing connection log | One data point cannot be optimised against. This turns the rest into evidence | **Done** (the `timing:` line) |
| 2 | Fix the ledger write | The only clearly wrong thing, and it gets worse the longer the app is used | **Done** (10× less ledger time) |
| 3 | Re-measure on the same card | Confirms the fix and sizes what is left | **Open — needs your camera.** Copy a card, read `timing:` in `last-connection.log` |
| 4 | Decide on `verify_checksum` | A product decision, not a performance one | **Done** — on by default, a Settings switch (#42) |
| 5 | Pipelining, only if the timings justify it | Riskiest change to the most load-bearing code | **Open** — waits on step 3 |

Findings 4 and 5 sit beside this list rather than in it — they are window-side
and touch none of the transfer code, so they can be done in parallel by
someone else without conflicting. Finding 5 is the cheapest perceived-speed
win on the page.

### The UI half

"Progress speed" is also how fast progress *feels*, and that is a separate
problem from throughput:

| Thing | State | Worth doing |
| --- | --- | --- |
| Rate smoothing and ETA | Already careful — `eta_seconds` stays `null` until the smoothed rate settles (`:537–542`), so no wild first guess | No change |
| Poll rate | `App.svelte` polls every 400 ms, and the snapshot does more than re-serialise — see **Finding 4** below. It contends for the transfer's own lock | **Done (#42)**: no polling during a copy; the engine pushes each change (Finding 5) |
| What the person sees | Job totals and a bar. The *current* file's own progress and instantaneous speed are only in the file list | Surfacing the current filename and its speed in the header is the cheapest perceived-speed win available |
| The gap between files | Invisible today — the bar simply pauses | Once Finding 1 is fixed, this mostly goes away on its own |

### Finding 4 — the snapshot recomputes immutable data, under the transfer's lock

> **Measured 2026-10-25, not changed.** `cargo test --release --test job
> snapshot_cost -- --ignored --nocapture`: **152 µs per poll** for 45 files
> including serialising (3.4 µs per file), **0.04% of one core** at 2.5
> polls/s. A 1,000-file card would be ~3.4 ms per poll. The analysis below
> is right about *what* is recomputed but wrong about whether it matters, so
> splitting the snapshot (a new window-engine contract) is not worth its
> risk. Also: `st.log` is already capped at 400 lines (`log()`), so that fix
> was never needed.

The "fine at 112 files" judgement above was mine, and reading `snapshot()`
properly changes it. The cost is not serialisation; it is that the poll
**recomputes every derived property of every file** and does so while holding
the lock the download thread needs to record progress.

`job.rs:528` holds `state.lock()` for roughly **nine passes** over the list:
building `files` (calling `info()` on each), filtering `wanted`, five
separate `count()` scans, and two sums.

And `info()` (`manifest.rs:190`) per file, per poll:

| Call | Cost |
| --- | --- |
| `resolution_label(res)` | parses `"3840x2160"`, allocates |
| `orientation(res)` | parses the same string again |
| `category()` | calls `resolution_label` a **third** time, plus `format!("{fps}fps")` and a join |
| `shoot_date()` | splits the filename, parses month and day, formats a new `String` |
| `name()`, `remote_path()`, `ext.clone()`, `resolution.clone()` | four more allocations |

**None of it changes during a transfer.** Resolution, category, shoot date,
name and size are fixed when the card is read. Only `status`, `received`,
`local`, `error` and `verified` move.

On the 112-file card, at 2.5 polls a second: ~280 `info()` calls, ~2,500
discarded allocations and ~840 resolution parses **per second**, every one
returning what it returned last time — and 2.5 lock acquisitions a second,
each ~9 passes long, against the thread writing progress. At 1,000 files it
is ~22,000 allocations a second.

| Fix | Why |
| --- | --- |
| **Split the snapshot.** Compute the immutable half once when the list is read, cache it, poll returns only the five moving fields + totals | Removes nearly all of it. Biggest win |
| **One pass, not nine.** Fold the five `count()` scans, the `wanted` filter and the two sums into one loop | Few lines, ~9× less work under lock |
| **Copy out, then serialise.** Take the small mutable set under the lock, release, build JSON outside | Stops the reader blocking the writer |
| **Cap `st.log`.** `:581` pushes with no truncation; only the last 120 are ever sent | Unbounded growth on a long job |

### Finding 5 — the window is never told anything, it only asks

> **Replaced 2026-11-23 (#42), and wider than the fix below.** Every write
> to the job's state now tells a watcher when its lock is released
> (`StateGuard` in `core/src/camera/job/mod.rs`, `Offload::on_change`), not
> only step and phase changes. `follow()` in `src-tauri/src/lib.rs` sends the
> whole snapshot to the window as `offload://state`, at most 20 times a second
> and only when it changed; `App.svelte` follows it with `followOffload` and
> no longer polls during a copy (`poll` is only for the first read and right
> after the window's own commands). The `offload-changed` event described
> below is gone. Tests: `a_watcher_hears_every_stage_without_polling` and
> `the_window_is_told_about_every_step_and_can_read_it_at_once`
> (`core/tests/job.rs`). Still not seen against a camera.

> **Done 2026-10-25** (superseded by the note above). The engine now emits `offload-changed` on every step
> and phase change (`Offload::on_change`, wired in the `start` command); the
> window fetches the snapshot at once on that event and ignores an older
> answer that arrives after a newer one. The 400 ms timer still runs during
> a copy for the progress bar. Test
> `the_window_is_told_about_every_step_and_can_read_it_at_once` takes a
> snapshot inside every notification, so a notification sent with the
> state lock held would deadlock it. Not yet seen in the packaged app: that
> needs a camera, since the steps it speeds up are pair → join → list.

This is the one the person actually feels, and it is separate from throughput.

Every phase change — pair → approve → joining → listing — can sit up to
**400 ms** before it appears, because the engine has no way to say "something
happened" and the window only finds out on its next scheduled ask. Connection
is all short steps, so that lag is most of the connecting experience.

Tauri 2 can `emit` from the engine. Pushing a throttled event on change makes
phase transitions appear immediately, makes an idle app cost nothing, and
lets the lock be taken on the writer's schedule rather than the reader's.

Order these after Finding 1: the ledger write is a real stall, this is a
perceived one. But Finding 5 is the cheaper of the two and changes how the
app feels during the part people judge it on.

---

## 5b. #15 — make the app obtainable and payable

Was #14 before this section was reassigned; kept because the findings stand.

**Nobody can currently download Offload, and nobody can pay for it.** Not as a
judgement about polish — as four verified breaks in the chain between a
visitor and a working paid install. The engine is in better shape than the
path to reach it.

### The four breaks

> **Status, 2026-11-24.**
>
> | # | Now |
> | --- | --- |
> | 1 | **Open.** `mailEndpoint` and `turnstileSiteKey` are still `null` (offload-site `content.js`); needs the download Worker deployed and a Turnstile site key |
> | 2 | **Open.** All three Workers (download link, checkout, feedback) still have placeholder KV/D1 ids; wrangler isn't logged in on the Mac; keys (Resend, Turnstile, Stripe, Slack) not made |
> | 3 | **Open.** `LICENSE_ENDPOINT` is still `None` (`core/src/license.rs`) |
> | 4 | **Settled.** Canonical, both Workers' `ALLOWED_ORIGINS`/`SITE_URL` and the app's `PRICING_URL` are all `offload.live` (download Worker fixed in offload-site#17) |
>
> **New, break 5:** the app's "Get a plan" opens `https://offload.live/#pricing`
> (`desktop/src/lib/plans.js`), but the live page is the short one
> (`+page.svelte` renders `simple`, not `Pricing.svelte`), so there is no
> `#pricing` to land on. Either put a pricing block on the live page or point
> the link somewhere that exists, before anyone can pay.

| # | Break | Evidence | Effect |
| --- | --- | --- | --- |
| 1 | Download form is switched off | `Download.svelte:14` — `enabled` needs `mailEndpoint && turnstileSiteKey`; both are `null` in `content.js:375` | The site cannot send anyone an installer. The front door is shut |
| 2 | Neither Worker is deployed | `id = "REPLACE_WITH_KV_NAMESPACE_ID"` in **both** `api/wrangler.toml` and `api/checkout/wrangler.toml` (in offload-site) | No mail service, no checkout. Nothing can be sold |
| 3 | Licence keys cannot be redeemed | `license.rs:23` — `LICENSE_ENDPOINT: Option<&str> = None` | A buyer who receives `OFFL-…` by email is told keys "can't be checked yet" and asked to paste a raw token instead. The thing they were sold does not work |
| 4 | Three layers disagree on the domain | `app.html` canonical → `offload.live`; both wranglers' `SITE_URL`/`ALLOWED_ORIGINS` → `offload-osmo.vercel.app`; `desktop/src/lib/plans.js` → `offload.app` | If the site serves from `offload.live`, the checkout Worker **CORS-rejects its own pricing button with 403**, and the app's "Get a plan" opens a domain that is not yours |

> **Update, 2026-10-25 — break 4 resolved.** First onto `offload-osmo.vercel.app`
> (`71e7991`), then switched to **`offload.live`** everywhere (`6adf6f5`,
> offload-site#5); both Workers allow `offload.live` and `www.offload.live`. Worse than described above: `offload.app` is
> **another company's product** ("Offload – Simple and safe file transfer",
> memory card → computer), so the app's "Get a plan" button was sending
> buyers to a same-named product in the same space. Worth knowing before
> launch, for the name as much as the link. `offload.live` still serves the
> site; its canonical tags now point at the vercel.app address.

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

So the UI half of #15 is small and specific: **fix #3, then remove the two
dead ends.** Not new screens — the screens exist. What is missing is that the
path through them terminates somewhere useful.

### Verify payment — the button, and the one way to build it safely

Today the only way into the app is the `OFFL-…` key from the confirmation
email: buy in a browser, find the email, copy the key, paste it into the app.
Every one of those steps can fail, and break 3 means the paste does not work
at all yet.

A **Verify payment** button removes the email from the path: buy, come back to
the app, press it, the licence arrives. What matters is *how the app proves
the purchase is its own*, and only one of the obvious designs is safe.

| Design | Verdict |
| --- | --- |
| Ask for the email used at checkout, look the licence up by it | **Never do this.** Anyone could type any address and be handed that person's licence token. It is account takeover by typing |
| App generates a nonce, passes it through checkout, polls for the licence against it | **This one.** The nonce is unguessable and held only by the app that started the purchase, so possession is the proof |
| Emailed magic link back into the app | Works, but needs a URL scheme handler and still depends on email arriving |

The second design mostly exists already. `startCheckout` (`checkout.js:81`)
mints `orderRef = ord_<16 random>` and sends it to Stripe as
`client_reference_id`; `fulfil` writes `fulfilled: <licence key>` back onto
the stored order record. So the missing pieces are small:

| Piece | Work |
| --- | --- |
| Worker: `POST /licence/by-ref {ref}` | Look up `order:*:<orderId>` by `orderRef`, return the signed token if `fulfilled` is set, `404` if not yet paid. Reuse `signLicence` |
| App: start the purchase itself | Today "Get a plan" just opens a web page, so the app never learns an `orderRef`. It needs to call `/checkout` with its own nonce and open the returned Stripe URL |
| App: the button | Poll `/licence/by-ref` on press — not on a timer. "Waiting for payment" until it returns, then save the token |

Three constraints, none optional:

- **The ref is a bearer credential.** Unguessable (it already is), rate
  limited (`IP_LIMITER` already covers `/licence`), and never written to the
  connection log — the cloud-backup skill's rule against logging URLs that
  carry tokens applies here too.
- **Still verify offline.** The returned token is checked against
  `PUBLIC_KEY` exactly as a pasted one is. The button changes how the token
  is *fetched*, never how it is *trusted*.
- **Keep key entry.** It is the fallback when someone buys on their phone,
  reinstalls, or moves to a second machine. The button is the fast path, not
  the only one.

**Buildable before any deploy:** the Worker half can be written and tested
now — `checkout.test.mjs` runs against fake KV, Stripe and Resend with real
signatures, so `/licence/by-ref` gets a test like everything else. The app
half needs a deployed URL to be worth wiring.

### What #15 is not

History UI, Google Drive and #11 streaming are all *returning-user* or
*new-capability* work. They matter after someone can obtain and pay for the
app, not before. Deferring them is the point of calling this #15.

---

## 5c. #16 — in-app feedback, routed to Slack

> **Status, 2026-11-24.** `FeedbackDialog.svelte` exists (footer → Feedback),
> but `FEEDBACK_EMAIL` and `ISSUES_URL` are both `null`, so its only working
> button is **Copy Details**; there is no way to send. (GitHub Issues wouldn't
> do as a target anyway: `internetartsy/offload` is private.) What it copies is
> version, platform and Bluetooth state only: no log, no app state, so the
> privacy rules below aren't broken today. They apply the moment a log is
> attached. The feedback Worker (`offload-site/api/feedback/`) is written but
> not deployed, and nothing in the app calls it.

A way for someone to say "this didn't work" from inside the app, landing
where you will see it. Two things decide whether this is a day's work or a
standing commitment, and one of them is a privacy problem worth getting right
before any code.

### Never put the Slack webhook in the app

A shipped `.app` can be opened and read. A webhook URL compiled into it is
extractable, and from then on anyone can post into your Slack as fast as they
like. This is the same rule the repo already follows for the licence signing
key and cloud passwords: **the secret lives in a Worker, never in the binary.**

You have built this exact shape twice already:

```
app  ──►  feedback Worker (holds SLACK_WEBHOOK)  ──►  Slack
```

offload-site's `api/download-link.js` is the template — origin check, rate limit,
size cap, fails closed when unconfigured.

### Abuse control differs from the mail Worker

The mail Worker leans on an `Origin` header and a Turnstile token. A desktop
app has neither: there is no origin, and putting a CAPTCHA in front of a bug
report is a good way never to receive one. Replace them with:

| Control | How |
| --- | --- |
| Per-IP | The existing `IP_LIMITER` binding pattern, as both Workers already use |
| Per-install | An anonymous install id generated on first run, with a daily cap in KV — the same shape as `PER_RECIPIENT_PER_DAY` |
| Size | Cap the body. The existing Workers use 4 KB and 64 KB |

### The privacy problem — read this before attaching logs

What a support message is *worth* is the technical log. What the log contains
needs checking first.

| Thing | State | Verdict |
| --- | --- | --- |
| Wi-Fi password in the log | **Not logged directly.** `join_and_wait` (`wifi.rs:241–250`) logs attempt numbers and `last_error`, not the credential | Good, but see below |
| `last_error` | Unsanitised text from `networksetup` / `nmcli` / `netsh`, which are invoked **with the password as an argument** (`wifi.rs:118, 128`) | **Redact before sending.** No guarantee across OS versions and locales that a failure never echoes its own command line |
| Network identifiers | The log records this computer's Wi-Fi address and router (`wifi.rs:250–253`) | Strip or truncate |
| File paths | `destination` and each file's `local` path start with the person's home folder, so they carry their real name | Replace the home prefix with `~` |
| App state | `snapshot()` carries `wifi.password` outright (`job.rs:549`), and `CopyField` displays it | **Never attach app state.** Only the redacted log file |

So the rule: **attach the log, never the state; redact it first; show the
person the exact text being sent and make attaching it their choice.** A
transfer app that quietly uploaded the user's camera Wi-Fi password to a Slack
channel would be a genuinely bad failure, and it is one line of carelessness
away.

### One-way or two-way — pick deliberately

| Shape | Build | Reality |
| --- | --- | --- |
| **One-way → Slack webhook** | ~a day. Worker posts a formatted message | You see every report. No reply path |
| **One-way + reply by email** *(suggested)* | ~a day and a half. Optional email field, Slack thread per report, you reply by mail | 90% of the value. No new surface in the app, and nobody has to be watching |
| **Two-way chat in-app** | Slack app with Events API, thread ↔ install mapping in KV, and the app polling for replies — there is no way to push to a desktop app otherwise | A staffing commitment, not a feature. An unanswered chat widget is worse than none |

For a one-person product the middle row is the right call. It can become
two-way later without changing the Worker's shape.

### Order

| Order | Work | Note |
| --- | --- | --- |
| 1 | Redaction helper + tests | Pure function over log text. Testable with no network, and needed whatever the transport |
| 2 | Feedback Worker | Copy `download-link.js`, swap Resend for the Slack webhook, keep fail-closed |
| 3 | Settings panel entry | A text box, an optional email, a checkbox to attach the redacted log, and a preview of exactly what goes |
| 4 | Decide two-way later | Only once there is enough traffic to justify someone watching |

**Dependency:** this wants the Worker deployment story from #15 anyway, so
doing #15 first means the fourth Worker costs nothing extra to ship.

---

## 5d. #17–#22 — the 2026-10-25 batch

Two items arrived numbered #21. Taken here as **#21 tablet versions** and
**#22 agentic repo analysis**; renumber if you meant otherwise.

### ⚠️ Found while checking #21 — the site sells two platforms the repo does not contain

This is the most serious thing in this batch, so it goes first.

`content.js:105–106` marks iPad and Android tablets **Supported**, green,
present tense:

> "Native iPadOS app. **Connects over Bluetooth and copies over the camera's
> Wi-Fi.**"

The repository has no iPad or Android app that pairs with a camera.

Meanwhile Windows and Ubuntu, which genuinely do build from the existing
Tauri codebase (`npm run installers`), are marked "soon".

| Platform | Site says | Repo says |
| --- | --- | --- |
| iPad | Supported — connects over Bluetooth | No such app |
| Android tablets | Supported — connects over Bluetooth | No such app |
| Windows | Soon | Builds today |
| Ubuntu | Soon | Builds today |

The hero (`:17`) and the proof stat (`:25`) repeat the claim. It is backwards
in both directions, and unlike a roadmap slip this is a statement to people
about what they are paying for.

**Caveat:** I can only see this repo. If the tablet apps live in a separate
one, the claim may be true and I simply cannot see it — but then nothing here
can build or test them either.

**Do this before any launch**, ahead of the rest of this batch. It also
explains why nobody caught it: break #1 means nobody can download anything,
so no one has tried.

### #17 — preview before choosing, and clips grouped by time

Splits cleanly into one cheap half and one expensive half.

| Half | State | Verdict |
| --- | --- | --- |
| **Group by time** (Today / Yesterday / This week / This month) | `shoot_date()` already exists (`manifest.rs:160`) and already drives the date folders | **Cheap and worth doing.** Pure UI over data the app has. The chooser currently filters by resolution and fps but not by when |
| **Thumbnails** | `grep` for thumb / preview / jpeg / screennail across `camera/` returns **nothing**. The protocol work has never been done | **Expensive.** New reverse-engineering, and then 112 thumbnail fetches competing with the transfer for the camera's own Wi-Fi |

Do the grouping now. Treat thumbnails as their own investigation: first
establish whether the DUML media list even exposes a thumbnail handle, before
any UI is designed around it.

### #18 — the Mimo connect screen as reference

**I cannot watch the video.** I can read a page's text, not its frames, so I
have not seen 01:05–01:06 and will not pretend to.

What I can say: this is the same idea as the per-model connect art already
started in `71b5c61` (`DeviceArt.svelte`) — six families drawn as original
geometry, wired into the picker and the connect screen. That work is
committed as `wip` precisely because the drawings have never been rendered.

Most useful thing you can do: screenshot that frame and attach it. Then the
existing component can be judged against it directly.

### #19 — storage: how much, and which camera made it

> **Done, 2026-10-25 (`98fd470`).** "Copied by Offload" in Settings: total,
> per camera (with months shot), per save folder. Checked in the installed
> app against an independent count of this Mac's ledger: 22 clips, 2.2 GB,
> Osmo Pocket 4 Pro, Oct 2026 2.1 GB / Sep 2026 64.8 MB — all matched.
> Two corrections to the plan below: `copy_history` read folders through
> `recent()`, which **drops a drive that isn't connected**, so copies on
> `/Volumes/artsymedia` would have silently vanished from the totals; the
> panel now lists such a folder as "not connected, so not counted". And the
> ledger has no copy date, so "over time" is by **month shot**, from the
> filename.

**Most of this is already computed and simply unreachable.**

`copy_history` (`lib.rs:209`) walks the ledger in every recent save folder,
where each entry is `{local, bytes, sha256}` keyed by `CameraModel|path`, and
folds it per camera per folder. So "how many GB, from which device" is
already there — it is the same dead command from §6 that is missing from
`invoke_handler![]`.

| Step | Work |
| --- | --- |
| Register `copy_history` | One line |
| `native.js` binding | One line |
| A panel: total per camera, per folder, over time | The actual work, and it is ordinary UI |

Best value-per-effort in this batch, and it finally gives the branch its name
back. Caveat: the ledger records what *Offload* copied there, not everything
in the folder, so the panel must say "copied by Offload", not "disk used".

### #20 — preview on a TV

**I would not build this.** Once clips are local, this is a solved problem:
VLC, Infuse, Plex and the TV's own file browser all do it, and do it better
than a transfer app would.

The cost is also real — AirPlay, Chromecast and DLNA are three separate
stacks, none pleasant from Tauri, and it drags the app from "get files onto
your computer safely" into being a media server, competing with mature
software on their ground.

If the underlying wish is "check the clip came over fine", that is a much
smaller feature: open the file in the system player from the finished list.
`api.reveal()` already does the neighbouring thing.

### #21 — iOS / Android versions

See the warning above: the check turns out to be a correctness problem in
what is being advertised, not a version bump. Settle what those apps *are*
first, then decide what the site should say.

### #22 — agentic repo analysis

Reasonable, with one caution: this repo already has the high-leverage version
of it — `CLAUDE.md` at root and per folder, plus skills (`offload-desktop`,
`cloud-backup`). Those shape every session already. A CI
agent re-deriving the same context on each run adds cost and noise.

Scope it to something a human reliably misses instead. The obvious candidate
is sitting right here: **a check that the website's claims match the repo.**
A job comparing `content.js` platform statuses against what actually builds
would have caught the iPad claim months ago, and it is a cheap, specific,
low-noise check rather than "review everything".

---

## 5e. The name

`offload.app` is another company's product, "Offload – Simple and safe file
transfer", which moves photos and videos from memory cards to a computer:
the same name in the same space. **Decided 2026-10-27: keep "Offload" for
now.** Revisit before spending on marketing; a later rename touches the
visible name, site, domain and screens, but can leave the bundle id
`app.offload.desktop` alone so settings, pairing and licences carry over.

## 5f. #23 — go-to-market for the first paying customers

Written 2026-11-12, from the state of both repos that day. The goal: find out
whether the current positioning ("no cable, no phone, no cloud") wins paying
customers, and who the first 100–200 should be, before spending more build
time on reach.

### Decided: no LocalSend features

LocalSend (free, open source, 8M+ downloads, all five platforms) already owns
"send any file between my devices over local Wi-Fi". Copying its features
would mean competing with free on its own ground, and would blur Offload into
a general file mover. **Decided 2026-11-12: not building them.** For the next
100–200 paying users they would add little: the customer below has a DJI
camera that Offload reaches directly, with no phone involved. The two ideas
worth taking are camera-path improvements, not LocalSend features, and belong
in #14: parallel transfers, and auto-accepting a camera already approved.

### Market check (Reddit, searched 2026-11-12)

| Found | What it means |
| --- | --- |
| **Pocket File Manager**: free, Mac App Store, no account; copies from Pocket 3/4/4P over the camera's Wi-Fi. You join the camera's network yourself. Pocket line only | A free app already does the basic job on a Mac. **It weakens Option A** (paying for copying) unless Offload's extras are worth paying for: pairing and joining done for you, Action and Nano support, sorting, resume, verify. Little response so far (9 points, 5 comments) |
| **Pocket+** (webcam control): $14.99/yr or $39.99 lifetime; 350 downloads; 41 points and 52 comments in r/osmopocket; "Developer ID signed and notarized" in its trust line | Developer posts that say who you are are welcome. Mac Osmo owners do pay for apps. A price benchmark, and confirmation that signing is expected |
| Pain in their own words: *"hate that you have to plug it in… so slow"*, *"wirelessly WITHOUT MY PHONE"* | Assumption 1 has real signal; the interviews confirm how often and how much |
| One Action 5 Pro owner reports ~32 MB/s over the cable | Offload's 37 MB/s (one run) may be comparable to the cable; don't claim "faster" from two single reports |
| Many people asking use Windows PCs | Real Windows demand, which can't be served until a camera has copied on Windows |

Drafts and script: [`docs/gtm/reddit-posts.md`](gtm/reddit-posts.md),
[`docs/gtm/interview-script.md`](gtm/interview-script.md).

### The funnel as it stands (checked 2026-11-12)

| Stage | State | Effect on GTM |
| --- | --- | --- |
| Hear about it | Reddit and X, an audience of about 52 | Enough for conversations, not for statistics (see below) |
| Visit the site | Live; claims checked by CI (`check:claims`) | Works |
| Get the download | Name-and-email pop-up (offload-site #13); Mac, Windows as early access | **Broken:** the Workers aren't deployed (3 KV ids and 1 D1 id are still `REPLACE_WITH_…`) |
| Install | Built and signed with a self-signed certificate only | **Gatekeeper warns** on every Mac; non-technical creators will stop here. Needs an Apple Developer ID and notarisation before a paid launch |
| First copy | Verified once: Osmo Pocket 4 Pro on a Mac (2026-10-13) | The single proof point. Windows and Ubuntu build but have never copied from a camera, so the site rightly says "soon" |
| Day 31 | The free trial is "first month"; the site doesn't say what happens next | **Undefined.** A buyer can't tell what stops working |
| Pay | Stripe checkout built and tested; not deployed | **Broken** until #15 |

**Implication:** the funnel can't yet be measured past "visited the site".
Fixing #15 (deploys, Developer ID, `LICENSE_ENDPOINT`) comes before any reach
push; otherwise posts drive people into a dead end, and the first impression
is a broken download.

### Who to sell to first (hypothesis)

**A Mac user with a DJI Osmo camera (Pocket 3, 4, 4 Pro, Action 4–6) who
edits on that same Mac and shoots several times a week**: a vlogger, a travel
shooter, or a small crew's editor.

Why this narrow: it is the only path verified end to end, it is where the
product's headline ("no phone") is literally true, and the job is concrete:
*"When a shoot ends, I want today's clips on my editing Mac, sorted, without
Mimo or a cable, so I can start cutting tonight."*

Not yet: Windows and Ubuntu users (unverified on cameras; offer them early
access, not a paid plan), and non-DJI cameras (phone route only). Win the
narrow segment first; widen once the paid path works there.

### The pricing question

Today money buys **only cloud backup** to the person's own NAS, Nextcloud or
S3. Copying from the camera, the reason anyone installs Offload, is the same
on every plan. That may mean charging for the feature the first customer
needs least: a solo vlogger often has no NAS.

| Option | Shape | Who pays |
| --- | --- | --- |
| A | Free month, then pay for Offload itself; backup included | Everyone who keeps using it; matches the job |
| B | Copying stays free; pay for backup (today's model) | A smaller, more technical group: crews and pros with storage |

Don't pick from opinion: the interviews below decide it. Factor in the free
Pocket File Manager (market check above): with a free app copying
Pocket footage, Option A only works if what Offload adds is clearly worth
paying for. Either way, **say on
the pricing page what happens on day 31.**

### Using the 52-person audience

What it **can** do: give 8–10 real conversations, find 5–10 beta testers with
a DJI camera and a Mac, and show which way of describing the problem gets
replies. What it **can't** do: tell you what the market wants by vote. Fifty
people is too few, self-selected, and mostly not yet customers, so a poll
mostly measures who answers polls. Use it to recruit and to listen, not to
decide.

**Posts (Reddit, X):** lead with the problem, not the product. For example, a
short clip of clips landing on a Mac straight from an Osmo, sorted, with no
phone and no cable: "how do you get footage off your Osmo at the end of a
shoot?" Read each subreddit's self-promotion rules first (r/dji, r/osmopocket,
r/OsmoAction, r/vlogging, r/videography); several allow it only in set
threads. Measure replies that describe a current workflow, DMs, and sign-ups,
not likes.

**Interview script (20 minutes, past behaviour only).** The full version,
with recruiting message, screener, probes, notes template and how to read the
results, is in [`docs/gtm/interview-script.md`](gtm/interview-script.md):

1. Walk me through the last time you got footage off your camera. What did
   you use, how long did it take, what annoyed you?
2. How often does that happen in a normal week?
3. What have you tried to make it better? (Mimo, a cable, a card reader,
   LocalSend, cloud?) Why did you stop?
4. Where does the footage live afterwards, and is it backed up? How?
5. Have you paid for anything to do with this? What, and how much?

Avoid "would you pay for…": people say yes and then don't. Question 5 and
real payment (below) are the evidence.

### Assumptions, riskiest first

| # | Assumption | Test | Passes if |
| --- | --- | --- | --- |
| 1 | DJI-on-Mac creators feel this pain often enough to switch | 8 interviews from the audience | At least 5 describe the pain unprompted, from the last two weeks |
| 2 | They'll pay, and we know for what (copying or backup) | Interview question 5; then a founder price with **real payment** once checkout is live | At least 10 of the first 50 who copy successfully pay within 30 days |
| 3 | The first copy works on their camera without help | Closed beta: 5–10 testers, watched over a call | At least 80% copy their first clip within 10 minutes |
| 4 | The Gatekeeper warning blocks installs | Count beta testers who stall at install | If more than 1 in 5 stall: Developer ID before any paid launch (likely regardless) |
| 5 | The name holds up | Trademark and store search for "Offload" in software and cameras (see §5e) | Nothing blocking before money goes into marketing |

### What to measure, privacy-first

No tracking in the app, in keeping with its own promise. The counts come from
places that already exist:

| Step | Source |
| --- | --- |
| Visits | Vercel analytics on the site |
| Download requests | The pop-up's own records (D1, once deployed) |
| First copy worked | Ask: a follow-up email, and the in-app feedback button (#16) |
| Trial to paid | Stripe |
| What broke | Feedback reports in Slack (#16, once its Worker is deployed) |

### Order

| Order | Step | Why then |
| --- | --- | --- |
| 1 | Interviews and problem posts, now | Cost nothing, need nothing deployed, and decide the pricing question |
| 2 | Fix the funnel: #15 deploys, Developer ID and notarisation, day-31 wording | Nothing past "visited" can be measured until then |
| 3 | Closed beta, 5–10 testers from the audience | Proves assumption 3 on cameras other than the one Pocket 4 Pro |
| 4 | Paid launch to the first 100, DJI on Mac only | Assumption 2 with real money |
| 5 | Widen: Windows once a camera copies there, then Ubuntu | Only after the narrow segment pays |

## 6. Verified open work, not yet numbered

> **Updated 2026-11-24.** The three original rows were rechecked against
> `main` (`82db78b`): History UI is done, Google Drive is built but still
> blocked on the Google account, and the live camera re-test is still the
> biggest gap. The rows after them were found while merging #41–#48.

| Thing | Evidence | Why it matters |
| --- | --- | --- |
| History UI | **Done.** `copy_history` is registered (`src-tauri/src/lib.rs`), `copyHistory` is in `native.js`, and `HistoryPanel.svelte` sits on the Settings tab | Nothing left; kept here so the row isn't rediscovered |
| Google Drive | **Built, not usable yet** (#45): `core/src/cloud/gdrive.rs`, our own client rather than opendal's (which has Google's addresses built in and sends a file in one request). 9 tests against a stand-in Drive | Still blocked on **you**: an OAuth client ("Desktop app") in your Google Cloud project, the `GOOGLE_CLIENT_ID` / `GOOGLE_CLIENT_SECRET` repo secrets, and Google's verification before users outside the test list can sign in. Until then the app says Drive isn't in this build. Never run against Google |
| Live camera re-test | `desktop/CLAUDE.md`; last hardware run 2026-10-13 | Far more has changed since: the engine is its own crate, the job is split into stages, "Check each copy" is on by default (a second read pass), the ledger is batched and the window is pushed every change. None of it has run against a camera. Also gives #14 its `timing:` line |
| GoPro on a real camera | `camera/gopro.rs`, `gopro_ble.rs` (#44); off unless `experimental_gopro` is set | Built and tested only against a stand-in. Steps to try one are in `desktop/CLAUDE.md` → "GoPro". The site says "switched off until it has copied from a real GoPro" |
| The phone route | `support.rs`: 27 bodies are `Route::Phone` (Insta360, Osmo 360, AKASO, SJCAM, IZI, Canon …) | Not in Offload 2.0; every one of those cameras is "coming soon" until it is. The biggest coverage gap |
| Insta360 GO / Luna names | `support.rs` `INSTA360` | The GO Ultra, GO 3S and Luna Ultra keys are a guess at the advertised name; capture one advert each |
| Update backups live in Caches | **Fixed (#49).** `update-local.sh` now zips the app and the data folder to `~/.offload/backups` and won't run while Offload is open | AppCleaner empties Caches with the app's data, so the backups vanished exactly when needed (2026-10-27, and again 2026-11-24, when the installed app was removed and settings, pairing and licence were lost) |
| CI can't store installers | 52 artifacts, 1.86 GB; Windows and Ubuntu jobs fail at `upload-artifact` ("storage quota has been hit") | The builds pass, but no installer comes out of CI. Delete old artifacts or shorten their retention |
| Releases unsigned | No repository secrets set (`build.yml` lists them) | A `v*` tag refuses to publish without the Apple (Developer ID + notarization) and `TAURI_SIGNING_PRIVATE_KEY` secrets. Needs an Apple Developer account |
| Workers not deployed | `offload-site/api/**/wrangler.toml`: KV/D1 ids are placeholders; wrangler not logged in | The download-link, checkout and feedback Workers need your Cloudflare login and keys (Resend, Turnstile, Stripe, Slack). The download Worker now accepts offload.live (offload-site#17) |

---

## 7. Suggested order

| Order | Work | Why first |
| --- | --- | --- |
| 0 | ~~**#14, break 4** — settle the domain~~ | **Done**: everything says `offload.live` (§5b) |
| 1 | ~~#2, #4, #6~~ | **Done** (`d98a675`) |
| 2 | ~~#3~~ | **Done** (`d98a675`) |
| 2b | **#15** deploys (Workers, keys, `LICENSE_ENDPOINT`, a pricing block on the live page), then buy it yourself on a clean machine | The code is written and tested; this is accounts and configuration. Now the top of the list |
| 3 | Device art | Taken out of `main` before merging (`a3e3afc`); the drawings are still in `71b5c61` and on `feat/ipad-sim`. Needs a look on a real screen before it goes back |
| 4 | #1, and the **live camera re-test** (§6) | #5 is done; #1 and everything since 2026-10-13 want a real Mac and a real camera |
| 5 | ~~History UI~~ | Done (see §6) |
| 6 | ~~Website copy catch-up~~ | **Done** for cameras and platforms (offload-site#16, #19, deployed) |
| 7 | Google Drive | Code done (#45); gated on your Google Cloud project, so start the account work now |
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
