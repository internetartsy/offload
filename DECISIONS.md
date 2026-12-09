# Decisions

Append-only. The things a new session would otherwise re-derive, get wrong, or
undo. Newest first. One entry per decision, with the date and *why* — the why
is the part that stops it being reversed by accident.

Read this at the start of a session that touches the app. Add an entry when a
decision is made that outlives the task: a trap found, a fix rejected, a
convention settled. Do not record what the code already says plainly, and do
not record task progress — that is what PRs are for.

## 2026-12-09

- **The login gate is off by default (`require_login`, hand-set), and stays off
  until the auth Worker exists.** A session can only be issued by the Worker
  (`api/auth` in offload-site, not built yet), so a default-on gate would lock
  everyone out of a build where sign-in cannot complete. Turn it on by hand in
  settings.json, exactly like `experimental_gopro`. Don't make it default-on,
  and don't add an in-app switch, until Google sign-in is live end to end.
- **The session token reuses the licence scheme, not a new one.** Same Ed25519
  key as the checkout Worker (`license::PUBLIC_KEY`), same
  `base64url(payload).base64url(sig)` shape, verified offline (`account.rs`).
  One Worker key signs both licences and sessions; they never collide because
  each is checked on its own route. The 30-day offline grace *is* the token's
  own `expires_at`, so an offload in the field needs no connection. Don't invent
  a second key or a server round-trip to keep someone signed in.
- **Account login's backend is specced here, built in offload-site.** The whole
  `/auth/google` + `/auth/apple` contract is in `docs/ACCOUNT-LOGIN.md`; the app
  only *verifies* a Worker-signed session. Don't add an auth server to this
  repo — the Worker half belongs with the checkout Worker in offload-site.
- **Apple sign-in is a deliberate "coming soon" stub, blocked on setup, not
  code.** It needs an Apple Developer account, a Services ID, an HTTPS return
  URL (Apple forbids a loopback/localhost redirect — unlike Google), and the
  signing entitlement the self-signed local build can't carry. Don't try to
  wire it against localhost; it can't work.
- **Debug builds sign in a local "dev" account so the gate is usable before the
  Worker.** `account_sign_in_google` in a debug build writes a `{"dev": …}`
  marker to `session.json`; a release build reports sign-in isn't set up. The
  dev path is `#[cfg(debug_assertions)]` only — never reachable in a release
  build, which requires a real Worker-signed token. Don't widen it.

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
