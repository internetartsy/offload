# Offload Desktop (V1)

Copies footage straight from a DJI Osmo camera to the computer. No phone, no
cable, no cloud.

```
  Camera ── Bluetooth: pair, hand over Wi-Fi name + password ──▶ Computer
  Camera ◀── computer joins the camera's own Wi-Fi (192.168.2.1) ── Computer
  Camera ── UDP media list, then HTTP file downloads ──────────▶ save folder
```

**Find my camera → Connect → choose where to save → (first time) tap ✓ on the
camera → files copy.** Only new files are copied; nothing on the camera is
changed or deleted.

Supported, per the Osmosis project's hardware testing: Osmo Action 4, Action 5
Pro, Action 6, Nano, Pocket 3, Pocket 4, Pocket 4 Pro. A built-in **demo
camera** runs the whole flow without hardware.

## Where footage goes

- **Save folder:** asked before every transfer. Recent folders are one click;
  *Choose another folder…* opens the system picker. Default `~/Movies/Offload`.
- **Sort into folders by quality** (on by default): clips land in
  `4K 60fps Landscape/`, `1080p 30fps Portrait/`, `Photos/` … under the save
  folder, created on first use. Resolution, frame rate and orientation come
  from the camera's own file list, before anything is copied.
- **Already copied:** a small record (`.osmorelay-copied.json`) in the save
  folder means a second connect copies only what is new, and an interrupted
  file resumes. Moving the folder doesn't break it.
- **Show in Finder** on the save folder, the finished screen and each file.

Settings (save folder, recent folders, sorting) are kept in
`~/Library/Application Support/Offload/settings.json` for the packaged app
(next to the source when run from source; `OSMORELAY_HOME` overrides).

## Run, build, test

```bash
sh install.sh                          # venv + Python dependencies (once)
cd web && npm install && npm run build && cd ..   # the React UI → static/app
./venv/bin/python desktop.py           # app window (Bluetooth: packaged app only on macOS)
./packaging/build.sh                   # tests, then dist/Offload.app (macOS) or dist/Offload/ (Ubuntu)
packaging\build.bat                    # Windows: dist\Offload\Offload.exe
sh packaging/linux-launcher.sh         # Ubuntu: add Offload to the Applications menu
./venv/bin/python -m pytest tests -q   # tests (browser tests need Chrome + playwright)
```

On macOS, Bluetooth only works in the **packaged** app: running from source,
the scan reports that and the demo camera still works. A live camera test is
described in [LIVE_TEST.md](LIVE_TEST.md).

## Code map

| Path | What it is |
| --- | --- |
| `app.py` | Local API for the UI: camera scan/offload, save-folder settings, Show in Finder. Binds `127.0.0.1` only |
| `desktop.py` | Native window around the page *(shared copy)* |
| `places.py` | Save folder, recent folders, folder picker, reveal *(shared copy)* |
| `limits.py` | Rate limiter *(shared copy)* |
| `camera/duml.py` | DJI DUML frames: checksums, encode, scan |
| `camera/ble_pair.py` | Bluetooth pairing → Wi-Fi credentials |
| `camera/wifi.py` | Join the camera's Wi-Fi (`networksetup` / `nmcli` / `netsh`), manual fallback |
| `camera/datalink.py` | The camera's UDP session: handshake, playback mode, media list |
| `camera/manifest.py` | Decode the media list: path, size, resolution, fps, quality folder |
| `camera/offload.py` | One transfer job: pair → join → list → copy, resume, disk guard |
| `camera/models.py`, `camera/scanner.py` | Which camera is advertising; Bluetooth scan |
| `camera/simulator.py`, `camera/demo_manifest.bin` | The demo camera (a real captured Pocket 4 file list) |
| `web/` | React + Tailwind UI (`npm run build` → `static/app`) |
| `packaging/` | PyInstaller spec + build script |
| `tests/` | pytest suite; `tests/fixtures/osmosis/` holds captured camera file lists |

## Limits

- The protocol is reverse-engineered; DJI firmware updates can change it.
- The Mac leaves its normal Wi-Fi while copying; macOS rejoins it afterwards
  (or pick it from the Wi-Fi menu).
- Colour profile (Normal / D-Log) is not in the camera's file list, so it isn't
  used for sorting.
- Osmo 360 is not supported (its access point never comes up for a third party).
