# Offload

Gets DJI Osmo footage onto your computer over Wi-Fi. No cloud, no cables.

**Offload 2.0** is a native app (Tauri + Rust, with a Svelte interface) for
macOS, Windows and Ubuntu. Connect a camera over Bluetooth, the computer joins
the camera's own Wi-Fi, you choose the clips, and they copy at full quality,
sorted into folders like `4K 60fps Landscape` and `Slow motion 1080p 120fps
Landscape`. Pause, stop or resume any time; nothing on the camera is changed.

| Folder | What | Stack |
| --- | --- | --- |
| [`desktop/`](desktop/) | **Offload**, camera → computer | Tauri 2, Rust, Svelte 5, Tailwind, shadcn-svelte |
| [`phone/`](phone/) | V2 Phone: iPhone/Android apps and the receiver they send to | Swift, Kotlin, Python |
| [`website/`](website/) | The product site | Svelte 5 |

The previous Python desktop app (1.x) lives on the
[`python`](../../tree/python) branch and the `v1.1.0-python` tag.

## Build and run

```bash
cd desktop
npm install
npm run tauri dev        # run it (Bluetooth needs the packaged app on macOS; the demo camera works here)
npm run package          # Offload.app + Offload-<version>.dmg (macOS)
cd src-tauri && cargo test
```

Installers for all three systems come from `.github/workflows/build.yml`
(macOS `.dmg`, Windows setup `.exe`, Ubuntu `.deb` and `.AppImage`); a `v*`
tag publishes them as a GitHub Release. For Claude Code, each folder has a
`CLAUDE.md` and a skill under its `.claude/skills/`.

## Licence

MIT. The DJI camera protocol is ported from
[Osmosis](https://github.com/KonradIT/osmosis) (MIT); see
`desktop/THIRD_PARTY_NOTICES.md`.
