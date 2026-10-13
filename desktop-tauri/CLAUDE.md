# Offload on Tauri — guide for Claude

The rebuild of V1 Desktop: a Rust core in a Tauri 2 window, with a Svelte 5 +
Tailwind 4 + shadcn-svelte interface. The Python app in `../desktop/` stays
the shipping version until this one matches it on a real camera.

## Status

| Step | What | State |
| --- | --- | --- |
| 1 | Tauri 2 + Svelte 5 + Tailwind + shadcn-svelte, Offload red tokens and Geist | done |
| 2 | Screens as components with a stand-in camera (picker, save dialog, file chooser, transfer, settings, phone beta), storage summary, pause/resume | done |
| 3 | Protocol in Rust (DUML, manifest, models, pairing state machine): golden tests pass, and every decoded field matches Python on all 5 captures | done |
| 4 | Rust engine: btleplug pairing, Wi-Fi join, UDP datalink, resumable HTTP, the transfer job (choose, stop/resume, pause), save folders, demo camera; screens wired to it | done (live camera test pending) |

## Commands (run from `desktop-tauri/`)

| Task | Command |
| --- | --- |
| Install | `npm install` |
| Design in a browser (no native side) | `npm run dev` → http://localhost:1420 |
| Run the app | `npm run tauri dev` |
| Rust tests | `cd src-tauri && cargo test` |
| Package (.app + .dmg) | `npm run tauri build` |

## Where things are

- `src/app.css` — Offload tokens (same palette as `../website/src/app.css`),
  mapped onto the shadcn-svelte slots, plus the Bits UI state variants
  (`data-open`, `data-checked`, `data-horizontal` …) the components use.
- `src/lib/components/ui/` — shadcn-svelte components, copied in and owned
  here. Restyle them for Offload (the button is already a pill with the red
  glow); add more with `npx shadcn-svelte@1.7.0 add <name> --no-deps`.
- `src/lib/native.js` — the only file the screens use to reach the engine.
  Same calls as the Python app's `api.js`, plus `pause`/`resume` and
  `freeSpace`. Inside the app every call is a Tauri command (Rust); in a
  plain browser the pretend camera (`src/lib/mock/camera.js`) answers.
- `src/lib/mock/camera.js` — the pretend camera: same phases and snapshot
  shape as `desktop/camera/offload.py`. A scan finds an Osmo Pocket 4 Pro
  (happy path), a GoPro that never answers (error screen) and an Osmo 360
  (not supported). Its file list is generated, not captured.
- `src/lib/components/offload/` — the screens: AppHeader + SettingsMenu,
  CameraPicker + SaveFolder, SaveDialog, OffloadView + Stepper, FileList +
  StorageSummary, PhonePanel (QR drawn in the app with `qrcode`).
- `src-tauri/src/camera/` — protocol: `duml` (frames, CRCs), `manifest`
  (media-list decoder, quality folders), `models` (DJI bodies, adverts),
  `pairing` (pure state machine). Engine: `ble` (btleplug scan + pairing,
  silent-camera reconnect), `wifi` (networksetup / nmcli / netsh behind a
  swappable runner), `datalink` (UDP session, paged list, keep-alive),
  `http` (GET with Range, HEAD), `job` (the transfer; ledger
  `.osmorelay-copied.json` in the same format as the Python app), `places`
  (settings.json in the app data folder), `simulator` (demo camera).
  `tests/job.rs` runs the whole job against the simulator.
  `tests/golden.rs` reads the captures in place from `../desktop/tests/fixtures/`.
  To compare with Python field by field:
  `cargo run --example dump_manifest -- <capture.bin>`.
- `src-tauri/src/lib.rs` — Tauri commands, one per Python API route
  (`scan`, `start`, `offload_state`, `select`, `stop_file`, `resume_file`,
  `pause`, `resume`, `cancel`, `settings`, `set_destination`, `set_sorting`). `Info.plist` carries the macOS
  Bluetooth and Local Network texts; without the Bluetooth one macOS kills
  the app on its first scan.

## Differences from the Python app

- New: job-wide Pause / Resume (`paused` in the snapshot).
- Not here yet: receiving from a phone (the Python app's beta) and the GoPro
  driver (Python `dev` branch). The Settings switch says so.
- Bluetooth refuses to start outside a packaged `.app` on macOS (a dev build
  would be killed by macOS); the demo camera works everywhere.

## Rules

- Package versions are pinned exactly in `package.json`; Cargo.lock pins crates.
- Bundle id is `app.offload.desktop`, deliberately different from the Python
  app's `dev.osmorelay.receiver`, so the two never share macOS permissions.
- Never move an installed Offload.app to the Trash to update it: AppCleaner's
  SmartDelete then deletes its settings. Replace it in place.
