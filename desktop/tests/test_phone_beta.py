"""Beta: receive from phone, inside Offload."""

import http.client
import json
from pathlib import Path

import pytest

import app as relay
import phone_beta


@pytest.fixture
def client(monkeypatch, tmp_path):
    import receiver

    monkeypatch.setattr(relay, "TOKEN", "beta-token")
    monkeypatch.setattr(receiver, "INBOX", tmp_path / "inbox")
    monkeypatch.setattr(receiver, "PARTIALS", tmp_path / "inbox" / ".partials")
    monkeypatch.setattr(receiver, "TOKEN", "phone-token")
    c = relay.app.test_client()
    c.environ_base["HTTP_AUTHORIZATION"] = "Bearer beta-token"
    yield c
    phone_beta.stop()


def test_off_by_default(client):
    body = client.get("/api/beta/phone").get_json()
    assert body == {"enabled": False, "running": False}


def test_switch_starts_and_stops_the_receiver_and_is_remembered(client):
    on = client.post("/api/beta/phone", json={"enabled": True}).get_json()
    assert on["enabled"] and on["running"] and "/send?token=phone-token" in on["url"]
    assert relay._beta_phone_enabled() is True
    assert client.get("/api/beta/phone/qr.png").data[:8] == b"\x89PNG\r\n\x1a\n"
    off = client.post("/api/beta/phone", json={"enabled": False}).get_json()
    assert off == {"enabled": False, "running": False}
    assert client.get("/api/beta/phone/qr.png").status_code == 409


def test_a_phone_upload_lands_in_the_save_folder(client, tmp_path, monkeypatch):
    monkeypatch.setenv("OSMORELAY_DESTINATION", str(tmp_path / "footage"))
    on = client.post("/api/beta/phone", json={"enabled": True}).get_json()
    port = int(on["host"].rsplit(":", 1)[1])
    body = b"--b\r\nContent-Disposition: form-data; name=\"file\"; filename=\"clip.mp4\"\r\n\r\nhello\r\n--b--\r\n"
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    conn.request("POST", "/api/upload", body=body, headers={
        "Content-Type": "multipart/form-data; boundary=b", "Authorization": "Bearer phone-token"})
    record = json.loads(conn.getresponse().read())
    conn.close()
    assert Path(record["path"]).read_bytes() == b"hello"
    assert Path(record["path"]).parent.resolve() == (tmp_path / "footage").resolve()
    files = client.get("/api/beta/phone").get_json()["files"]
    assert files and files[0]["name"] == "clip.mp4"


def test_the_phone_side_cannot_stop_offload(client):
    on = client.post("/api/beta/phone", json={"enabled": True}).get_json()
    port = int(on["host"].rsplit(":", 1)[1])
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    conn.request("POST", "/api/shutdown", headers={"Authorization": "Bearer phone-token"})
    assert conn.getresponse().status == 403
    conn.close()
