---
name: offload-desktop
description: Work on Offload, the Tauri desktop app (Rust camera engine + Svelte screens) that copies DJI Osmo footage over Bluetooth and the camera's Wi-Fi. Use when changing, running, testing, packaging or live-testing anything under desktop/.
---

# Offload desktop (Tauri)

Everything lives in `desktop/`; never import from `phone/`. Read
`desktop/CLAUDE.md` first.

## 1. Make the change

| Change | Where | Check against |
| --- | --- | --- |
| Command the window calls | `src-tauri/src/lib.rs` + `src/lib/native.js` | `cargo test`, the screen in the app |
| DJI frames / file-list decoding | `src-tauri/core/src/camera/duml.rs`, `manifest.rs` | `core/tests/golden.rs` on `fixtures/osmosis/*.golden.txt` (exact) |
| Camera models, adverts | `camera/models.rs` | unit tests in the file |
| Pairing | `camera/pairing.rs` (pure state machine), `camera/ble.rs` (btleplug driver) | pairing unit tests; Bluetooth only live |
| Wi-Fi join | `camera/wifi.rs` (runner is injectable) | unit tests with the fake runner |
| Transfer (choose, stop/resume, pause, folders, ledger, disk guard) | `core/src/camera/job/`, `camera/datalink.rs`, `camera/http.rs` | `core/tests/job.rs` against `core/tests/support/simulator.rs` |
| Save folder settings | `camera/places.rs` | unit tests in the file |
| Screens | `src/lib/components/offload/`, `src/App.svelte`; shadcn parts in `src/lib/components/ui/` | the app (`npm run tauri dev`; camera screens need the packaged app) |

## 2. Test

```bash
cd desktop/src-tauri && cargo test
cd desktop && npm run build
```

Tests use temp folders, a stand-in camera on localhost (tests only, not in the app) and a fake Wi-Fi
runner. Never call a real folder picker, Bluetooth or network join in a test.

## 3. Run and package

```bash
cd desktop && npm run tauri dev     # Bluetooth is off in dev on macOS: test cameras with the packaged app
cd desktop && npm run package       # Offload.app + dmg in src-tauri/target/release/bundle/
```

Ask the person to quit Offload before installing a new build, and replace
`/Applications/Offload.app` in place (never via the Trash: AppCleaner's
SmartDelete would wipe its settings).

## 4. Live camera test

Needs the packaged app, the camera awake next to the computer, and DJI Mimo
closed. The technical log (Show technical log) has the Bluetooth handshake
line by line. Never cancel or close a transfer the person started.

## Don't

- Don't delete or overwrite files in a save folder.
- Don't guess colour profile (D-Log); it isn't in the camera's file list.
- Don't move captured camera data out of `src-tauri/fixtures/osmosis/` or copy it.
