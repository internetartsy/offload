# Offload

Gets action-camera footage onto your computer over Wi-Fi. No cables, no phone,
and copying never goes through the cloud.

## What it is

A native desktop app (Tauri 2 + Rust, with a Svelte 5 interface) for macOS,
Windows and Ubuntu. Files on the camera are only ever read. Which cameras work,
and on which platforms: [`docs/PLATFORMS.md`](docs/PLATFORMS.md).

## Main features

- Pairs with the camera over Bluetooth and joins its own Wi-Fi, then goes back
  to your previous Wi-Fi when it's done.
- Lists the internal storage and SD card and copies the clips you choose at
  full quality, into folders like `4K 60fps Landscape`.
- Pause, stop or resume at any time; an interrupted copy picks up where it
  stopped, and copy checks can verify every file.
- Optional second copy and cloud backup.

## Development

| Folder | What | Stack |
| --- | --- | --- |
| [`desktop/`](desktop/) | **Offload**, camera → computer | Tauri 2, Rust, Svelte 5, Tailwind, shadcn-svelte |

Work goes feature branch → `dev` → `master` → `main`; the rules are in
[`CLAUDE.md`](CLAUDE.md) and every change is in [`CHANGELOG.md`](CHANGELOG.md).
Build and run it with [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md).

| Read | For |
| --- | --- |
| [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md) | Building, signing and installing a local copy |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | How a copy works, from Bluetooth to file |
| [`docs/RELEASE.md`](docs/RELEASE.md) | Signing, publishing and rolling back a release |
| [`desktop/CLAUDE.md`](desktop/CLAUDE.md) | Code map, commands and live-camera troubleshooting |
| [`offload-site`](https://github.com/internetartsy/offload-site) | The product site and its Workers |

## Licence

MIT. The DJI camera protocol is ported from
[Osmosis](https://github.com/KonradIT/osmosis) (MIT); see
`desktop/THIRD_PARTY_NOTICES.md`.
