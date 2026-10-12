# Setup — Ubuntu

Written for Ubuntu 22.04/24.04 LTS. Other Debian-based distributions are
near-identical; only the package names may differ.

## 1. Install Python and friends

```sh
sudo apt update
sudo apt install -y python3 python3-venv python3-pip
```

Check:

```sh
python3 --version   # need 3.11+
```

## 2. Install OsmoRelay

```sh
cd osmo-transfer-python
sh install.sh
```

This creates an isolated `venv/` folder and installs everything into it. Your
system Python is never touched. Re-running it is safe.

If `install.sh` complains about a missing `venv` module, the `python3-venv`
package from step 1 is what provides it.

## 3. Run it

```sh
./venv/bin/python desktop.py
```

A window opens showing the pairing QR code — **if** your desktop has a
compatible webview stack. If it does not, the app says so and opens your
browser instead. This is a supported configuration, not an error: every
feature works in the browser, there is just no native window.

Terminal-only alternative: `./venv/bin/python app.py`.

## 4. Bluetooth (optional)

```sh
sudo apt install -y bluez
```

Your user needs access to the Bluetooth adapter; on a default desktop install
it already has it. Without it the scan button reports the reason instead of
crashing. Transfers never need Bluetooth — media always moves over Wi-Fi.

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| `Port 8787 is already in use` | `ss -tlnp \| grep 8787`, then `kill <pid>`, or `OSMORELAY_PORT=8788 ./venv/bin/python app.py` |
| Phone cannot reach the server | Same network on both, or join the phone's hotspot. `sudo ufw allow 8787/tcp` if the firewall is on |
| `401` on every request | Use the full link with `?token=…` from the terminal or the QR code |
| Missing `tkinter`/GUI errors | You do not need them — the server and the browser fallback have no GUI dependencies beyond a webview |

> These steps were written from the Linux code paths, not from a live Ubuntu
> install. If a package name has drifted on your release, `apt search` it and
> [tell us](https://github.com/anomalyco/opencode) so the doc stays correct.