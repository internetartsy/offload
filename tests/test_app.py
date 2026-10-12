import io
import os
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as relay


@pytest.fixture(autouse=True)
def sandbox(tmp_path, monkeypatch):
    monkeypatch.setattr(relay, "INBOX", tmp_path / "inbox")
    monkeypatch.setattr(relay, "IMPORTED", tmp_path / "imported")
    relay.INBOX.mkdir(parents=True, exist_ok=True)
    with relay._lock:
        relay._sessions.clear()
        relay._active_code = None
    monkeypatch.delenv("OSMORELAY_LIBRARY", raising=False)
    yield tmp_path


@pytest.fixture
def library(sandbox, monkeypatch):
    """Opt in to auto-filing; off by default so files stay in the inbox."""
    root = sandbox / "library"
    monkeypatch.setenv("OSMORELAY_LIBRARY", str(root))
    return root


@pytest.fixture
def client():
    relay.app.config.update(TESTING=True)
    test_client = relay.app.test_client()
    test_client.environ_base["HTTP_AUTHORIZATION"] = f"Bearer {relay.TOKEN}"
    return test_client


def upload(client, name, data=b"x" * 1024):
    return client.post(
        "/api/upload",
        data={"file": (io.BytesIO(data), name)},
        content_type="multipart/form-data",
    )


class TestStatus:
    def test_reports_pairing_details(self, client):
        body = client.get("/api/status").get_json()
        assert len(body["code"]) == 6
        assert body["base_url"].startswith("http://")
        assert body["files"] == []

    def test_code_is_stable_within_session(self, client):
        assert client.get("/api/status").get_json()["code"] == \
               client.get("/api/status").get_json()["code"]

    def test_qr_is_a_png(self, client):
        res = client.get("/qr.png")
        assert res.status_code == 200
        assert res.mimetype == "image/png"


class TestUpload:
    def test_streams_file_to_disk(self, client, sandbox):
        res = upload(client, "DJI_0001.MP4", b"movie-bytes")
        assert res.status_code == 201
        body = res.get_json()
        assert body["bytes"] == 11
        assert body["kind"] == "video"
        written = Path(body["path"]).read_bytes()
        assert written == b"movie-bytes"

    def test_leaves_no_partial_file(self, client, sandbox):
        upload(client, "clip.MP4", b"abc")
        assert not list(relay.INBOX.glob("*.part"))

    @pytest.mark.parametrize(
        "name,kind",
        [
            ("a.mp4", "video"),
            ("a.MOV", "video"),
            ("a.insv", "video"),
            ("a.DNG", "photo"),
            ("a.heic", "photo"),
            ("a.wav", "audio"),
            ("a.bin", "other"),
        ],
    )
    def test_classifies_by_extension(self, client, name, kind):
        assert upload(client, name).get_json()["kind"] == kind

    def test_rejects_empty_submission(self, client):
        res = client.post("/api/upload", data={}, content_type="multipart/form-data")
        assert res.status_code == 400

    def test_rejects_blank_filename(self, client):
        assert upload(client, "").status_code == 400

    def test_same_name_twice_does_not_overwrite(self, client):
        first = upload(client, "clip.mp4", b"one").get_json()
        second = upload(client, "clip.mp4", b"two").get_json()
        assert first["name"] == "clip.mp4"
        assert second["name"] == "clip-1.mp4"
        assert Path(first["path"]).read_bytes() == b"one"

    @pytest.mark.parametrize("evil", ["../../etc/passwd", "/etc/passwd", "..\\..\\win.ini"])
    def test_blocks_path_traversal(self, client, sandbox, evil):
        body = upload(client, evil).get_json()
        resolved = Path(body["path"]).resolve()
        assert resolved.parent == relay._places().destination.resolve()  # the save folder
        assert ".." not in resolved.name


class TestRetrieval:
    def test_download_returns_the_bytes(self, client):
        rec = upload(client, "clip.mp4", b"payload").get_json()
        res = client.get(f"/api/files/{rec['id']}")
        assert res.data == b"payload"
        assert "attachment" in res.headers["Content-Disposition"]

    def test_unknown_id_is_404(self, client):
        assert client.get("/api/files/deadbeef").status_code == 404

    def test_reports_file_deleted_behind_its_back(self, client):
        rec = upload(client, "clip.mp4").get_json()
        os.remove(rec["path"])
        assert client.get(f"/api/files/{rec['id']}").status_code == 410


class TestLibrary:
    def test_filing_moves_file_into_library(self, client, library):
        rec = upload(client, "clip.mp4", b"data").get_json()
        filed = Path(rec["imported_to"])
        assert filed.exists() and filed.parent.name == "video"
        assert filed.read_bytes() == b"data"

    def test_library_folders_split_by_media_type(self, client, library):
        upload(client, "a.mp4")
        upload(client, "b.dng")
        assert (library / "video").is_dir()
        assert (library / "photo").is_dir()

    def test_nothing_is_imported_without_a_library(self, client):
        rec = upload(client, "clip.mp4").get_json()
        assert rec["imported_to"] is None
        assert Path(rec["path"]).exists()

    def test_manual_filing_is_a_noop_without_a_library(self, client):
        rec = upload(client, "clip.mp4").get_json()
        assert client.post(f"/api/files/{rec['id']}/import").status_code == 409

    def test_manual_filing_routes_an_archived_file(self, client, library):
        rec = upload(client, "clip.mp4").get_json()
        filed = client.post(f"/api/files/{rec['id']}/import").get_json()
        assert Path(filed["imported_to"]).exists()


class TestClassification:
    def test_maps_known_camera_extensions(self):
        assert relay.classify(Path("clip.insvbin")) == "video"
        assert relay.classify(Path("shot.cr3")) == "photo"

    def test_falls_back_to_other(self):
        assert relay.classify(Path("notes.txt")) == "other"

    def test_is_case_insensitive(self):
        assert relay.classify(Path("SHOT.NEF")) == "photo"


class TestNaming:
    def test_escapes_unicode_and_spaces(self, tmp_path):
        out = relay.unique_path(tmp_path, "Дрифт сегмент 01.mp4")
        assert out.parent == tmp_path
        assert "/" not in out.name

    def test_numbers_collisions_without_gaps(self, tmp_path):
        (tmp_path / "a.mp4").write_bytes(b"")
        (tmp_path / "a-1.mp4").write_bytes(b"")
        assert relay.unique_path(tmp_path, "a.mp4").name == "a-2.mp4"


class TestPages:
    @pytest.mark.parametrize("route", ["/", "/send"])
    def test_pages_render(self, client, route):
        res = client.get(route)
        assert res.status_code == 200
        assert b"OsmoRelay" in res.data

    def test_send_page_carries_the_pairing_code(self, client):
        code = client.get("/api/status").get_json()["code"]
        assert code.encode() in client.get("/send").data