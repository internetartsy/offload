"""Find DJI cameras advertising nearby."""

from __future__ import annotations

import asyncio

from .models import Advert, classify


def bluetooth_allowed() -> bool:
    """False when macOS would kill the process for touching CoreBluetooth."""
    from ble_scan import _bluetooth_declared

    return _bluetooth_declared()


async def _discover(seconds: float) -> list[Advert]:
    from bleak import BleakScanner

    found = await BleakScanner.discover(timeout=seconds, return_adv=True)
    cameras: dict[str, Advert] = {}
    for device, adv in found.values():
        advert = classify(device.address, adv.local_name or device.name, adv.rssi,
                          dict(adv.manufacturer_data or {}))
        if advert:
            cameras[advert.address] = advert
    return sorted(cameras.values(), key=lambda a: (not a.model, -(a.rssi or -127)))


def scan(seconds: float = 6.0) -> list[Advert]:
    if not bluetooth_allowed():
        raise RuntimeError(
            "Bluetooth needs the packaged OsmoRelay.app on macOS; running from source would crash it."
        )
    return asyncio.run(_discover(min(max(seconds, 2.0), 15.0)))
