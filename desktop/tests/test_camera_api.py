"""The /api/camera endpoints and the React shell at /."""

import time

import pytest

import app as relay
from camera import scanner


@pytest.fixture
def client(monkeypatch, tmp_path):
    monkeypatch.setattr(relay, "TOKEN", "camera-test-token")
    monkeypatch.setattr(relay, "DATA_DIR", tmp_path)
    monkeypatch.setattr(relay, "_offload", None)
    monkeypatch.setenv("OSMORELAY_DEMO_FILE_BYTES", "40000")
    monkeypatch.setattr(scanner, "scan", lambda seconds=6: [])
    c = relay.app.test_client()
    c.environ_base["HTTP_AUTHORIZATION"] = "Bearer camera-test-token"
    yield c
    if relay._offload is not None and not relay._offload.finished:
        relay._offload.cancel()
        relay._offload.join(10)
    if relay._demo_camera is not None:
        relay._demo_camera.stop()
        relay._demo_camera = None


def _wait_phase(client, phase, timeout=30):
    deadline = time.time() + timeout
    while time.time() < deadline:
        state = client.get("/api/camera/offload").get_json()
        if state["phase"] == phase:
            return state
        assert state["phase"] not in ("done", "error", "cancelled"), state
        time.sleep(0.1)
    raise AssertionError(f"never reached {phase}")


def _wait(client, timeout=90):
    deadline = time.time() + timeout
    while time.time() < deadline:
        state = client.get("/api/camera/offload").get_json()
        if state["phase"] in ("done", "error", "cancelled"):
            return state
        time.sleep(0.2)
    raise AssertionError("offload did not finish")


def test_idle_before_anything_runs(client):
    assert client.get("/api/camera/offload").get_json() == {"phase": "idle"}


def test_capabilities_list_models(client):
    caps = client.get("/api/camera/capabilities").get_json()
    assert "Osmo Pocket 4 Pro" in {m["name"] for m in caps["models"]}
    assert caps["demo"] is True
    assert caps["version"] == (relay.BASE_DIR / "VERSION").read_text().strip()


def test_scan_offers_the_demo_camera(client):
    cams = client.post("/api/camera/scan").get_json()["cameras"]
    assert any(c.get("demo") for c in cams)


def test_scan_reports_bluetooth_errors_without_failing(client, monkeypatch):
    def boom(seconds=6):
        raise RuntimeError("Bluetooth needs the packaged Offload.app")

    monkeypatch.setattr(scanner, "scan", boom)
    body = client.post("/api/camera/scan").get_json()
    assert "packaged" in body["error"] and body["cameras"]


def test_start_requires_an_id(client):
    assert client.post("/api/camera/offload", json={}).status_code == 400


def test_unknown_camera_is_refused(client):
    res = client.post("/api/camera/offload", json={"id": "x", "name": "Toaster"})
    assert res.status_code == 400


def test_demo_offload_end_to_end(client, tmp_path):
    res = client.post("/api/camera/offload", json={"id": relay.DEMO_CAMERA_ID})
    assert res.status_code == 202
    assert client.post("/api/camera/offload", json={"id": relay.DEMO_CAMERA_ID}).status_code == 409
    state = _wait_phase(client, "choosing")
    assert client.post("/api/camera/offload/select", json={"paths": "nope"}).status_code == 400
    everything = [f["path"] for f in state["files"]]
    assert client.post("/api/camera/offload/select", json={"paths": everything}).get_json() == {"selected": 45}
    assert client.post("/api/camera/offload/select", json={"paths": []}).status_code == 409  # already chosen
    state = _wait(client)
    assert state["phase"] == "done", state["error"]
    assert state["totals"]["copied"] == 45
    assert len(list((tmp_path / "demo-inbox").glob("*/*.MP4"))) == 45  # sorted by quality (default on)
    assert (tmp_path / "demo-inbox" / "4K 60fps Landscape").is_dir()


def test_cancel_when_idle_is_a_conflict(client):
    assert client.post("/api/camera/offload/cancel").status_code == 409
    assert client.post("/api/camera/offload/select", json={"paths": []}).status_code == 409
    assert client.post("/api/camera/offload/file/stop", json={"path": "/x"}).status_code == 409
    assert client.post("/api/camera/offload/file/resume", json={"path": "/x"}).status_code == 409


def test_file_stop_needs_a_known_path(client):
    client.post("/api/camera/offload", json={"id": relay.DEMO_CAMERA_ID})
    _wait_phase(client, "choosing")
    assert client.post("/api/camera/offload/file/stop", json={}).status_code == 400
    assert client.post("/api/camera/offload/file/stop", json={"path": "/nope.MP4"}).status_code == 409


def test_home_serves_the_web_app_with_boot_config(client):
    if not relay.WEB_INDEX.exists():
        pytest.skip("web bundle not built")
    body = client.get("/").data
    assert b'id="root"' in body and b"window.__OSMO__" in body
    assert b"camera-test-token" not in body, "the token must not be embedded in the page"


def test_home_explains_how_to_build_the_ui_when_missing(client, monkeypatch, tmp_path):
    monkeypatch.setattr(relay, "WEB_INDEX", tmp_path / "missing.html")
    res = client.get("/")
    assert res.status_code == 503 and b"npm run build" in res.data
