# Offload desktop (Tauri) — guide for Claude

Offload 2.0: a Rust camera engine in a Tauri 2 window, with a Svelte 5 +
Tailwind 4 + shadcn-svelte interface. It replaced the Python desktop app
(1.x, kept as the tag `v1.1.1-python`). Skill: `offload-desktop`.

## How it was built

| Step | What | State |
| --- | --- | --- |
| 1 | Tauri 2 + Svelte 5 + Tailwind + shadcn-svelte, Offload red tokens and Geist | done |
| 2 | Screens as components with a stand-in camera (picker, save dialog, file chooser, transfer, settings), storage summary, pause/resume; the Settings menu and phone beta were later removed | done |
| 3 | Protocol in Rust (DUML, manifest, models, pairing state machine): golden tests pass, and every decoded field matches Python on all 5 captures | done |
| 4 | Rust engine: btleplug pairing, Wi-Fi join, UDP datalink, resumable HTTP, the transfer job (choose, stop/resume, pause), save folders, Bluetooth permission states; screens wired to it; no stand-in data in the app | done (live camera test pending) |

## Commands (run from `desktop/`)

| Task | Command |
| --- | --- |
| Install | `npm install` |
| Interface only, no engine (calls fail outside the app) | `npm run dev` → http://localhost:1420 |
| Run the app | `npm run tauri dev` |
| Rust tests | `cd src-tauri && cargo test` |
| Rust tests with cargo-nextest (each test in its own process, slow ones flagged; `.config/nextest.toml`; needs `cargo install cargo-nextest --locked`) | `npm run test:rust` |
| Rust coverage report (HTML in `coverage/rust/html/`, no minimum yet; needs `cargo install cargo-llvm-cov --locked` and `rustup component add llvm-tools-preview`) | `npm run coverage:rust` |
| Mutation tests on the copy engine, ledger and cloud code (`.cargo/mutants.toml`; hours for a full run; one file: `npm run mutants -- --no-config -f core/src/cloud/throttle.rs`; needs `cargo install cargo-mutants --locked`) | `npm run mutants` |
| Layout tests | `npm run test:ui` (`node --test`, nothing to install) |
| Component tests (Vitest + Testing Library in jsdom, files named `*.spec.js`; `a11y.spec.js` runs axe-core accessibility checks, colour contrast aside) | `npm run test:components` |
| Lint (ESLint with eslint-plugin-svelte; also in CI) | `npm run lint` |
| Rebuild the Rust licence list (`public/licenses/rust.txt`, needs `cargo install cargo-about --locked --features cli`) | `npm run licenses` |
| Rust licences, wildcard versions and crate sources (`deny.toml`; needs `cargo install cargo-deny --locked`; also in CI) | `npm run deny` |
| Rust crates listed but never used (needs `cargo install cargo-machete --locked --version 0.9.1`; also in CI) | `npm run machete` |
| Imports: screens import only from `src/` and npm, no test files, no cycles (`.dependency-cruiser.cjs`; also in CI) | `npm run deps` |
| Which screen code the component tests run (report in `coverage/`, no minimum yet) | `npm run coverage` |
| Unused files, exports and npm packages (Knip, `knip.json`; shadcn parts in `components/ui/` are skipped; mark an export kept on purpose `@public`; also in CI) | `npm run knip` |
| Built screens stay under their size limits (`.size-limit.json`, brotli sizes, about 10% above today; run after `npm run build`; also in CI) | `npm run size` |
| Spelling in code, docs and on-screen words, from the repo root (`_typos.toml`; `pipx run typos` or `pip install typos`; also in CI) | `typos` |
| Security mistakes in the GitHub workflows, from the repo root (zizmor; `pipx run zizmor`; also in CI) | `zizmor --offline --min-severity low .` |
| Check the screens (undefined names, missing engine calls; also in CI) | `npm run check` |
| Update the installed app on this Mac (keeps all settings; zips the app and its data folder to `~/.offload/backups` first; refuses while Offload runs) | `npm run update:local` |
| Windows + Ubuntu installers on this Mac (Docker / OrbStack running) | `npm run installers` (or `installers:linux`, `installers:windows`) → `dist-installers/` |
| Installers on the system itself | `npm run build:windows` (nsis + msi), `npm run build:linux` (deb + AppImage) |
| iPad / Android tablet | `npm run ios:init` then `ios:dev` / `ios:build`; `android:init` then `android:dev` / `android:build` |
| Package (.app + .dmg) | `npm run package` (Tauri builds the .app; `scripts/make-dmg.sh` wraps it with hdiutil) |

## Where things are

- `DESIGN.md` — the visual system and layout rules: tokens, components,
  the three layouts, the safe-area pattern, and what is shared with the site.
  **Read it before changing anything you can see.**
- `src/app.css` — Offload tokens (the same palette as `src/app.css` in the
  `offload-site` repo; change one, change the other),
  mapped onto the shadcn-svelte slots, plus the Bits UI state variants
  (`data-open`, `data-checked`, `data-horizontal` …) the components use.
- `src/lib/components/ui/` — shadcn-svelte components, copied in and owned
  here. Restyle them for Offload (the button is already a pill with the red
  glow); add more with `npx shadcn-svelte@1.7.0 add <name> --no-deps`.
- `src/lib/platform.js` — the words that differ between the five platforms
  (macOS, Windows, Ubuntu, iPadOS, Android) and the user-agent guess the first
  paint uses; the engine's own answer arrives in `capabilities.host`.
  `src/lib/tablets.js` holds the tablet sizes and the three layouts
  (`compact` / `regular` / `wide`, chosen on the window's shorter side), and
  `src/lib/layout.svelte.js` keeps the current one on `<html data-layout>`
  with `--tap` for the platform's tap-target floor. The `safe-*` classes in
  `app.css` keep the layout clear of a tablet's status bar and home indicator.
- `src/lib/billing.js` — the plan lines Billing shows (free month, clips left,
  paid until); never a price. `src/lib/usage.js` — the opt-in usage events
  (three of them) sent to Umami; sends nothing unless built with
  `VITE_UMAMI_HOST` and `VITE_UMAMI_SITE` and the CSP allows the host, and never while the
  person's switch is off.
- `src/lib/native.js` — the only file the screens use to reach the engine.
  Same calls as the Python app's `api.js`, plus `pause`/`resume` and
  `freeSpace`, `openBluetoothSettings`. A running job is followed with
  `followOffload` (event `offload://state`, sent by `follow` in `lib.rs` when
  the engine's `Offload::on_change` fires), not by polling. Every call is a Tauri command on real
  cameras and folders; outside the app (a plain browser) calls fail with a
  message saying so. There is no stand-in data in the app.
- `src/lib/components/offload/` — the screens: CommandPalette (⌘K / Ctrl+K and the footer's Search; its actions are the plain list in `$lib/commands.js`, run by `runCommand` in App.svelte, which also fires the confetti on a clean finish), AppHeader (Transfer / Settings
  tabs, appearance, quit), CameraPicker + SaveFolder, SaveDialog, OffloadView
  + Stepper, FileList + StorageSummary (Play opens ClipPreview, with the
  sound's waveform from `clip_waveform` / `camera/waveform.rs`; View opens
  PhotoViewer for copied JPEG/PNG, over `allow_photos`; the grip on a copied row drags the file out through `drag_out`), CloudPanel (paid cloud backup under a
  finished copy), SettingsPanel +
  GeneralSettings (name, open at login, find-my-camera key `set_find_shortcut`, which CameraPicker hears as `offload://find-camera`, usage-data opt-in), ConnectedApps (FCPXML for Final Cut Pro and
  DaVinci Resolve (Resolve's Send starts Resolve and shows the file), Final Cut Pro 7 XML for Premiere Pro; FilmCraft is started with the clips; CapCut and Edits open the folder), BillingPanel (plan, licence key, CameraList; no prices), HistorySearch (Find a clip, over `search_history`),
  CloudSettings. CameraList shows the whole `support.rs` table by route, with a search box. Settings is grouped (General, Notifications, Where copies go with Save folder / Second copy / Copy by the folders as tabs, Cloud backup, Connected apps, Billing, Storage, About) and every card starts with `SectionHead` (icon tile, title, help, optional control); the red sky shows on Transfer only. The app shows no version number (footer: "Check for updates"); only Feedback's copied details carry it, for support. CloudDestinations holds the destination list and add form
  that CloudPanel and CloudSettings share, so the two can't drift apart. FindDrives is the one
  "Find my drives" button (plugged-in drives for the second copy, WebDAV/SMB servers that fill the add
  form); it only looks and connects to nothing. SimilarPhotos sits under Save folder and only lists look-alike photos.
  The two tabs live in `App.svelte`; the Transfer panel is hidden rather than
  removed, so a running copy keeps its place while Settings is open.
- `src-tauri/core/src/camera/support.rs` — the one camera table (which body, which
  route: direct, phone or planned), behind the `supported_cameras` command;
  `host.rs` — what the running platform can do (how the Wi-Fi is joined, where
  a copy may land, whether Bluetooth is asked for), behind `capabilities.host`.
  `docs/PLATFORMS.md` reads from both.
- `src-tauri/core/src/camera/similar.rs` — near-duplicate JPGs in a save folder (image_hasher); read only, never deletes.
- `src-tauri/core/src/camera/labels.rs` — labels for a save folder's photos from an ONNX model the person picks (tract, `photo-labels` feature); read only.
- `src-tauri/core/src/camera/transcribe.rs` — speech to a `.srt` beside the clip (whisper-rs, `transcribe` feature, model the person picks); never replaces a file.
- `src-tauri/core/src/camera/` — protocol: `duml` (frames, CRCs), `manifest`
  (media-list decoder, quality folders), `models` (DJI bodies, adverts),
  `pairing` (pure state machine). Engine: `ble` (btleplug scan + pairing,
  silent-camera reconnect), `wifi` (networksetup / nmcli / netsh behind a
  swappable runner; notes the person's own network before the first camera
  join and goes back to it when a job ends and when the app quits), `datalink` (UDP session, paged list, keep-alive),
  `http` (GET with Range, HEAD), `job/` (the transfer, split by stage:
  `connect`, `plan`, `transfer`, `pieces` (a big fresh file as 3 byte ranges
  at once, falling back to one stream), `store`, plus `dji`; `index` (a redb cache of every save folder's ledger, `history.redb`, for
  Find a clip; keeps an unplugged drive's rows), `fcpxml` (an FCPXML 1.10 of a folder's clips, written beside them,
  never over an older one; `xmeml` is the Premiere Pro version); ledger
  `.osmorelay-copied.json` in the same format as the Python app), `places`
  (settings.json in the app data folder), `netinfo` (adapter line for the
  log, netdev, never a MAC), `power` (this computer's battery,
  starship-battery, desktop only), `drives` (drives and free space for the
  second-copy picker, sysinfo, desktop only). `ble::permission()` reads macOS's
  Bluetooth permission without prompting.
  `core/tests/job.rs` runs the whole job against a stand-in camera in
  `core/tests/support/simulator.rs` (test code only).
  `core/tests/golden.rs` checks the captures in `src-tauri/fixtures/osmosis/`.
  To compare with Python field by field:
  `cargo run -p offload-core --example dump_manifest -- <capture.bin>`.
- Second copy (Settings → Files): `Environment.mirror` / `secondary_destination`
  in settings.json. After each file lands, `job/store.rs` `mirror_one` copies the saved
  file (not the camera) to the same subfolder there via `.part` + rename,
  never overwriting; an unplugged drive is skipped and never created; the
  folder can't sit inside the save folder (or contain it).
- New camera brands implement `job::Pairing` + `job::MediaSource` (as
  `DjiSource` does) and get a simulator in `core/tests/support/`. There is no
  separate driver layer.
- Check each copy (Settings → Files, `verify_copies` in settings.json, on
  unless turned off) sets `Environment.verify_checksum` for each job.
- Card cleanup (`cleanup_after_copy`) only ever deletes a file whose copy was
  verified whole (`job::may_remove_from_card`); with `verify_checksum` off it
  never asks the camera to delete anything.
- `src-tauri/core/` — the engine as its own crate, `offload-core`
  (`camera`, `cloud`, `license`). It has no Tauri dependency: it builds and
  tests without a webview, and its examples run from Terminal. Keep it that
  way; anything that needs the window belongs in `src-tauri/src/lib.rs`.
  `src-tauri/Cargo.toml` is the workspace, so `cargo test` there runs both.
- `src-tauri/mcp/` — `offload-mcp`, a separate read-only program that lets
  Claude and other AI agents read the copy history over MCP on stdio
  (rmcp). It reads `settings.json` and each save folder's ledger only; never
  `history.redb` (the app holds it), never a clip. Setup: `docs/MCP.md`.
- `src-tauri/src/lib.rs` — Tauri commands, one per Python API route
  (`scan`, `start`, `offload_state`, `select`, `stop_file`, `resume_file`,
  `pause`, `resume`, `cancel`, `settings`, `set_destination`, `set_sorting`). `Info.plist` carries the macOS
  Bluetooth and Local Network texts; without the Bluetooth one macOS kills
  the app on its first scan.

## Cloud backup (paid plans, step 1 of 4)

After a copy finishes, `CloudPanel.svelte` offers "Enable cloud backup":
pick a destination (WebDAV / Nextcloud, S3 / R2 / MinIO, SFTP on macOS and
Linux, or a folder / NAS),
pick what to send (whole session, quality categories, slow motion only, or
single files), and it uploads in the background with progress, pause and
resume. Engine: `src-tauri/core/src/cloud/` on opendal; secrets in the OS keychain;
queue in `<data>/cloud-queue.json`; each file is saved to a destination once
only, by content (`<data>/cloud-ledger.json`). Optional upload cap in
`<data>/cloud-upload-limit.json` (`cloud/throttle.rs`, governor; Settings →
Cloud backup). `cloud/discover.rs` lists WebDAV and SMB servers answering on
the network (mdns-sd, `find_network_drives`); it connects to nothing.
SFTP (`Kind::Sftp`) signs in with the person's SSH key only, through the
system `ssh`, and only to a server already in `~/.ssh/known_hosts`.
Rules and map: skill `cloud-backup`.
Paid plans: `src-tauri/core/src/license.rs` checks the checkout Worker's signed
token offline (public key `PUBLIC_KEY`; the private half is the Worker secret,
kept on the maintainer's Mac in `~/.offload/license-signing.key`). The cloud
panel's Activate field takes a license key (`license_activate`, needs
`LICENSE_ENDPOINT`) or a pasted token. Fixture tokens signed by the Worker's
own code: `fixtures/license/tokens.json`.
Next step: share links.

### Google Drive (built, tested against a stand-in only)

`src-tauri/core/src/cloud/gdrive.rs`, not opendal: opendal's Drive service has
Google's addresses built in and sends a file in one request. Ours signs in
with Google's desktop flow (browser → one-off server on 127.0.0.1, PKCE and
the code swap by the `oauth2` crate, sent through our reqwest client),
asks only for `drive.file`, keeps the refresh token in the keychain as the
destination's secret, and uploads in 8 MiB resumable pieces (a dropped piece
carries on from what Drive says it kept; Stop cancels the session). Files go
under a folder in My Drive (`Offload` unless named), in the save folder's
layout; a second upload of a name replaces it.
- The window: `cloud_google_sign_in` (opens the browser, waits up to 5 min,
  saves the destination); the token never reaches the screens.
- The OAuth client is baked in at build time from `OFFLOAD_GOOGLE_CLIENT_ID`
  and `OFFLOAD_GOOGLE_CLIENT_SECRET` (repo secrets `GOOGLE_CLIENT_ID` /
  `GOOGLE_CLIENT_SECRET` in CI). Without them the form says Drive isn't in
  this build (`cloud_state.google_drive` is false).
- Tests: `core/tests/gdrive.rs` against `core/tests/support/fake_drive.rs`
  (token endpoint + the Drive v3 calls we use). Not yet run against Google.

## In-app updates

`tauri-plugin-updater` checks `offload-releases` (public) for `latest.json`
at launch, every 6 h and from the footer; `UpdateBanner.svelte` installs in
place and restarts (`plugin-process`), and waits while a copy runs. Update
bundles are only built when `TAURI_SIGNING_PRIVATE_KEY` is set (CI), so local
builds and `npm run update:local` need no key. On macOS the updater renames
the old app to `current_app` before deleting it, which AppCleaner's
SmartDelete ignores (tested 2026-10-17). Setup: `docs/RELEASE.md`.

## Differences from the Python app

- New: job-wide Pause / Resume (`paused` in the snapshot).
- Not here: receiving from a phone (the Python app's beta). GoPro is built
  but off (see "GoPro (untested)" below).
- Appearance is not a setting: it follows the clock (light 07:00–19:00, dark
  otherwise; `src/lib/daynight.js`); the sun/moon button flips it by hand
  until the next change-over; the power button quits. The Settings tab holds
  the save folder, how clips are filed, and cloud backup.
- How clips are filed is two switches (a folder per shoot day, a folder per
  quality) over the engine's four `SortMode`s. A fresh install starts on day
  + quality; an install carrying the older `sort_by_quality` switch keeps the
  behaviour it had (`places::sort_mode`).
- Windows 10/11 and Ubuntu 22.04+: same window, features and layout; they
  keep their own title bar (the toolbar's room for window buttons is
  macOS-only) and use their own words (`src/lib/platform.js`: Show in
  File Explorer / Files, where to turn Bluetooth on). A new install saves to
  `Videos/Offload` there, since only macOS has `Movies`. Ubuntu builds run on
  22.04 so they also work there (an app built on 24.04 needs 24.04's glibc).
- iPadOS 16+ and Android 8+ are Tauri 2 targets of this same app: btleplug has
  both backends, so pairing, the datalink and the copy need no change. One
  piece of native work is left — joining the camera's Wi-Fi, which only
  `NEHotspotConfiguration` / `WifiNetworkSpecifier` can do. Until that plugin
  exists the job falls through to the manual join it already has
  (`host::Join::Native`), so the person taps the camera's network in Settings
  and the copy carries on. `docs/PLATFORMS.md` has the rest of the list.
- Bluetooth refuses to start outside a packaged `.app` on macOS (a dev build
  would be killed by macOS); test cameras with the packaged app.

## Live camera test (verified 2026-10-13, Osmo Pocket 4 Pro)

The whole workflow ran on hardware: pair → Wi-Fi details → access point on →
join → datalink up (3 s) → 112 files listed → 3 clips copied (~37 MB/s).

- Install a local build signed with a stable identity, or macOS resets Bluetooth
  and Local Network permission on every build and then silently blocks the
  camera traffic ("No route to host", os error 65):
  `npm run tauri build -- --bundles app && sh scripts/sign-local.sh`, then
  replace `/Applications/Offload.app` in place (never via the Trash).
  The self-signed "Offload Local Dev" certificate lives in the login keychain.
- First run after a new identity: allow Bluetooth and Local Network when asked.
  A stuck Bluetooth request: `tccutil reset BluetoothAlways app.offload.desktop`.
- Pocket 4 Pro specifics the code handles: pairing status 8 = already paired,
  9 = not yet (open Settings → Pairing on the camera); Wi-Fi mode `00 06`/`00 ff`
  = access point off, switched on with `0x07/0x48 00` (retried if the next
  mode read is still down — getters stay silent until the AP is up); the Bluetooth link is the
  lease on the access point (keepalive `0x00/0x2B 01 01` every second).
- **One flow for every DJI body; quirks are detected, not branched on.** Once
  paired, the SSID/password getters go out straight away (as 1.x did), with
  the Wi-Fi mode read alongside as a diagnosis, never a gate. Only a mode that
  says "access point down" triggers the `0x48` switch. A one-byte reply is a
  refusal (`PairingProtocol::refused`, in the give-up log line), not a mode:
  an Osmo Action 4 answers `e0` to both `0x53/0x10` and `0x07/0x39` (seen live
  2026-11-25; making the mode a gate stalled it for 45 s). `wifi_failure()`
  only blames the access point when the camera said it was down.
- **Paired but no Wi-Fi details after 45 s is a failure, not a hang**
  (`NO_WIFI_DETAILS_AFTER` in `ble.rs`). The AP switch is written with
  `WriteType::WithoutResponse`, so a dropped `0x48` is silent; the session gives
  up and reports the mode it last read instead of spinning on telemetry while
  the UI sits on "Read the card". Retries continue for the whole window
  (`MAX_AP_SWITCH`); after that the getters can't answer, so keep asking is pointless.
- `cargo run -p offload-core --example probe_camera` opens the media session and lists files
  from Terminal while Offload holds the camera's Wi-Fi: it tells a camera
  problem from a macOS permission problem.
- The connection log is `~/Library/Application Support/app.offload.desktop/logs/last-connection.log`.

### Recording a new DJI body (Action 5 Pro, Action 6 …)

The protocol tests run on captures in `src-tauri/fixtures/osmosis/`; the
Action 5 Pro and Action 6 have none yet.

1. Copy a few clips from that camera with Offload, so you know what's on it.
2. With Offload still holding the camera's Wi-Fi, run
   `cargo run -p offload-core --example probe_camera -- --save action5pro`.
   It writes `action5pro.bin` (the raw first page) and `action5pro.bin.draft.txt`
   (what the decoder read). It never overwrites a capture.
3. Check the draft's names and sizes against the copied files (they are the
   authority, not the decoder), then rename it to `.golden.txt` and add the
   name to `CAPTURES` in `core/tests/golden.rs`.

### Probing a Wi-Fi-only camera (Canon V10, AKASO, SJCAM …)

Cameras with no Bluetooth pairing make their own Wi-Fi network and serve
files over HTTP in one of a few known ways. Before a driver is written, find
out which one a body speaks:

1. Turn the camera's Wi-Fi on and join its network by hand from the Wi-Fi menu.
2. From `desktop/src-tauri`:
   `cargo run -p offload-core --example probe_wifi_camera -- --name brave8`
   (add `--host <ip>` if the camera sits somewhere unusual).
3. It tries the gateway and the usual camera addresses, checks the ports, and
   asks the Canon CCAPI, Novatek (`?custom=1&cmd=`) and Config.cgi questions.
   Every answer is saved, byte for byte, to `wifi-probes/<name>-<time>/` (kept
   out of git), with `summary.txt` saying what answered, how many files it
   listed and whether downloads resume.

Read-only by design (`camera/probe.rs`): only listing and describing GETs,
plus one `Range: bytes=0-0` on the first file. `core/tests/probe.rs` runs it
against a stand-in for each interface. A Canon body needs CCAPI activated
first (Canon's developer programme); port 15740 open with no HTTP answer
usually means an iCatch chip (PTP/IP), which needs a driver of its own.

## Wi-Fi-only cameras (engine only, untested on hardware)

`camera/wifi_cam.rs`: one driver for cameras with no Bluetooth that serve
their card over HTTP, in the three ways `probe` recognises (`Dialect`):
Canon CCAPI (contents → storage → folder, paged, `?kind=info` for size and
date), Novatek (`?custom=1&cmd=3015`) and Config.cgi (`action=dir`, paged,
frame size from `<format size>`). It plugs into the same job:

- `WifiPairing` hands over the network name and password at once and says
  `over_bluetooth() == false`, so the first step reads "Camera's Wi-Fi
  details" / "Network …" instead of "Paired".
- `HttpCardSource` lists the card and names its own address; downloads are
  the job's resumable GET. `MediaFile.created` comes from the camera's clock
  in the list, so "by day" folders work without a date in the file name.
- `wifi_cam::environment(dest, sort, camera, ssid, password)` is the real
  environment; `wifi_cam::model(name, dialect)` the model (brand `canon`,
  `novatek` or `configcgi`). Card cleanup is refused (`delete` default).
- Tests: `core/tests/wifi_cam.rs` copies a whole card per dialect against
  `tests/support/wifi_cam_sim.rs` (resume, Range ignored, paging, by day and
  by quality, reads only).

**Not wired into the app.** A scan can't see these cameras, so they need an
"Add a Wi-Fi camera" flow (which interface, address, network name, password
kept in the keychain like a cloud secret) before anyone can use this. Do that
once a probe of a real camera confirms its interface.

## GoPro (untested, off by default)

`camera/gopro.rs` (Open GoPro 2.0: media list, bursts, media info, downloads,
HTTP keep-alive, BLE framing) and `camera/gopro_ble.rs` (pair, readiness,
Wi-Fi name and password, access point on, heartbeat) plug into the same job.
`core/tests/gopro.rs` runs whole copies against `tests/support/gopro_sim.rs`.
**No GoPro has been connected yet**, so it is hidden: a scan only lists GoPros
(by their `0xFEA6` advert) when settings.json has `"experimental_gopro": true`,
and there is deliberately no switch for it in the app. The website stays
"coming soon" until a live copy works.

To try one (HERO9 Black or newer): quit Offload, add
`"experimental_gopro": true` to
`~/Library/Application Support/app.offload.desktop/settings.json`, open
Offload, put the GoPro in pairing mode (Preferences → Wireless Connections →
Connect Device → GoPro Quik), Find my camera → Connect, allow pairing when
macOS asks. Send `logs/last-connection.log` either way: lines start
`gopro ble:` / `gopro:`.

## Rules

- Package versions are pinned exactly in `package.json`; Cargo.lock pins crates.
- Bundle id is `app.offload.desktop` (the Python app was
  `dev.osmorelay.receiver`). On first start the app copies the Python app's
  save folder, recent folders and sorting switch if it has no settings yet
  (`places::adopt_legacy_settings`).
- Never delete any copy of Offload.app (Trash, `rm -rf`, an old backup copy):
  AppCleaner's SmartDelete then empties the app data folder. Replace it in
  place and keep backups as zips (root `CLAUDE.md` rule 5).
