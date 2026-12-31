# Building and running Offload

Moved from the README on 2026-12-21. The commands for every check are in
[`desktop/CLAUDE.md`](../desktop/CLAUDE.md).

## Quick start

```bash
cd desktop
npm install
cd src-tauri && cargo test --workspace && cd ..   # no camera needed
npm run tauri build -- --bundles app              # build Offload.app
sh scripts/sign-local.sh                          # stable local signature (see below)
```

Then replace `/Applications/Offload.app` with
`src-tauri/target/release/bundle/macos/Offload.app` in place
(`npm run update:local` does it safely). Don't move the old copy to the Trash
first: AppCleaner then deletes Offload's settings.

**Always use the signed build for a real camera.** macOS ties Bluetooth and
Local Network permission to the app's signature. An unsigned (ad-hoc) build
gets a new signature on every build, so macOS silently blocks its camera
traffic ("No route to host"). Allow Bluetooth and Local Network the first
time Offload asks.

`npm run tauri dev` runs the interface and engine, but macOS gives Bluetooth
only to the packaged app.

## History

The previous Python desktop app (1.x) is kept as the tags
[`v1.1.1-python`](../../../tree/v1.1.1-python) and `v1.1.0-python`. The first
Tauri release is `v2.0.0`.

## Status on a real camera

Verified end to end on an Osmo Pocket 4 Pro on 2026-10-13: it paired, joined
the camera's Wi-Fi, listed 112 files and copied clips at about 37 MB/s.
