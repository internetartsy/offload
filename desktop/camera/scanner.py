"""Find supported cameras (DJI Osmo, GoPro) advertising nearby."""

from __future__ import annotations

import asyncio
import sys

from .models import Advert, classify


def bluetooth_allowed() -> bool:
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


async def _discover(seconds: float) -> list[Advert]:
    from bleak import BleakScanner

    found = await BleakScanner.discover(timeout=seconds, return_adv=True)
    cameras: dict[str, Advert] = {}
    for device, adv in found.values():
        advert = classify(device.address, adv.local_name or device.name, adv.rssi,
                          dict(adv.manufacturer_data or {}), tuple(adv.service_uuids or ()))
        if advert:
            cameras[advert.address] = advert
    return sorted(cameras.values(), key=lambda a: (not a.model, -(a.rssi or -127)))


def scan(seconds: float = 6.0) -> list[Advert]:
    if not bluetooth_allowed():
        raise RuntimeError(
            "Bluetooth needs the packaged Offload.app on macOS; running from source would crash it."
        )
    return asyncio.run(_discover(min(max(seconds, 2.0), 15.0)))
