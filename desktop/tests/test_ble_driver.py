"""BlePairing over a fake bleak client: a camera that answers, and one that stays silent."""

import sys
import types

import pytest

from camera import ble_pair, duml
from camera.ble_pair import BlePairing, PairingError, WifiCredentials

CAMERA = 0x0207


class _Char:
    def __init__(self, uuid):
        self.uuid = uuid


class _Services(list):
    def get_service(self, uuid):
        return next((s for s in self if s.uuid == uuid), None)


class FakeClient:
    """Stands in for bleak.BleakClient. `answers` decides whether the camera replies."""

    connects = 0
    answers = True

    def __init__(self, address, timeout=20.0):
        self.services = _Services([_Char(ble_pair.SERVICE)])
        self.is_connected = False
        self._callbacks = {}

    async def __aenter__(self):
        FakeClient.connects += 1
        self.is_connected = True
        return self

    async def __aexit__(self, *exc):
        self.is_connected = False

    async def start_notify(self, uuid, callback):
        self._callbacks[uuid] = callback

    async def write_gatt_char(self, uuid, data, response=False):
        frame = duml.try_decode(data)
        if not FakeClient.answers or frame is None or uuid != ble_pair.CHAR_WRITE:
            return
        notify = self._callbacks[ble_pair.CHAR_NOTIFY]
        char = _Char(ble_pair.CHAR_NOTIFY)
        if (frame.cmd_set, frame.cmd_id) == (0x07, 0x45):
            notify(char, duml.Frame(CAMERA, frame.msg_id, duml.make_type(0x07, 0x45, 0xC0), b"\x00\x01").encode())
        elif (frame.cmd_set, frame.cmd_id) == (0x07, 0x07):
            notify(char, duml.Frame(CAMERA, frame.msg_id, duml.make_type(0x07, 0x07, 0xC0),
                                    b"\x00" + duml.pack_string("OsmoPocket4P-715B")).encode())
        elif (frame.cmd_set, frame.cmd_id) == (0x07, 0x0E):
            notify(char, duml.Frame(CAMERA, frame.msg_id, duml.make_type(0x07, 0x0E, 0xC0),
                                    b"\x00" + duml.pack_string("s3cretpw")).encode())


@pytest.fixture
def fake_bleak(monkeypatch):
    FakeClient.connects = 0
    monkeypatch.setitem(sys.modules, "bleak", types.SimpleNamespace(BleakClient=FakeClient))
    monkeypatch.setattr(ble_pair, "SILENT_RECONNECT_AFTER", 0.3)
    return FakeClient


def _pair(log):
    events = []
    pairing = BlePairing("FAKE-ADDRESS", lambda n, d: events.append(n), log.append)
    pairing.start()
    return pairing, events


def test_answering_camera_hands_over_wifi_and_logs_the_handshake(fake_bleak):
    fake_bleak.answers = True
    log = []
    pairing, events = _pair(log)
    try:
        creds = pairing.wait_for_credentials(10)
    finally:
        pairing.close()
    assert creds == WifiCredentials("OsmoPocket4P-715B", "s3cretpw")
    assert fake_bleak.connects == 1
    assert "paired" in events
    assert any(line.startswith("ble: -> 0x07/0x45") for line in log)
    assert any(line.startswith("ble: <- 0x07/0x45 reply") for line in log)
    assert any("services fff0" in line for line in log)


def test_silent_camera_reconnects_then_explains(fake_bleak):
    fake_bleak.answers = False
    log = []
    pairing, _ = _pair(log)
    try:
        with pytest.raises(PairingError) as err:
            pairing.wait_for_credentials(20)
    finally:
        pairing.close()
    assert fake_bleak.connects == ble_pair.CONNECT_ATTEMPTS
    assert "never answered" in str(err.value) and "DJI Mimo" in str(err.value)
    assert any("heard nothing back" in line for line in log)
    assert sum("reconnecting" in line for line in log) == ble_pair.CONNECT_ATTEMPTS - 1
