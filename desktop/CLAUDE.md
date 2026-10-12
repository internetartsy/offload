# V1 Desktop — guide for Claude

Camera → computer with no phone: Bluetooth pairing, join the camera's Wi-Fi,
read its file list over UDP, copy over HTTP. Python (Flask API on
`127.0.0.1`) + React/Tailwind UI in a native window. Skill:
`offload-desktop` (`.claude/skills/offload-desktop/SKILL.md`).

## Commands (run from `desktop/`)

| Task | Command |
| --- | --- |
| Set up | `sh install.sh` |
| Build the UI | `cd web && npm install && npm run build` (→ `static/app/`) |
| Run | `./venv/bin/python desktop.py` |
| Test | `./venv/bin/python -m pytest tests -q` |
| Package | `./packaging/build.sh` → `dist/Offload.app` + zip (macOS) or `dist/Offload/` + tar.gz (Ubuntu); `packaging\build.bat` → `dist\Offload\Offload.exe` + zip (Windows) |
| All six builds | GitHub Actions, `.github/workflows/build.yml` (macOS, Windows, Ubuntu × both apps) |

## Where things are

- `app.py` — every HTTP route; no phone routes exist here.
- `camera/` — the protocol (`duml`, `ble_pair`, `datalink`, `manifest`), the
  job (`offload`), Wi-Fi join, models, scanner, demo camera.
- `web/src/` — `App.jsx` (screens), `components/` (`CameraPicker`,
  `SaveDialog`, `OffloadView`, `FileList`, `SaveFolder`, `Stepper`, `ui`).
- Shared copies (identical to `../phone/receiver/`): `desktop.py`,
  `places.py`, `limits.py`, `install.*`, `templates/locked.html`.

## Facts that are easy to get wrong

- On macOS, Bluetooth works only in the packaged app; from source the scan
  says so and only the demo camera appears. Don't "fix" that.
- The protocol is reverse-engineered (Osmosis, MIT). Match
  `camera/manifest.py` changes against `tests/fixtures/osmosis/*.golden.txt`.
- Quality folders use `MediaFile.category` (e.g. `1080p 30fps Portrait`).
  Colour profile (D-Log) is not in the file list; don't invent it.
- A real camera test needs the packaged app, the camera next to the Mac, and
  DJI Mimo closed. Ask the person; see `LIVE_TEST.md`.
