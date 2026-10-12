"""Save folder setting, folder picker and Show in Finder."""

from pathlib import Path

import pytest

import app as relay
from camera import places
from camera.places import PlaceError, Places, reveal, validate_folder


@pytest.fixture
def client(monkeypatch, tmp_path):
    monkeypatch.setattr(relay, "TOKEN", "places-token")
    monkeypatch.setattr(relay, "DATA_DIR", tmp_path / "data")
    monkeypatch.setattr(relay, "_offload", None)
    c = relay.app.test_client()
    c.environ_base["HTTP_AUTHORIZATION"] = "Bearer places-token"
    return c


def test_default_is_movies_osmorelay(tmp_path):
    assert places.DEFAULT_DESTINATION == Path.home() / "Movies" / "OsmoRelay"
    p = Places(tmp_path / "settings.json", default=tmp_path / "Movies" / "OsmoRelay")
    assert p.destination == tmp_path / "Movies" / "OsmoRelay"
    assert not p.destination.exists(), "nothing is created until it is used"
    assert p.ensure().is_dir()


def test_choice_persists_and_recent_keeps_the_previous_folder(tmp_path):
    settings = tmp_path / "settings.json"
    p = Places(settings, default=tmp_path / "default")
    (tmp_path / "default").mkdir()
    p.set_destination(str(tmp_path / "ssd"))
    again = Places(settings, default=tmp_path / "default")
    assert again.destination == (tmp_path / "ssd").resolve()
    assert str(tmp_path / "default") in again.recent


def test_recent_drops_folders_that_no_longer_exist(tmp_path):
    p = Places(tmp_path / "settings.json", default=tmp_path / "a")
    for name in ("b", "c"):
        p.set_destination(str(tmp_path / name))
    (tmp_path / "b").rmdir()
    assert str((tmp_path / "b").resolve()) not in p.recent


@pytest.mark.parametrize("raw", ["", "relative/path"])
def test_rejects_unusable_paths(raw):
    with pytest.raises(PlaceError):
        validate_folder(raw)


def test_rejects_a_file(tmp_path):
    f = tmp_path / "clip.mp4"
    f.write_bytes(b"x")
    with pytest.raises(PlaceError, match="is a file"):
        validate_folder(str(f))


def test_reveal_only_inside_save_folders(tmp_path):
    root = tmp_path / "footage"
    root.mkdir()
    clip = root / "DJI_0001.MP4"
    clip.write_bytes(b"x")
    calls = []
    reveal(clip, [root], run=lambda cmd, check: calls.append(cmd))
    assert calls and str(clip.resolve()) in calls[0]
    with pytest.raises(PlaceError, match="isn't inside"):
        reveal(tmp_path / "elsewhere", [root], run=lambda *a, **k: None)
    with pytest.raises(PlaceError, match="isn't inside"):
        reveal(root / ".." / "elsewhere", [root], run=lambda *a, **k: None)


def test_settings_api_round_trip(client, tmp_path):
    body = client.get("/api/settings").get_json()
    assert body["destination"].endswith("Movies/OsmoRelay")
    res = client.post("/api/settings/destination", json={"path": str(tmp_path / "ext")})
    assert res.status_code == 200
    assert client.get("/api/settings").get_json()["destination"] == str((tmp_path / "ext").resolve())
    assert client.post("/api/settings/destination", json={"path": "nope"}).status_code == 400


def test_choose_uses_the_native_picker_and_handles_cancel(client, tmp_path, monkeypatch):
    monkeypatch.setattr(places, "folder_chooser", lambda start: str(tmp_path / "picked"))
    body = client.post("/api/settings/destination/choose").get_json()
    assert body["destination"] == str((tmp_path / "picked").resolve())
    monkeypatch.setattr(places, "folder_chooser", lambda start: None)
    body = client.post("/api/settings/destination/choose").get_json()
    assert body["cancelled"] is True
    assert body["destination"] == str((tmp_path / "picked").resolve()), "cancel keeps the folder"


def test_reveal_api_refuses_paths_outside(client, monkeypatch):
    monkeypatch.setattr(places.subprocess, "run", lambda *a, **k: None)
    assert client.post("/api/reveal", json={}).status_code == 200  # the save folder itself
    assert client.post("/api/reveal", json={"path": "/etc/passwd"}).status_code == 400


def test_folder_cannot_change_mid_copy(client, monkeypatch):
    class Busy:
        finished = False

    monkeypatch.setattr(relay, "_offload", Busy())
    assert client.post("/api/settings/destination", json={"path": "/tmp"}).status_code == 409


def test_phone_uploads_land_in_the_save_folder(client, tmp_path):
    client.post("/api/settings/destination", json={"path": str(tmp_path / "footage")})
    first = client.post("/api/upload", data={"file": (__import__("io").BytesIO(b"one"), "clip.mp4")},
                        content_type="multipart/form-data").get_json()
    second = client.post("/api/upload", data={"file": (__import__("io").BytesIO(b"two"), "clip.mp4")},
                         content_type="multipart/form-data").get_json()
    assert Path(first["path"]).parent == (tmp_path / "footage").resolve()
    assert (first["name"], second["name"]) == ("clip.mp4", "clip-1.mp4")
    assert Path(second["path"]).read_bytes() == b"two"
    assert first["imported_to"] is None, "moving to the save folder is not library filing"


def test_phone_upload_stays_in_inbox_if_the_save_folder_is_unusable(client, tmp_path, monkeypatch):
    blocker = tmp_path / "not-a-folder"
    blocker.write_bytes(b"x")
    monkeypatch.setenv("OSMORELAY_DESTINATION", str(blocker))  # a file where the folder should be
    rec = client.post("/api/upload", data={"file": (__import__("io").BytesIO(b"keep"), "clip.mp4")},
                      content_type="multipart/form-data").get_json()
    assert Path(rec["path"]).read_bytes() == b"keep", "the upload is never lost"


def test_sorting_is_on_by_default_and_remembered(client):
    assert client.get("/api/settings").get_json()["sort_by_quality"] is True
    assert client.post("/api/settings/sorting", json={"enabled": False}).get_json()["sort_by_quality"] is False
    assert client.get("/api/settings").get_json()["sort_by_quality"] is False
