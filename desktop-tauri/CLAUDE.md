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
| 4 | btleplug pairing, Wi-Fi join, datalink, resumable downloads, the transfer job; live test | next |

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
  `freeSpace`. Camera, settings and phone calls go to the pretend camera
  (`src/lib/mock/camera.js`) until step 4; the version, free space, folder
  picker and Show in Finder are already real in the app.
- `src/lib/mock/camera.js` — the pretend camera: same phases and snapshot
  shape as `desktop/camera/offload.py`. A scan finds an Osmo Pocket 4 Pro
  (happy path), a GoPro that never answers (error screen) and an Osmo 360
  (not supported). Its file list is generated, not captured.
- `src/lib/components/offload/` — the screens: AppHeader + SettingsMenu,
  CameraPicker + SaveFolder, SaveDialog, OffloadView + Stepper, FileList +
  StorageSummary, PhonePanel (QR drawn in the app with `qrcode`).
- `src-tauri/src/camera/` — the protocol: `duml` (frames, CRCs), `manifest`
  (media-list decoder, quality folders), `models` (DJI bodies, adverts),
  `pairing` (pure state machine: notifications in, frames and events out).
  `tests/golden.rs` reads the captures in place from `../desktop/tests/fixtures/`.
  To compare with Python field by field:
  `cargo run --example dump_manifest -- <capture.bin>`.
- `src-tauri/src/lib.rs` — Tauri commands. `Info.plist` carries the macOS
  Bluetooth and Local Network texts; without the Bluetooth one macOS kills
  the app on its first scan.

## Contract the Rust engine must meet (step 4)

The screens rely on one thing the Python engine does not have: a job-wide
`paused` flag in the snapshot with `pause()`/`resume()`. Everything else,
including `files[].slow_motion`, matches `Offload.snapshot()`.

## Rules

- Package versions are pinned exactly in `package.json`; Cargo.lock pins crates.
- Bundle id is `app.offload.desktop`, deliberately different from the Python
  app's `dev.osmorelay.receiver`, so the two never share macOS permissions.
- Never move an installed Offload.app to the Trash to update it: AppCleaner's
  SmartDelete then deletes its settings. Replace it in place.
