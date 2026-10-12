# Setup — macOS

Tested on macOS with Apple Silicon. Intel Macs work the same way.

## 1. Install Python

You need Python 3.11 or newer. Check first — macOS 14+ usually has one:

```sh
python3 --version
```

If it is missing or older than 3.11, either:

- download it from <https://www.python.org/downloads/>, or
- `brew install python` (needs [Homebrew](https://brew.sh)).

## 2. Install OsmoRelay

```sh
cd osmo-transfer-python
sh install.sh
```

This creates an isolated `venv/` folder and installs everything into it. Your
system Python is never touched. Re-running it is safe.

## 3. Run it

```sh
./venv/bin/python desktop.py
```

A window opens showing the pairing QR code. Scan it with your phone (after
joining the camera's Wi-Fi) and send files.

Terminal-only alternative: `./venv/bin/python app.py`.

## 4. Bluetooth (optional)

The server can scan for nearby DJI hardware over Bluetooth to confirm which
camera is in range. Transfers do not need it — media always moves over Wi-Fi.

First scan triggers a permission prompt, or allow it manually:

System Settings → Privacy & Security → Bluetooth → Terminal (or your app)

Without permission the scan button reports the reason instead of crashing,
and transfers are unaffected.

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| `Port 8787 is already in use` | Another copy is running. `lsof -nP -iTCP:8787 -sTCP:LISTEN`, then `kill <pid>`, or `OSMORELAY_PORT=8788 ./venv/bin/python app.py` |
| Window does not appear, browser opens instead | pywebview is missing; the browser fallback works identically |
| Phone cannot reach the server | Both devices must be on the same network, or the computer must join the phone's hotspot |
| `401` on every request | You opened the bare LAN address. Use the full link with `?token=…` from the terminal or the QR code |