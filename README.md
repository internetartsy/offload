# Offload

Gets DJI Osmo footage onto your computer over Wi-Fi. No cloud, no cables.

It comes as **two separate versions** that share no code at runtime. Pick the
one that matches how the footage travels:

| | V1 Desktop | V2 Phone |
| --- | --- | --- |
| Folder | [`desktop/`](desktop/) | [`phone/`](phone/) |
| Path of the footage | camera → computer | camera → phone → computer |
| Needs a phone | No | Yes |
| What you run | `Offload.app` on the computer | the iPhone/Android app + `Offload Receiver.app` on the computer |
| How it connects | Bluetooth pairing, then the camera's own Wi-Fi | phone and computer on the same Wi-Fi |
| Use it when | the camera is supported (Osmo Action 4/5 Pro/6, Nano, Pocket 3/4/4 Pro) | clips are already on the phone, or the camera isn't supported directly |
| Footage lands in | `~/Movies/Offload` (chosen per transfer, sorted by quality) | `~/Movies/Offload` |

```
offload/
├── desktop/            V1 Desktop: camera-direct importer (Python + React)
├── phone/              V2 Phone
│   ├── receiver/       the computer side the phone apps send to (Python)
│   ├── ios/            iPhone app + upload library (Swift)
│   ├── android/        Android app (Kotlin)
│   └── PROTOCOL.md     the upload protocol the apps and receiver share
└── tools/
    └── check-shared.sh verifies the code both versions copy is still identical
```

## Shared code is copied, not imported

Each version builds and ships on its own. The few files both need are kept as
**identical copies**, never edited in only one place:

`desktop.py` · `places.py` · `limits.py` · `install.sh` · `install.bat` · `templates/locked.html`

(`desktop/<file>` and `phone/receiver/<file>`.) After touching any of them:

```bash
sh tools/check-shared.sh
```

## Quick start

```bash
cd desktop && sh install.sh && ./venv/bin/python desktop.py            # V1
cd phone/receiver && sh install.sh && ./venv/bin/python desktop.py     # V2 receiver
```

Each folder's README covers building, testing and the details. Packaged
apps for all three systems come from `.github/workflows/build.yml`
(macOS `.app`, Windows `.exe`, Ubuntu folder + menu launcher, each zipped). For Claude
Code, each version has a `CLAUDE.md` and a skill under `.claude/skills/`.

## Licence

MIT. The camera protocol in V1 is ported from
[Osmosis](https://github.com/KonradIT/osmosis) (MIT); see
`desktop/THIRD_PARTY_NOTICES.md`.
