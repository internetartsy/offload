"""Bluetooth pairing with a DJI camera, ending in its Wi-Fi name and password.

GATT service ``fff0``: commands go to ``fff5`` (write without response),
replies arrive as notifications on ``fff4`` (and ``fff5``). The sequence, as
captured from DJI Mimo and verified by Osmosis on hardware (MIT):

1. subscribe ``fff4`` + ``fff5``, write ``01 00`` to the ``fff4`` value (with response)
2. session wake ``0x00/0x2B 04 00`` → then ``SetPairingPIN 0x07/0x45``
3. reply ``0x07/0x45``: ``01`` already paired, ``02`` approve on the camera screen;
   a first approval arrives as a *request* ``0x07/0x46`` that must be answered
4. once paired: ``0x53/0x10`` (wakes the camera and its access point),
   ``0x07/0x07`` → SSID, ``0x07/0x0E`` → password

The camera also sends requests of its own (flags ``0x40``); each must be
answered or it drops the link after a few seconds.

:class:`PairingProtocol` is the pure state machine (tested without a radio).
:class:`BlePairing` drives it over bleak in a background thread.
"""

from __future__ import annotations

import asyncio
import os
import threading
import time
from dataclasses import dataclass
from typing import Callable

from . import duml
from .datalink import app_device_info

SERVICE = "0000fff0-0000-1000-8000-00805f9b34fb"
CHAR_NOTIFY = "0000fff4-0000-1000-8000-00805f9b34fb"
CHAR_WRITE = "0000fff5-0000-1000-8000-00805f9b34fb"

TARGET_WIFI = 0x0702      # App(0x02) -> WiFi(0x07)
TARGET_SESSION = 0xF002   # App -> session endpoint (type 0x10, id 7)
TARGET_1C = 0x1C02        # App -> type 0x1C, id 0
APP_IDENTIFIER = "284ae5b8d76b3375a04a6417ad71bea3"  # accepted by every Osmo camera

SESSION_WAKE = b"\x04\x00"
SESSION_KEEPALIVE = b"\x01\x01"
WRITE_SPACING = 0.06  # fff5 drops back-to-back frames
# A camera that answers says something within a second or two. Total silence
# usually means a stale link on the computer's side; a fresh connection fixes it.
SILENT_RECONNECT_AFTER = 8.0
CONNECT_ATTEMPTS = 3


def describe(raw: bytes) -> str:
    """One short log line for a DUML frame: direction-free cmd set/id and flags."""
    frame = duml.try_decode(raw)
    if frame is None:
        return f"{len(raw)} bytes, not DUML ({raw[:8].hex()})"
    kind = "request" if frame.is_request else "reply"
    return f"0x{frame.cmd_set:02x}/0x{frame.cmd_id:02x} {kind} ({len(frame.payload)} bytes)"


def pairing_frame(pin: str = "osmo", identifier: str = APP_IDENTIFIER) -> bytes:
    payload = duml.pack_string(identifier) + duml.pack_string(pin)
    return duml.Frame(TARGET_WIFI, 0x8092, duml.make_type(0x07, 0x45), payload).encode()


def session_ping(payload: bytes) -> bytes:
    return duml.Frame(TARGET_SESSION, 0x802B, duml.make_type(0x00, 0x2B), payload).encode()


def session_wake_5310() -> bytes:
    return duml.Frame(TARGET_1C, 0x8053, duml.make_type(0x53, 0x10), b"\x00\x00\x00\x00").encode()


def wifi_query(cmd_id: int, msg_id: int) -> bytes:
    return duml.Frame(TARGET_WIFI, msg_id, duml.make_type(0x07, cmd_id)).encode()


@dataclass
class WifiCredentials:
    ssid: str
    password: str


class PairingProtocol:
    """Turns notifications into replies and state. No I/O, no clock.

    ``send(frame, delay)`` queues a frame; ``event(name, detail)`` reports
    progress: ``approve`` (look at the camera), ``paired``, ``ssid``,
    ``credentials``, ``not_activated``.
    """

    def __init__(self, send: Callable[[bytes, float], None],
                 event: Callable[[str, object], None], pin: str = "osmo"):
        self.send = send
        self.event = event
        self.pin = pin
        self.pair_status: int | None = None
        self.paired = False
        self.ssid: str | None = None
        self.password: str | None = None
        self.activation: int | None = None

    def start(self) -> None:
        self.send(session_ping(SESSION_WAKE), 0.0)
        self.send(pairing_frame(self.pin), 0.12)

    def retry_pairing(self) -> None:
        """Called by the driver when no 0x07/0x45 reply arrived (writes can drop)."""
        if self.pair_status is None and not self.paired:
            self.send(pairing_frame(self.pin), 0.0)

    def on_notification(self, raw: bytes) -> None:
        frame = duml.try_decode(raw)
        if frame is None:
            return
        if frame.is_request:
            reply = app_device_info() if (frame.cmd_set, frame.cmd_id) == (0x00, 0x81) else None
            self.send(frame.response(reply).encode(), 0.0)
            if (frame.cmd_set, frame.cmd_id) == (0x07, 0x46):
                self._on_paired()
            return
        p = frame.payload
        if frame.cmd_set == 0x07:
            if frame.cmd_id == 0x45:
                status = p[1] if len(p) >= 2 else -1
                if status != self.pair_status and status == 0x02:
                    self.event("approve", None)
                self.pair_status = status
                if status == 0x01:
                    self._on_paired()
            elif frame.cmd_id == 0x46:
                self._on_paired()
            elif frame.cmd_id == 0x07:
                ssid = duml.unpack_status_string(p)
                if ssid:
                    self.ssid = ssid
                    self.event("ssid", ssid)
                    self._maybe_done()
            elif frame.cmd_id == 0x0E:
                password = duml.unpack_status_string(p)
                if password:
                    self.password = password
                    self._maybe_done()
        elif frame.cmd_set == 0x00 and frame.cmd_id == 0x32:
            if len(p) >= 21 and p[0] == 0x33 and p[1] == 0x33:
                state = p[20]
                if state != self.activation and state in (0, 2):
                    self.event("not_activated", state)
                self.activation = state

    def _on_paired(self) -> None:
        if self.paired:
            return
        self.paired = True
        self.event("paired", None)
        self.send(session_wake_5310(), 0.1)
        self.send(wifi_query(0x07, 0x8007), 0.9)
        self.send(wifi_query(0x0E, 0x800E), 1.4)

    def request_credentials_again(self) -> None:
        if self.paired and not (self.ssid and self.password):
            self.send(wifi_query(0x07, 0x8007), 0.0)
            self.send(wifi_query(0x0E, 0x800E), 0.5)

    def _maybe_done(self) -> None:
        if self.ssid and self.password:
            self.event("credentials", WifiCredentials(self.ssid, self.password))


class PairingError(RuntimeError):
    pass


class BlePairing:
    """Runs :class:`PairingProtocol` over bleak on its own event loop thread.

    The Bluetooth link stays up after the credentials arrive, answering the
    camera's requests, until :meth:`close` — the camera keeps its access point
    up for a connected app.
    """

    def __init__(self, address: str, on_event: Callable[[str, object], None],
                 log: Callable[[str], None] = lambda _m: None, pin: str = "osmo"):
        self.address = address
        self.on_event = on_event
        self.log = log
        self.pin = pin
        self.credentials: WifiCredentials | None = None
        self.error: str | None = None
        self._got = threading.Event()
        self._stop: asyncio.Event | None = None
        self._loop: asyncio.AbstractEventLoop | None = None
        self._thread: threading.Thread | None = None
        self.keepalive = os.environ.get("OSMORELAY_BLE_KEEPALIVE") == "1"

    def start(self) -> None:
        self._thread = threading.Thread(target=self._run, name="ble-pairing", daemon=True)
        self._thread.start()

    def wait_for_credentials(self, timeout: float) -> WifiCredentials:
        if not self._got.wait(timeout):
            raise PairingError("The camera did not hand over its Wi-Fi details in time.")
        if self.credentials is None:
            raise PairingError(self.error or "Bluetooth pairing failed.")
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
        except Exception as exc:  # bleak raises a zoo of platform errors
            self.error = f"Bluetooth: {exc}"
            self.log(self.error)
        finally:
            self._got.set()
            loop.close()

    async def _session(self) -> None:
        self._stop = asyncio.Event()
        for attempt in range(1, CONNECT_ATTEMPTS + 1):
            outcome = await self._attempt(attempt)
            if outcome != "silent" or self._stop.is_set():
                return
            if attempt < CONNECT_ATTEMPTS:
                self.log(f"ble: camera silent for {SILENT_RECONNECT_AFTER:.0f}s; reconnecting "
                         f"({attempt + 1} of {CONNECT_ATTEMPTS})")
                await asyncio.sleep(1.0)
        self.error = ("Bluetooth connected, but the camera never answered. Close DJI Mimo on "
                      "your phone (or turn its Bluetooth off), restart the camera, then connect again.")
        self.log("ble: no reply from the camera after every attempt")

    async def _attempt(self, attempt: int) -> str:
        """One connection. Returns "done", "silent" (no reply at all) or "dropped"."""
        from bleak import BleakClient

        outbox: asyncio.Queue[tuple[float, bytes]] = asyncio.Queue()
        loop = asyncio.get_running_loop()

        def send(frame: bytes, delay: float) -> None:
            loop.call_soon_threadsafe(outbox.put_nowait, (loop.time() + delay, frame))

        def event(name: str, detail: object) -> None:
            if name == "credentials":
                self.credentials = detail  # type: ignore[assignment]
                self._got.set()
            self.on_event(name, detail)

        proto = PairingProtocol(send, event, self.pin)
        heard = {"n": 0}
        sent = {"n": 0}

        def notified(char, data: bytearray) -> None:
            heard["n"] += 1
            if heard["n"] <= 25:  # enough to see the handshake, not a flood
                self.log(f"ble: <- {describe(bytes(data))} on {str(char.uuid)[4:8] if hasattr(char, 'uuid') else char}")
            proto.on_notification(bytes(data))

        self.log(f"ble: connecting to {self.address}" + (f" (attempt {attempt})" if attempt > 1 else ""))
        async with BleakClient(self.address, timeout=20.0) as client:
            services = sorted(str(sv.uuid)[4:8] for sv in client.services)
            self.log(f"ble: services {', '.join(services) or 'none'}")
            if client.services.get_service(SERVICE) is None:
                self.log("ble: the camera has no fff0 service (wrong device, or DJI firmware hid it)")
            await client.start_notify(CHAR_NOTIFY, notified)
            try:
                await client.start_notify(CHAR_WRITE, notified)
            except Exception as exc:  # not every firmware notifies on fff5
                self.log(f"ble: fff5 notify unavailable ({exc})")
            await client.write_gatt_char(CHAR_NOTIFY, b"\x01\x00", response=True)
            await asyncio.sleep(0.2)
            self.log("ble: subscribed to fff4 + fff5")
            self.on_event("connected", None)
            proto.start()

            started = time.monotonic()
            retries = [2.5, 5.0]
            asked_again = False
            last_ping = time.monotonic()
            pending: list[tuple[float, bytes]] = []
            while not self._stop.is_set() and client.is_connected:
                while not outbox.empty():
                    pending.append(outbox.get_nowait())
                pending.sort(key=lambda item: item[0])
                now = loop.time()
                if pending and pending[0][0] <= now:
                    _, frame = pending.pop(0)
                    sent["n"] += 1
                    if sent["n"] <= 25:
                        self.log(f"ble: -> {describe(frame)}")
                    await client.write_gatt_char(CHAR_WRITE, frame, response=False)
                    await asyncio.sleep(WRITE_SPACING)
                    continue
                elapsed = time.monotonic() - started
                if heard["n"] == 0 and elapsed >= SILENT_RECONNECT_AFTER:
                    self.log(f"ble: sent {sent['n']} frames, heard nothing back")
                    break  # leaving the block disconnects; _session reconnects
                if retries and elapsed >= retries[0]:
                    retries.pop(0)
                    proto.retry_pairing()
                if proto.paired and not self._got.is_set() and not asked_again and elapsed > 6:
                    asked_again = True
                    proto.request_credentials_again()
                if self.keepalive and proto.paired and time.monotonic() - last_ping > 1.0:
                    last_ping = time.monotonic()
                    send(session_ping(SESSION_KEEPALIVE), 0.0)
                try:
                    await asyncio.wait_for(self._stop.wait(), timeout=0.05)
                except asyncio.TimeoutError:
                    pass
            silent = heard["n"] == 0 and not self._stop.is_set()
            if not silent and not client.is_connected and not self._got.is_set():
                self.error = "The camera dropped the Bluetooth connection."
        self.log("ble: disconnected")
        if silent:
            return "silent"
        return "done" if self._got.is_set() or self._stop.is_set() else "dropped"
