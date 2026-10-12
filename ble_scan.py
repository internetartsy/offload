"""BLE discovery for nearby DJI hardware.

The Osmo Action line exposes a Bluetooth Low Energy radio for its remote and
companion handshake. It is not a bulk data channel, so this scanner exists to
*find and identify* the camera — the actual media transfer runs over Wi-Fi.
"""

from __future__ import annotations

import asyncio
import sys
from typing import Any

# Matched against the advertised local name / manufacturer payload.
DJI_HINTS = ("dji", "osmo", "action", "mimo", "phantom", "inspire", "gimbal")

# Known DJI BLE service UUIDs seen on Osmo Action firmware.
DJI_SERVICE_UUIDS = {
    "0000fd9f-0000-1000-8000-00805f9b34fb",
    "0000fd9e-0000-1000-8000-00805f9b34fb",
    "0000fff0-0000-1000-8000-00805f9b34fb",
    "0000ffe0-0000-1000-8000-00805f9b34fb",
}

SCAN_TIMEOUT = 12.0


def _looks_like_dji(device: Any) -> bool:
    haystack = " ".join(
        filter(
            None,
            [
                device.name or "",
                getattr(device, "address", ""),
                str(getattr(device, "details", "") or ""),
            ],
        )
    ).lower()
    if any(hint in haystack for hint in DJI_HINTS):
        return True
    advertised = getattr(device, "_advertisement", None)
    if advertised is not None:
        uuids = {str(u).lower() for u in (advertised.service_uuids or [])}
        if uuids & DJI_SERVICE_UUIDS:
            return True
        payload = getattr(advertised, "manufacturer_data", None) or {}
        for company_id in payload:
            if str(company_id) in {"0x0757", "77", "0x0373"}:  # DJI company identifiers
                return True
    return False


def _describe(device: Any) -> dict:
    advertised = getattr(device, "_advertisement", None)
    return {
        "name": device.name or "(unnamed)",
        "address": device.address,
        "rssi": getattr(device, "rssi", None),
        "services": sorted(str(u).lower() for u in (getattr(advertised, "service_uuids", None) or [])),
        "trusted": _looks_like_dji(device),
    }


def _bluetooth_declared() -> bool:
    """Whether macOS will let this process touch CoreBluetooth.

    TCC aborts the whole process (not just the scan) when the running bundle's
    Info.plist lacks NSBluetoothAlwaysUsageDescription. That is the case when
    running from source, since the bundle is Python.app.
    """
    if sys.platform != "darwin":
        return True
    try:
        from Foundation import NSBundle
    except ImportError:  # pragma: no cover - pyobjc ships with bleak on macOS
        return True
    info = NSBundle.mainBundle().infoDictionary() or {}
    return bool(info.get("NSBluetoothAlwaysUsageDescription"))


async def _scan_async(duration: float) -> list[dict]:
    if not _bluetooth_declared():
        raise RuntimeError(
            "Bluetooth scanning needs the packaged OsmoRelay.app on macOS; "
            "running from source would crash the app."
        )
    try:
        from bleak import BleakScanner
    except ImportError as exc:  # pragma: no cover - depends on host
        raise RuntimeError(
            "bleak is not installed. Run: pip install bleak"
        ) from exc

    try:
        devices = await BleakScanner.discover(timeout=duration, return_adv=True)
    except Exception as exc:  # permission / no adapter
        raise RuntimeError(f"BLE scan failed: {exc}") from exc

    found: list[dict] = []
    seen: set[str] = set()
    for device, advertisement in devices.values() if isinstance(devices, dict) else ((d, None) for d in devices):
        if device.address in seen:
            continue
        seen.add(device.address)
        described = _describe(device)
        if described["services"] or described["name"] != "(unnamed)":
            found.append(described)

    found.sort(key=lambda d: (not d["trusted"], -(d["rssi"] or -100)))
    return found


def scan(duration: float = 6.0) -> list[dict]:
    """Blocking BLE scan. Returns descriptors sorted DJI-first, then by RSSI."""
    return asyncio.run(_scan_async(min(duration, SCAN_TIMEOUT)))


if __name__ == "__main__":
    import json

    results = scan()
    print(json.dumps(results, indent=2))