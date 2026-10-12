# Setup — Windows

Tested against Windows 10/11 with Python from python.org.

## 1. Install Python

You need Python 3.11 or newer **with the "Add python.exe to PATH" box ticked**
— the installer leaves it unticked by default, and everything after this fails
quietly without it.

- download: <https://www.python.org/downloads/>, or
- `winget install Python.Python.3.12`

Verify in a *new* Command Prompt or PowerShell window:

```bat
python --version
```

## 2. Install OsmoRelay

Double-click `install.bat`, or from a terminal in the project folder:

```bat
install.bat
```

This creates an isolated `venv\` folder and installs everything into it. Your
system Python is never touched. Re-running it is safe.

## 3. Run it

```bat
venv\Scripts\python desktop.py
```

A window opens showing the pairing QR code. Scan it with your phone (after
joining the camera's Wi-Fi) and send files.

Terminal-only alternative: `venv\Scripts\python app.py`.

The native window uses WebView2, which ships with Windows 10 and 11 — there is
nothing extra to install. If the window cannot open for any reason, your
default browser opens instead and everything still works.

## 4. Bluetooth (optional)

Settings → Privacy → Bluetooth → on. Without it the scan button reports the
reason instead of crashing. Transfers never need Bluetooth — media always
moves over Wi-Fi.

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| `python` is not recognized | Reinstall Python with "Add python.exe to PATH" ticked, then open a new terminal |
| Port 8787 in use | Another copy is running. `netstat -ano \| findstr 8787`, then `taskkill /PID <pid> /F`, or `set OSMORELAY_PORT=8788` and start again |
| Phone cannot reach the server | Same network on both devices, or join the phone's hotspot from the PC. Hotel/café Wi-Fi often blocks device-to-device traffic — use the hotspot |
| Windows Firewall prompt | Allow it on **private** networks. If you only ever use the phone hotspot, that is enough |
| `401` on every request | Use the full link with `?token=…` from the terminal or the QR code, not the bare address |