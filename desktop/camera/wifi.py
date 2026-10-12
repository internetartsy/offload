"""Put this computer on the camera's own Wi-Fi network, and tell when it is there.

macOS uses ``networksetup``, Linux ``nmcli``, Windows ``netsh wlan``. When
the join is refused, the caller shows the network name and password and waits
for :func:`camera_reachable`: joining by hand from the Wi-Fi menu works just
as well.
"""

from __future__ import annotations

import re
import socket
import subprocess
import sys
import time
from typing import Callable

Runner = Callable[[list[str]], subprocess.CompletedProcess]


def _run(cmd: list[str]) -> subprocess.CompletedProcess:
    # On Windows a GUI app would flash a console window for every command.
    flags = 0x08000000 if sys.platform == "win32" else 0  # CREATE_NO_WINDOW
    return subprocess.run(cmd, capture_output=True, text=True, timeout=45, creationflags=flags)


def windows_profile(ssid: str, password: str) -> str:
    """A WLAN profile for ``netsh wlan add profile``: WPA2-Personal, AES, connect manually."""
    from xml.sax.saxutils import escape

    name = escape(ssid)
    return f"""<?xml version="1.0"?>
<WLANProfile xmlns="http://www.microsoft.com/networking/WLAN/profile/v1">
  <name>{name}</name>
  <SSIDConfig><SSID><name>{name}</name></SSID></SSIDConfig>
  <connectionType>ESS</connectionType>
  <connectionMode>manual</connectionMode>
  <MSM><security>
    <authEncryption><authentication>WPA2PSK</authentication><encryption>AES</encryption><useOneX>false</useOneX></authEncryption>
    <sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{escape(password)}</keyMaterial></sharedKey>
  </security></MSM>
</WLANProfile>
"""


def _join_windows(ssid: str, password: str, run: Runner) -> None:
    """Add a profile for the camera's network, then connect to it with netsh."""
    import os
    import tempfile

    fd, path = tempfile.mkstemp(suffix=".xml", prefix="offload-wlan-")
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            f.write(windows_profile(ssid, password))
        added = run(["netsh", "wlan", "add", "profile", f"filename={path}", "user=current"])
    finally:
        try:
            os.unlink(path)  # the file holds the camera's Wi-Fi key; never leave it behind
        except OSError:
            pass
    if added.returncode != 0:
        raise JoinError((added.stdout or added.stderr).strip() or "Windows refused the camera's network profile.")
    result = run(["netsh", "wlan", "connect", f"name={ssid}", f"ssid={ssid}"])
    if result.returncode != 0:
        raise JoinError((result.stdout or result.stderr).strip() or "Windows could not join the camera's network.")


def wifi_interface(run: Runner = _run) -> str | None:
    """The Wi-Fi device name on macOS (``en0`` on most Macs)."""
    try:
        out = run(["networksetup", "-listallhardwareports"]).stdout
    except (OSError, subprocess.SubprocessError):
        return None
    match = re.search(r"Hardware Port: (?:Wi-Fi|AirPort)\s*\nDevice: (\S+)", out)
    return match.group(1) if match else None


def camera_reachable(ip: str, port: int = 80, timeout: float = 1.0) -> bool:
    """True once the camera's web server answers — the only test that matters."""
    try:
        with socket.create_connection((ip, port), timeout=timeout):
            return True
    except OSError:
        return False


class JoinError(RuntimeError):
    pass


def join(ssid: str, password: str, run: Runner = _run, platform: str = sys.platform) -> None:
    """Ask the OS to join ``ssid``. Raises JoinError with a human reason on failure.

    The password is passed as a process argument because that is the only
    interface these tools offer; it is the camera's own access-point key.
    """
    if platform == "darwin":
        iface = wifi_interface(run)
        if not iface:
            raise JoinError("No Wi-Fi interface found.")
        result = run(["networksetup", "-setairportnetwork", iface, ssid, password])
        # networksetup exits 0 even when it fails; the message is the signal.
        message = (result.stdout + result.stderr).strip()
        if result.returncode != 0 or re.search(r"could not|failed|error", message, re.I):
            raise JoinError(message or "macOS refused to join the camera's network.")
        return
    if platform.startswith("linux"):
        result = run(["nmcli", "device", "wifi", "connect", ssid, "password", password])
        if result.returncode != 0:
            raise JoinError((result.stderr or result.stdout).strip() or "nmcli could not join.")
        return
    if platform == "win32":
        _join_windows(ssid, password, run)
        return
    raise JoinError("Automatic Wi-Fi join is not available on this system.")


def join_and_wait(ssid: str, password: str, ip: str, attempts: int = 6, port: int = 80,
                  settle: float = 25.0, log: Callable[[str], None] = lambda _m: None,
                  run: Runner = _run, platform: str = sys.platform,
                  sleep: Callable[[float], None] = time.sleep) -> bool:
    """Join, retrying while the access point comes up, then wait for the camera.

    Returns True when the camera answers. False means the join could not be
    automated; the caller should ask the person to join by hand.
    """
    if camera_reachable(ip, port):
        return True
    last_error = ""
    for attempt in range(attempts):
        try:
            join(ssid, password, run=run, platform=platform)
        except JoinError as exc:
            last_error = str(exc)
            log(f"wifi: join attempt {attempt + 1} failed: {last_error}")
            if "not available" in last_error:
                return False
            sleep(3.0)
            continue
        deadline = time.monotonic() + settle
        while time.monotonic() < deadline:
            if camera_reachable(ip, port):
                return True
            sleep(0.5)
    log(f"wifi: giving up on automatic join ({last_error or 'camera never answered'})")
    return False
