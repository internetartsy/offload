"""Save folder setting, folder picker and Show in Finder."""

from pathlib import Path

import sys

import pytest

import app as relay
import places
from places import PlaceError, Places, reveal, validate_folder


@pytest.fixture
def client(monkeypatch, tmp_path):
    monkeypatch.setattr(relay, "TOKEN", "places-token")
    monkeypatch.setattr(relay, "DATA_DIR", tmp_path / "data")
    monkeypatch.setattr(relay, "_offload", None)
    c = relay.app.test_client()
    c.environ_base["HTTP_AUTHORIZATION"] = "Bearer places-token"
    return c


def test_default_is_movies_osmorelay(tmp_path):
    assert places.DEFAULT_DESTINATION == Path.home() / "Movies" / "Offload"
    p = Places(tmp_path / "settings.json", default=tmp_path / "Movies" / "Offload")
    assert p.destination == tmp_path / "Movies" / "Offload"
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
    # macOS and Windows select the file; Linux file managers open its folder.
    shown = str((clip.parent if sys.platform.startswith("linux") else clip).resolve())
    assert calls and any(shown in arg for arg in calls[0])  # Windows: "/select,<path>"
    with pytest.raises(PlaceError, match="isn't inside"):
        reveal(tmp_path / "elsewhere", [root], run=lambda *a, **k: None)
    with pytest.raises(PlaceError, match="isn't inside"):
        reveal(root / ".." / "elsewhere", [root], run=lambda *a, **k: None)


def test_settings_api_round_trip(client, tmp_path):
    body = client.get("/api/settings").get_json()
    assert Path(body["destination"]).parts[-2:] == ("Movies", "Offload")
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


def test_sorting_is_on_by_default_and_remembered(client):
    assert client.get("/api/settings").get_json()["sort_by_quality"] is True
    assert client.post("/api/settings/sorting", json={"enabled": False}).get_json()["sort_by_quality"] is False
    assert client.get("/api/settings").get_json()["sort_by_quality"] is False


def test_reveal_never_opens_a_real_window_in_tests(tmp_path, monkeypatch):
    """Regression: reveal() once bound the real subprocess.run as a default
    argument, so the test stub missed it and Finder opened on every run."""
    calls = []
    monkeypatch.setattr(places.subprocess, "run", lambda cmd, **kw: calls.append(cmd))
    root = tmp_path / "footage"
    root.mkdir()
    reveal(root, [root])  # no run= given: must still go through the stub
    assert calls and calls[0][0] in ("open", "explorer", "xdg-open")
