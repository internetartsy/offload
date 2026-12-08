# Decisions

Append-only. The things a new session would otherwise re-derive, get wrong, or
undo. Newest first. One entry per decision, with the date and *why* — the why
is the part that stops it being reversed by accident.

Read this at the start of a session that touches the app. Add an entry when a
decision is made that outlives the task: a trap found, a fix rejected, a
convention settled. Do not record what the code already says plainly, and do
not record task progress — that is what PRs are for.

## 2026-12-09

- **What a paid plan buys changed: the free plan now has a monthly copy cap,
  and "Check each copy" became paid.** Free: copy up to
  `usage::FREE_CLIPS_PER_MONTH` (**30**) clips a calendar month, sorted, with
  pause and resume. Paid: unlimited copying, Check each copy (verify), card
  cleanup, and cloud backup. *Why 30, and why these four:* the free tier has to
  be useful enough that a casual user offloading a small shoot never pays, yet
  tight enough that a working creator — whose cards hold dozens of clips per
  session — meets it within a shoot or two. 30 is one comfortable small shoot a
  month. The paid set is exactly the four features that cost the user nothing to
  gate and clearly add value: the three that already existed (verify, cleanup,
  cloud) plus removing the cap. Sorting and pause/resume stay free because they
  are table stakes, not a reason to pay. Change the number in one place
  (`usage::FREE_CLIPS_PER_MONTH`); the UI reads it, never hard-codes it.
- **The monthly count lives in `<data>/usage.json`, by UTC calendar month —
  never in the save folder's copy ledger.** The ledger
  (`.osmorelay-copied.json`) answers "does this destination already hold this
  file?" so a copy is never fetched twice; it is per-destination, lives in the
  footage folder, and the person may move or delete it. The cap needs a count
  that is per-install, survives a changed save folder, and is nobody's footage.
  So `usage.rs` keeps its own tiny file. The reset is lazy: a stored count from
  an earlier month reads as zero, so there is no scheduler to run. The month is
  UTC, not local, so the boundary is identical on every machine and the reset
  test is deterministic; a few hours' skew at month-end on a free counter is not
  worth a time-zone dependency (the crate deliberately has no `chrono`).
- **The cap stops the job *between* files, never mid-copy.** The free check runs
  at the top of the transfer loop (`job/transfer.rs`): if the month is at the
  cap and files are still queued, the rest are marked stopped (with why) and the
  job ends with the limit flagged in the snapshot. A file already downloading is
  never interrupted — a half-written `.part` must never be left looking like a
  cap decision. Each finished fetch bumps the count once; skips and resumes do
  not (they are not freshly copied bytes). The paid/dev gate is applied once, in
  `start` (`lib.rs`), by setting `env.free_cap`; the engine itself only sees a
  cap or no cap, which keeps it testable with temp folders (CLAUDE.md rule 2).
- **`license::plan_allows(&result, Feature)` is the one place that reads the
  license result into a yes/no, and it does not touch the Ed25519 check.** The
  offline signature + end-date verification in `license::verify`/`current` is
  unchanged; `plan_allows` only maps its `Ok`/`Err` onto the four `Feature`s,
  all of which unlock together with any running licence. `license::allows(dir,
  f)` adds the development-build override (debug builds unlock everything, like
  `cloud::plan`), so the free-plan UI and cap are invisible in a dev or locally
  licensed build and are exercised by tests, not by eye. Keep new paid features
  going through `Feature` + `plan_allows`; don't scatter `license.is_ok()`.

## 2026-12-07

- **Settings is a curated camera list, not the entire engine catalogue.**
  It shows the nine requested DJI Osmo bodies and five GoPros (coming soon).
  Filter the engine's entries for presentation; do not remove detection or
  unsupported-camera explanations just to hide a model from Settings.

## 2026-11-07

- **`test = true` under `[lib]` does nothing. Don't add it back.** It was once
  added on the belief that `cargo test` skipped the `src/` unit tests. It does
  not: `crate-type` lists `rlib`, which keeps the test harness. Verified —
  `cargo test --lib` runs the full set without it.
- **A Tauri plugin's Rust crate and its npm package must match on
  major/minor.** `tauri build` refuses to start otherwise, and neither
  `cargo test` nor `cargo audit` catches it. Bumping `tauri-plugin-*` in
  `Cargo.toml` means bumping `@tauri-apps/plugin-*` in `desktop/package.json`
  in the same commit. This broke a green Ubuntu build once.
- **`zip` is pinned through `tauri-plugin-updater`.** The 7.5-high
  RUSTSEC-2026-0429 needed `zip >= 9`, which only arrived with updater
  `2.14.1`; the lockfile alone could not move it. If an advisory names a crate
  we do not depend on directly, look for the plugin that pins it.
- **`Path::join` does not rewrite separators inside the string it is given.**
  `root.join("a/b/c")` yields mixed separators on Windows. Build paths
  component by component, especially in tests that compare paths as strings.
- **A just-closed loopback port does not reliably report
  `ConnectionRefused`** — Windows may time out instead. Test the error-kind
  decision directly (`refusal_means_present`), not through a socket. And do
  not widen the rule to accept `TimedOut`: a timeout is what an absent camera
  looks like.
- **`macos-14` cancelling in ~1s with no logs is an account runner limit**,
  not a code failure. It reproduces identically on unrelated diffs with
  `fail-fast: false` and no `concurrency` block. Don't chase it in the repo.
- **The product site is `internetartsy/offload-site`.** `website/` was deleted
  from this repo on this date. Before deleting it, three changes that existed
  only here were ported over (the per-model download email, the model-name
  sanitiser, Osmo Action 2/3 in the camera list). **The Vercel project still
  points at this repo and must be repointed** at offload-site with root `/`.
- **`--card` means different things in the two repos, on purpose.** `#f4f5f6`
  here (a card on a white window), `#ffffff` on the site (a card on warm
  paper). Do not "sync" them. See `desktop/DESIGN.md`.
- **Appearance follows the clock and is not a setting** (`daynight.js`). There
  is no stored preference to honour; adding one is a product decision, not a
  tidy-up.

## 2026-10-13

- **Paired but no Wi-Fi details after 45s is a failure, not a hang**
  (`NO_WIFI_DETAILS_AFTER`). The AP switch is written
  `WithoutResponse`, so a dropped frame is silent; the session reports the
  last mode it read instead of spinning on telemetry.
