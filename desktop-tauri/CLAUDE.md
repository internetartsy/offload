# Offload on Tauri — guide for Claude

The rebuild of V1 Desktop: a Rust core in a Tauri 2 window, with a Svelte 5 +
Tailwind 4 + shadcn-svelte interface. The Python app in `../desktop/` stays
the shipping version until this one matches it on a real camera.

## Status

| Step | What | State |
| --- | --- | --- |
| 1 | Tauri 2 + Svelte 5 + Tailwind + shadcn-svelte, Offload red tokens and Geist | done |
| 2 | Screens as components with a stand-in camera (picker, save dialog, file chooser, transfer, settings) | next |
| 3 | Protocol in Rust (DUML, manifest, models), checked against `../desktop/tests/fixtures/osmosis/*.golden.txt` | |
| 4 | btleplug pairing, Wi-Fi join, datalink, resumable downloads, the transfer job; live test | |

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
- `src/lib/native.js` — the only file that calls Rust (`invoke`). Every call
  has a browser fallback so screens can be designed without the shell.
- `src-tauri/src/lib.rs` — Tauri commands. `Info.plist` carries the macOS
  Bluetooth and Local Network texts; without the Bluetooth one macOS kills
  the app on its first scan.

## Rules

- Package versions are pinned exactly in `package.json`; Cargo.lock pins crates.
- Bundle id is `app.offload.desktop`, deliberately different from the Python
  app's `dev.osmorelay.receiver`, so the two never share macOS permissions.
- Never move an installed Offload.app to the Trash to update it: AppCleaner's
  SmartDelete then deletes its settings. Replace it in place.
