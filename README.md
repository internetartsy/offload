# Offload

Gets DJI Osmo footage onto your computer over Wi-Fi. No cables, no phone, and copying never goes through the cloud (paid plans can add cloud backup afterwards).

**Offload 2.0** is a native app (Tauri + Rust, with a Svelte interface) for
macOS, Windows and Ubuntu. It pairs with the camera over Bluetooth, joins the
camera's own Wi-Fi, lists the internal storage and SD card, and copies the clips
you choose at full quality into folders like `4K 60fps Landscape`. Pause, stop
or resume at any time. Files on the camera are only ever read.

**Status:** verified end to end on an Osmo Pocket 4 Pro on 2026-10-13. It
paired, joined the camera's Wi-Fi, listed 112 files and copied clips at about
37 MB/s. Website: <https://offload-osmo.vercel.app>.

| Folder | What | Stack |
| --- | --- | --- |
| [`desktop/`](desktop/) | **Offload**, camera → computer | Tauri 2, Rust, Svelte 5, Tailwind, shadcn-svelte |
| [`phone/`](phone/) | V2 Phone: iPhone/Android apps that send clips to a computer | Swift, Kotlin |

The product site and the download-email and checkout Workers are in their own
repo, [`offload-site`](https://github.com/internetartsy/offload-site); they were `website/` here until the split.

The previous Python desktop app (1.x) is kept as the tags
[`v1.1.1-python`](../../tree/v1.1.1-python) and `v1.1.0-python`.

## Cameras

Osmo Pocket 3, Pocket 4 and Pocket 4 Pro; Osmo Action 4, Action 5 Pro and
Action 6; Osmo Nano. The full list is in
`desktop/src-tauri/core/src/camera/models.rs`.

## Quick start (developers)

```bash
cd desktop
npm install
cd src-tauri && cargo test && cd ..           # 55 Rust tests, no camera needed
npm run tauri build -- --bundles app          # build Offload.app
sh scripts/sign-local.sh                      # stable local signature (see below)
```

Then replace `/Applications/Offload.app` with
`src-tauri/target/release/bundle/macos/Offload.app` in place. Don't move the
old copy to the Trash first: AppCleaner then deletes Offload's settings.

**Always use the signed build for a real camera.** macOS ties Bluetooth and
Local Network permission to the app's signature. An unsigned (ad-hoc) build
gets a new signature on every build, so macOS silently blocks its camera
traffic ("No route to host"). Allow Bluetooth and Local Network the first
time Offload asks.

`npm run tauri dev` runs the interface and engine, but macOS gives Bluetooth
only to the packaged app.

## Documentation

| Read | For |
| --- | --- |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | How a copy works, from Bluetooth to file, and the decisions behind it |
| [`docs/RELEASE.md`](docs/RELEASE.md) | Signing, publishing and rolling back a release |
| [`desktop/CLAUDE.md`](desktop/CLAUDE.md) | Code map, commands and live-camera troubleshooting |
| [`offload-site`](https://github.com/internetartsy/offload-site) | The product site, and `api/README.md` there for the download-email and checkout Workers |

Each folder also has a `CLAUDE.md` and a skill under `.claude/skills/` for
Claude Code.

## Licence

MIT. The DJI camera protocol is ported from
[Osmosis](https://github.com/KonradIT/osmosis) (MIT); see
`desktop/THIRD_PARTY_NOTICES.md`.
