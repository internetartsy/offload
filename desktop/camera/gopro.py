"""GoPro driver: Open GoPro over Bluetooth, then the camera's own Wi-Fi.

GoPro publishes this interface (Open GoPro, HERO9 Black and newer):

1. Bluetooth LE. The camera advertises service ``FEA6``. The first connection
   has to be bonded: put the camera in pairing mode (Preferences → Wireless
   Connections → Connect Device → GoPro Quik app); after that it reconnects.
2. Read the access point's name (``b5f90002``) and password (``b5f90003``),
   then turn the access point on: command ``03 17 01 01`` (AP Control on)
   written to ``b5f90072``. While the app is connected it writes keep-alive
   (setting 91 = 66) to ``b5f90074`` every few seconds, or the camera sleeps.
3. On the camera's Wi-Fi it is ``10.5.5.9``, with an HTTP server on 8080:
   ``GET /gopro/media/list`` lists the card, ``/gopro/media/info?path=…``
   gives width, height and frame rate, and files download from
   ``/videos/DCIM/<folder>/<file>``.

Written from the published Open GoPro documentation and tested against
:class:`camera.simulator.FakeGoPro`; not yet run against a real GoPro.
"""

from __future__ import annotations

import asyncio
import http.client
import json
import threading
import time
import urllib.parse
from typing import Callable

from .ble_pair import PairingError, WifiCredentials
from .manifest import PHOTO_EXTS, VIDEO_EXTS, MediaFile
from .models import Advert, CameraModel

GOPRO_COMPANY_ID = 0x02F2
SERVICE_FEA6 = "0000fea6-0000-1000-8000-00805f9b34fb"


def _uuid(short: str) -> str:
    return f"b5f9{short}-aa8d-11e3-9046-0002a5d5c51b"


CHAR_AP_SSID = _uuid("0002")
CHAR_AP_PASSWORD = _uuid("0003")
CHAR_COMMAND = _uuid("0072")
CHAR_COMMAND_RESPONSE = _uuid("0073")
CHAR_SETTINGS = _uuid("0074")

CMD_AP_ON = bytes([0x03, 0x17, 0x01, 0x01])
SETTING_KEEP_ALIVE = bytes([0x03, 0x5B, 0x01, 0x42])
KEEP_ALIVE_EVERY = 3.0

CAMERA_IP = "10.5.5.9"
HTTP_PORT = 8080

GOPRO_MODELS = [CameraModel("GoPro HERO", brand="gopro", verified=False)]
SKIP_EXTS = {"LRV", "THM"}  # low-res proxies and thumbnails the camera keeps beside each clip


def classify(address: str, name: str | None, rssi: int | None,
             manufacturer_data: dict[int, bytes], service_uuids=()) -> Advert | None:
    """A GoPro advertisement as an Advert, or None."""
    is_gopro = (GOPRO_COMPANY_ID in manufacturer_data
                or SERVICE_FEA6 in {str(u).lower() for u in service_uuids}
                or (name or "").lower().startswith("gopro"))
    if not is_gopro:
        return None
    return Advert(address, name or "GoPro", rssi, GOPRO_MODELS[0])


# ---- media list -------------------------------------------------------------

def parse_media_list(body: dict) -> list[MediaFile]:
    """``/gopro/media/list`` → files to offer, proxies and thumbnails left out."""
    files: list[MediaFile] = []
    for folder in body.get("media", []):
        directory = str(folder.get("d", "")).strip("/")
        for entry in folder.get("fs", []):
            name = str(entry.get("n", ""))
            if "." not in name or "/" in name or not directory:
                continue
            stem, ext = name.rsplit(".", 1)
            ext = ext.upper()
            if ext in SKIP_EXTS:
                continue
            try:
                size = int(entry.get("s", 0))
            except (TypeError, ValueError):
                size = 0
            files.append(MediaFile(path=f"{directory}/{stem}", ext=ext, size=size, storage=0))
    return files


def parse_fps(info: dict) -> int | None:
    """Frame rate from ``/gopro/media/info``, whichever form the firmware uses.

    Seen as a plain rate ("60"), as a rate with a denominator ("60000" over
    "1001"), or in thousandths. Rounded to the nearest whole frame.
    """
    try:
        raw = float(info.get("fps"))
    except (TypeError, ValueError):
        return None
    denom = info.get("fps_denom")
    try:
        if denom and float(denom) > 0:
            raw /= float(denom)
    except (TypeError, ValueError):
        pass
    while raw > 1000:
        raw /= 1000
    return round(raw) or None


def apply_media_info(media: MediaFile, info: dict) -> None:
    try:
        w, h = int(info.get("w", 0)), int(info.get("h", 0))
    except (TypeError, ValueError):
        w = h = 0
    if w and h:
        media.resolution = f"{w}x{h}"
    media.fps = parse_fps(info)


class GoProSource:
    """Lists and locates files on a GoPro's HTTP server (see the module notes)."""

    def __init__(self, host: str = CAMERA_IP, port: int = HTTP_PORT,
                 log: Callable[[str], None] = lambda _m: None):
        self.host, self.port, self.log = host, port, log

    def _get_json(self, path: str) -> dict:
        conn = http.client.HTTPConnection(self.host, self.port, timeout=15)
        try:
            conn.request("GET", path)
            resp = conn.getresponse()
            body = resp.read()
            if resp.status != 200:
                raise OSError(f"HTTP {resp.status} for {path}")
            return json.loads(body or b"{}")
        finally:
            conn.close()

    def open(self, check: Callable[[], None], progress: Callable[[str], None]) -> list[MediaFile]:
        progress("Asking the GoPro for its file list…")
        files = self._get_json("/gopro/media/list")
        media = parse_media_list(files)
        self.log(f"gopro: {len(media)} files listed")
        videos = [m for m in media if m.is_video]
        for index, m in enumerate(videos, 1):
            check()
            progress(f"Reading clip details {index} of {len(videos)}…")
            try:
                query = urllib.parse.quote(m.remote_path, safe="/")
                apply_media_info(m, self._get_json(f"/gopro/media/info?path={query}"))
            except (OSError, ValueError) as exc:  # details are a nicety; the copy still works
                self.log(f"gopro: no details for {m.name} ({exc})")
        return media

    def prepare(self, media: MediaFile, connection) -> None:
        pass

    def path(self, media: MediaFile) -> str:
        return "/videos/DCIM/" + urllib.parse.quote(media.remote_path, safe="/")

    def on_not_found(self, media: MediaFile) -> bool:
        return False

    def close(self) -> None:
        pass


# ---- Bluetooth --------------------------------------------------------------

class GoProPairing:
    """Reads the GoPro's Wi-Fi details over Bluetooth, turns its AP on, keeps it awake.

    Same shape as :class:`camera.ble_pair.BlePairing`, so the offload job does
    not care which brand it is pairing with.
    """

    def __init__(self, address: str, on_event: Callable[[str, object], None],
                 log: Callable[[str], None] = lambda _m: None):
        self.address = address
        self.on_event = on_event
        self.log = log
        self.credentials: WifiCredentials | None = None
        self.error: str | None = None
        self._got = threading.Event()
        self._stop: asyncio.Event | None = None
        self._loop: asyncio.AbstractEventLoop | None = None
        self._thread: threading.Thread | None = None

    def start(self) -> None:
        self._thread = threading.Thread(target=self._run, name="gopro-ble", daemon=True)
        self._thread.start()

    def wait_for_credentials(self, timeout: float) -> WifiCredentials:
        if not self._got.wait(timeout):
            raise PairingError("The GoPro did not hand over its Wi-Fi details in time.")
        if self.credentials is None:
            raise PairingError(self.error or "GoPro Bluetooth pairing failed.")
        return self.credentials

    def close(self) -> None:
        loop, stop = self._loop, self._stop
        if loop and stop and not loop.is_closed():
            loop.call_soon_threadsafe(stop.set)
        if self._thread:
            self._thread.join(timeout=5)

    def _run(self) -> None:
        loop = asyncio.new_event_loop()
        self._loop = loop
        try:
            loop.run_until_complete(self._session())
        except Exception as exc:  # bleak raises platform-specific errors
            self.error = (f"GoPro Bluetooth: {exc}. The first time, put the GoPro in pairing mode: "
                          "Preferences → Wireless Connections → Connect Device → GoPro Quik.")
            self.log(f"gopro: {exc}")
        finally:
            self._got.set()
            loop.close()

    async def _session(self) -> None:
        import sys

        from bleak import BleakClient

        self._stop = asyncio.Event()
        self.log(f"gopro: connecting to {self.address}")
        async with BleakClient(self.address, timeout=20.0) as client:
            self.on_event("connected", None)
            if sys.platform != "darwin":
                try:  # macOS bonds on the first encrypted read; elsewhere ask for it
                    await client.pair()
                except Exception as exc:
                    self.log(f"gopro: pair() not needed or refused ({exc})")

            def notified(_char, data: bytearray) -> None:
                self.log(f"gopro: <- {bytes(data).hex()}")

            try:
                await client.start_notify(CHAR_COMMAND_RESPONSE, notified)
            except Exception as exc:
                self.log(f"gopro: command responses unavailable ({exc})")
            ssid = bytes(await client.read_gatt_char(CHAR_AP_SSID)).decode("utf-8", "replace").strip("\x00")
            password = bytes(await client.read_gatt_char(CHAR_AP_PASSWORD)).decode("utf-8", "replace").strip("\x00")
            self.on_event("paired", None)
            self.log(f"gopro: access point {ssid}")
            await client.write_gatt_char(CHAR_COMMAND, CMD_AP_ON, response=True)
            self.log("gopro: -> AP on")
            self.credentials = WifiCredentials(ssid, password)
            self.on_event("credentials", self.credentials)
            self._got.set()
            last = 0.0
            while not self._stop.is_set() and client.is_connected:
                if time.monotonic() - last >= KEEP_ALIVE_EVERY:
                    last = time.monotonic()
                    try:
                        await client.write_gatt_char(CHAR_SETTINGS, SETTING_KEEP_ALIVE, response=True)
                    except Exception as exc:
                        self.log(f"gopro: keep-alive failed ({exc})")
                try:
                    await asyncio.wait_for(self._stop.wait(), timeout=0.25)
                except asyncio.TimeoutError:
                    pass
        self.log("gopro: disconnected")
