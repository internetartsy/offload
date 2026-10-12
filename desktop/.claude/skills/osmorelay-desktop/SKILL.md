---
name: osmorelay-desktop
description: Work on OsmoRelay V1 Desktop, the camera-to-computer importer (Bluetooth pairing, camera Wi-Fi, UDP media list, HTTP copy, React UI). Use when changing, running, testing, packaging or live-testing anything under desktop/, adding a camera model, or changing how footage is saved or sorted.
---

# OsmoRelay V1 Desktop

Camera → computer, no phone. Everything lives in `desktop/`; never import
from `phone/`.

## 1. Before changing code

- Read `desktop/CLAUDE.md` and the module you are changing.
- If the change touches a shared copy (`desktop.py`, `places.py`,
  `limits.py`, `install.sh`, `install.bat`, `templates/locked.html`), make
  the identical edit in `phone/receiver/` too.

## 2. Make the change

| Change | Where | Check against |
| --- | --- | --- |
| HTTP route | `app.py` | `tests/test_camera_api.py`, `tests/test_auth.py` route list |
| Camera protocol / file-list decoding | `camera/duml.py`, `camera/datalink.py`, `camera/manifest.py` | `tests/fixtures/osmosis/*.golden.txt` (exact match) |
| Pairing / Wi-Fi join | `camera/ble_pair.py`, `camera/wifi.py` | `tests/test_camera_protocol.py` (pure state machine, no radio) |
| Transfer behaviour (resume, skip, sort, disk guard) | `camera/offload.py` | `tests/test_camera_offload.py` against `camera/simulator.py` |
| New camera model | `camera/models.py` (id, port, poke) | an advert test in `tests/test_camera_protocol.py` |
| Save folder / picker / reveal | `places.py` *(shared)* | `tests/test_places.py` |
| UI | `web/src/`, then `npm run build` | `tests/test_browser.py` |

## 3. Test

```bash
cd desktop
./venv/bin/python -m pytest tests -q
sh ../tools/check-shared.sh
```

Tests run against temp folders and refuse `osascript`/`open`. If a test needs
a folder pick, monkeypatch `places.folder_chooser`, never the real dialog.

## 4. Package and run

Ask the person to quit OsmoRelay first, then:

```bash
./packaging/build.sh     # tests, then dist/OsmoRelay.app
open dist/OsmoRelay.app
```

## 5. Live camera test

Needs the packaged app (macOS gives Bluetooth only to it), the camera awake
next to the Mac, and DJI Mimo closed. Follow `LIVE_TEST.md`. To watch
progress, poll `GET /api/camera/offload` with the token from the app's log.
Never cancel or close a transfer the person started unless they ask.

## Don't

- Don't run anything that opens a window during tests.
- Don't delete or overwrite files in a save folder.
- Don't guess colour profile (D-Log); it isn't in the camera's file list.
