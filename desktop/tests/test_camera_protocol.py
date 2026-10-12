"""DUML framing, manifest decoding, model detection, pairing and Wi-Fi join."""

import subprocess
from pathlib import Path

import pytest

from camera import duml, manifest, models, wifi
from camera.ble_pair import PairingProtocol, WifiCredentials, pairing_frame
from camera.datalink import list_command, routing_header, udp_header

FIXTURES = Path(__file__).parent / "fixtures" / "osmosis"
DEMO_MANIFEST = Path(__file__).parent.parent / "camera" / "demo_manifest.bin"


def _sample(name: str) -> bytes:
    """A captured manifest. The Pocket 4 one is the demo camera's data (kept once)."""
    return (DEMO_MANIFEST if name == "op4_45" else FIXTURES / f"{name}.bin").read_bytes()

# Frames published in the Osmosis protocol notes (MEDIA_PROTOCOL.md).
PUBLISHED = [
    "55110492020100a040020c01010001b63b",
    "551c041b022800a0400088170008237b41505000000000000002d9e6",
    "551204c7020300a04003da05ffffffff4490",
    "550d0433024800a0800000017e",
]


@pytest.mark.parametrize("hexframe", PUBLISHED)
def test_published_frames_round_trip(hexframe):
    raw = bytes.fromhex(hexframe)
    assert duml.decode(raw).encode() == raw


def test_frame_built_from_parts_matches_capture():
    frame = duml.Frame(duml.address(0x01, 0), 0xA000, duml.make_type(0x02, 0x0C), bytes.fromhex("01010001"))
    assert frame.encode().hex() == PUBLISHED[0]


def test_corrupt_frame_is_rejected():
    raw = bytearray.fromhex(PUBLISHED[0])
    raw[12] ^= 0xFF
    with pytest.raises(ValueError):
        duml.decode(bytes(raw))


def test_scan_finds_frames_behind_transport_headers_and_skips_stray_sof():
    a, b = bytes.fromhex(PUBLISHED[0]), bytes.fromhex(PUBLISHED[2])
    stream = b"\x55\x10\x00" + b"\x00" * 17 + a + b"\x55\x55" + b
    found = duml.scan(stream)
    assert [(f.cmd_set, f.cmd_id) for f in found] == [(0x02, 0x0C), (0x03, 0xDA)]


def test_response_swaps_target_and_keeps_id():
    req = duml.Frame(0x0207, 0x1234, duml.make_type(0x07, 0x46), b"\x01")
    resp = req.response()
    assert resp.target == 0x0702 and resp.msg_id == 0x1234 and resp.flags == duml.RESPONSE


def test_transport_headers():
    head = udp_header(0x05, 20, 0xBEEF, 0x1238)
    assert len(head) == 8 and head[0] | (head[1] << 8) == 0x8000 | 28
    xor = 0
    for byte in head[:7]:
        xor ^= byte
    assert head[7] == xor
    routing = routing_header(0x1238, 3)
    assert routing[:4] == bytes.fromhex("30123812") and routing[8] == 3


def test_list_command_places_counter_cursor_and_page_size():
    cmd = list_command(2, 0x40101E80)
    assert cmd[4] == 2 and cmd[10:14] == (0x40101E80).to_bytes(4, "little") and cmd[14] == 45


def _golden(name):
    rows = (FIXTURES / f"{name}.bin.golden.txt").read_text().splitlines()
    return [r.split("|") for r in rows if r.strip()]


@pytest.mark.parametrize("name", ["op4_45", "oa4_45", "nano_45", "op3_29", "xtra_13"])
def test_manifest_matches_osmosis_golden(name):
    files = manifest.decode(manifest.reassemble(_sample(name)))
    by_name = {f.name: f for f in files}
    gold = _golden(name)
    assert len(files) == len(gold)
    for row in gold:
        f = by_name[row[0]]
        assert f.size == int(row[4]), row[0]
        if int(row[2], 16):
            assert f.handle == int(row[2], 16), row[0]


def test_manifest_url_path_uses_extension_and_storage():
    f = manifest.MediaFile(path="DCIM/DJI_001/DJI_20260714225011_0078_D", ext="MP4", storage=1)
    assert f.name == "DJI_20260714225011_0078_D.MP4"
    assert f.url_path() == "/v2?storage=1&path=DCIM/DJI_001/DJI_20260714225011_0078_D.MP4"


def test_pocket4_pro_new_format_advert():
    # OsmoPocket4P payload from the Osmosis notes: classic id 0, product type 218 at [10:12].
    payload = bytes.fromhex("000000ee0004bd6e5620da000010")
    assert models.model_id_from_payload(payload) == 0x0022
    advert = models.classify("uuid", "OsmoPocket4P-6E55", -50, {0x08AA: payload})
    assert advert.model.name == "Osmo Pocket 4 Pro" and advert.model.verified


def test_classic_advert_and_unsupported_360():
    assert models.classify("u", "OsmoAction4-1", -60, {0x08AA: b"\x14\x00"}).model.name == "Osmo Action 4"
    advert = models.classify("u", "Osmo360-1", -60, {0x08AA: b"\x17\x00"})
    assert advert.model is None and not advert.to_dict()["supported"]
    assert models.classify("u", "Headphones", -40, {0x004C: b"\x01"}) is None


def _decode_all(sent):
    return [duml.decode(frame) for frame, _delay in sent]


def test_pairing_happy_path_already_paired():
    sent, events = [], []
    proto = PairingProtocol(lambda f, d: sent.append((f, d)), lambda n, x: events.append((n, x)))
    proto.start()
    assert [(f.cmd_set, f.cmd_id) for f in _decode_all(sent)] == [(0x00, 0x2B), (0x07, 0x45)]
    camera = 0x0207
    proto.on_notification(duml.Frame(camera, 0x8092, duml.make_type(0x07, 0x45, 0xC0), b"\x00\x01").encode())
    assert ("paired", None) in events
    queries = [(f.cmd_set, f.cmd_id) for f in _decode_all(sent)[2:]]
    assert queries == [(0x53, 0x10), (0x07, 0x07), (0x07, 0x0E)]
    proto.on_notification(duml.Frame(camera, 0x8007, duml.make_type(0x07, 0x07, 0xC0),
                                     b"\x00" + duml.pack_string("OsmoPocket4P-6E55")).encode())
    proto.on_notification(duml.Frame(camera, 0x800E, duml.make_type(0x07, 0x0E, 0xC0),
                                     b"\x00" + duml.pack_string("s3cretpw")).encode())
    assert events[-1] == ("credentials", WifiCredentials("OsmoPocket4P-6E55", "s3cretpw"))


def test_pairing_first_time_needs_approval_and_answers_requests():
    sent, events = [], []
    proto = PairingProtocol(lambda f, d: sent.append((f, d)), lambda n, x: events.append((n, x)))
    proto.on_notification(duml.Frame(0x0207, 1, duml.make_type(0x07, 0x45, 0xC0), b"\x00\x02").encode())
    assert events == [("approve", None)]
    # The approval arrives as a REQUEST and must be answered.
    proto.on_notification(duml.Frame(0x0207, 0x55, duml.make_type(0x07, 0x46), b"\x01").encode())
    reply = duml.decode(sent[0][0])
    assert reply.flags == duml.RESPONSE and reply.msg_id == 0x55 and reply.target == 0x0702
    assert ("paired", None) in events
    # A device-info request gets the APP identity.
    proto.on_notification(duml.Frame(0x0207, 0x60, duml.make_type(0x00, 0x81), b"").encode())
    assert duml.decode(sent[-1][0]).payload[1:4] == b"APP"


def test_pairing_frame_carries_identifier_and_pin():
    frame = duml.decode(pairing_frame("osmo"))
    assert (frame.cmd_set, frame.cmd_id, frame.target) == (0x07, 0x45, 0x0702)
    assert frame.payload.endswith(b"\x04osmo")


def _runner(outputs):
    calls = []

    def run(cmd):
        calls.append(cmd)
        out = outputs.get(cmd[1], "")
        return subprocess.CompletedProcess(cmd, 0, stdout=out, stderr="")

    return run, calls


def test_wifi_join_macos_uses_wifi_interface():
    run, calls = _runner({"-listallhardwareports": "Hardware Port: Wi-Fi\nDevice: en1\n"})
    wifi.join("OsmoPocket4P-6E55", "pw", run=run, platform="darwin")
    assert calls[-1] == ["networksetup", "-setairportnetwork", "en1", "OsmoPocket4P-6E55", "pw"]


def test_wifi_join_macos_reports_failure_despite_exit_zero():
    run, _ = _runner({"-listallhardwareports": "Hardware Port: Wi-Fi\nDevice: en0\n",
                      "-setairportnetwork": "Could not find network OsmoPocket4P-6E55."})
    with pytest.raises(wifi.JoinError, match="Could not find"):
        wifi.join("OsmoPocket4P-6E55", "pw", run=run, platform="darwin")


def test_wifi_join_unsupported_platform_falls_back_to_manual(monkeypatch):
    monkeypatch.setattr(wifi, "camera_reachable", lambda *_a, **_k: False)
    assert wifi.join_and_wait("x", "y", "192.0.2.1", platform="plan9", sleep=lambda _s: None) is False


@pytest.mark.parametrize("name", ["op4_45", "oa4_45", "nano_45", "op3_29", "xtra_13"])
def test_video_resolution_and_fps_match_golden(name):
    files = {f.name: f for f in manifest.decode(manifest.reassemble(_sample(name)))}
    for row in _golden(name):
        if row[1] in ("MP4", "MOV"):
            f = files[row[0]]
            assert (f.resolution or "") == row[5], row[0]
            assert (f"{f.fps}fps" if f.fps else "") == row[6], row[0]


@pytest.mark.parametrize("resolution,label", [
    ("3840x2160", "4K"), ("3840x2880", "4K"), ("2688x1512", "2.7K"), ("1920x1080", "1080p"),
    ("1080x1920", "1080p"), ("3072x3072", "3K"), (None, None),
])
def test_resolution_labels(resolution, label):
    assert manifest.resolution_label(resolution) == label


@pytest.mark.parametrize("resolution,fps,ext,expected", [
    ("3840x2160", 60, "MP4", "4K 60fps Landscape"),
    ("1080x1920", 30, "MP4", "1080p 30fps Portrait"),
    ("1920x1080", 30, "MP4", "1080p 30fps Landscape"),
    ("2160x2160", 30, "MP4", "2160p 30fps Square"),
    ("1920x1080", 120, "MP4", "Slow motion 1080p 120fps Landscape"),
    ("3840x2160", 120, "MP4", "Slow motion 4K 120fps Landscape"),
    ("1080x1920", 240, "MP4", "Slow motion 1080p 240fps Portrait"),
    ("3840x2160", 100, "MP4", "Slow motion 4K 100fps Landscape"),
    ("3840x2160", 60, "MOV", "4K 60fps Landscape"),
    (None, None, "MP4", "Video"),
    (None, None, "JPG", "Photos"),
    (None, None, "", "Other"),
])
def test_quality_category(resolution, fps, ext, expected):
    f = manifest.MediaFile(path="DCIM/DJI_001/DJI_X", ext=ext, resolution=resolution, fps=fps)
    assert f.category == expected


def test_wifi_join_windows_adds_a_profile_then_connects():
    calls, seen_files = [], []

    def run(cmd):
        calls.append(cmd)
        if cmd[:4] == ["netsh", "wlan", "add", "profile"]:
            path = cmd[4].split("=", 1)[1]
            seen_files.append(path)
            profile = Path(path).read_text()
            assert "<name>Osmo &amp; Co</name>" in profile, "SSID is XML-escaped"
            assert "<keyMaterial>p&lt;w</keyMaterial>" in profile
            assert "WPA2PSK" in profile and "AES" in profile
        return subprocess.CompletedProcess(cmd, 0, stdout="ok", stderr="")

    wifi.join("Osmo & Co", "p<w", run=run, platform="win32")
    assert calls[1] == ["netsh", "wlan", "connect", "name=Osmo & Co", "ssid=Osmo & Co"]
    assert not Path(seen_files[0]).exists(), "the profile file holding the key is deleted"


def test_wifi_join_windows_reports_a_refused_profile():
    def run(cmd):
        return subprocess.CompletedProcess(cmd, 1, stdout="The parameter is incorrect.", stderr="")

    with pytest.raises(wifi.JoinError, match="parameter is incorrect"):
        wifi.join("OsmoPocket4P-6E55", "pw", run=run, platform="win32")
