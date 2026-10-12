import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as relay


@pytest.fixture(autouse=True)
def sandbox(tmp_path, monkeypatch):
    partials = tmp_path / "inbox" / ".partials"
    monkeypatch.setattr(relay, "INBOX", tmp_path / "inbox")
    monkeypatch.setattr(relay, "IMPORTED", tmp_path / "imported")
    monkeypatch.setattr(relay, "PARTIALS", partials)
    monkeypatch.delenv("OSMORELAY_LIBRARY", raising=False)
    relay.INBOX.mkdir(parents=True, exist_ok=True)
    partials.mkdir(parents=True, exist_ok=True)
    with relay._lock:
        relay._sessions.clear()
        relay._active_code = None
    yield tmp_path


@pytest.fixture
def client():
    relay.app.config.update(TESTING=True)
    test_client = relay.app.test_client()
    test_client.environ_base["HTTP_AUTHORIZATION"] = f"Bearer {relay.TOKEN}"
    return test_client


PAYLOAD = bytes(range(256)) * 40  # 10240 bytes, non-uniform so offsets matter


def start(client, name="clip.mp4", size=None, fingerprint="fp-1"):
    return client.post(
        "/api/upload/init",
        json={
            "name": name,
            "size": len(PAYLOAD) if size is None else size,
            "fingerprint": fingerprint,
        },
    )


def push(client, uid, offset, payload):
    return client.post(
        f"/api/upload/{uid}/chunk?offset={offset}",
        data=payload,
        content_type="application/octet-stream",
    )


def feed_whole(client, uid, payload=PAYLOAD, size=None):
    """Split into 1 KiB slices, the way the phone client does."""
    total = size or len(payload)
    for offset in range(0, total, 1024):
        push(client, uid, offset, payload[offset:offset + 1024])


# ---------------------------------------------------------------- range math


class TestRangeMath:
    def test_empty_means_whole_file_missing(self):
        assert relay.missing_ranges([], 100) == [[0, 99]]

    def test_full_coverage_leaves_nothing(self):
        assert relay.missing_ranges([[0, 99]], 100) == []

    def test_finds_a_hole_in_the_middle(self):
        assert relay.missing_ranges([[0, 49], [50, 99]], 100) == []
        assert relay.missing_ranges([[0, 39], [50, 99]], 100) == [[40, 49]]

    def test_adjacent_ranges_coalesce(self):
        assert relay.merge_ranges([[0, 10], [11, 20]]) == [[0, 20]]

    def test_overlapping_ranges_coalesce(self):
        assert relay.merge_ranges([[0, 20], [10, 30]]) == [[0, 30]]

    def test_ranges_stay_sorted(self):
        assert relay.merge_ranges([[30, 40], [0, 10]]) == [[0, 10], [30, 40]]

    def test_tail_gap_is_reported(self):
        assert relay.missing_ranges([[0, 49]], 100) == [[50, 99]]

    def test_counts_coverage_without_double_counting(self):
        assert relay.covered_bytes([[0, 20], [10, 30]]) == 31

    def test_empty_file_is_already_complete(self):
        assert relay.missing_ranges([], 0) == []


# -------------------------------------------------------------------- init


class TestInit:
    def test_reports_everything_missing_for_a_new_upload(self, client):
        body = start(client).get_json()
        assert body["missing"] == [[0, len(PAYLOAD) - 1]]
        assert body["resumed"] is False
        assert body["chunk_size"] >= 1024

    def test_zero_byte_upload_is_complete_immediately(self, client):
        body = start(client, size=0).get_json()
        assert body["missing"] == []

    def test_second_identical_request_resumes_rather_than_restarts(self, client):
        first = start(client).get_json()
        push(client, first["id"], 0, PAYLOAD[:4096])
        again = start(client).get_json()
        assert again["id"] == first["id"]
        assert again["resumed"] is True
        assert again["missing"] == [[4096, len(PAYLOAD) - 1]]

    def test_different_file_does_not_steal_a_partial(self, client):
        first = start(client, fingerprint="fp-1").get_json()
        other = start(client, name="other.mp4", fingerprint="fp-2").get_json()
        assert other["id"] != first["id"]

    def test_same_name_different_size_is_a_separate_upload(self, client):
        first = start(client, fingerprint="fp-1").get_json()
        second = start(client, size=len(PAYLOAD) + 1, fingerprint="fp-1").get_json()
        assert second["id"] != first["id"]

    @pytest.mark.parametrize(
        "body",
        [
            {"size": 10},
            {"name": "", "size": 10},
            {"name": "a.mp4", "size": -1},
            {"name": "a.mp4", "size": "lots"},
        ],
    )
    def test_rejects_bad_init_payloads(self, client, body):
        assert client.post("/api/upload/init", json=body).status_code == 400

    def test_rejects_non_json_body(self, client):
        assert client.post("/api/upload/init", data="nope").status_code == 400

    @pytest.mark.parametrize("evil", ["../escape", "..\\win", "/etc/passwd"])
    def test_sanitises_traversal_in_the_declared_name(self, client, evil):
        """Whatever the client declares, the file lands inside the save folder."""
        uid = start(client, name=evil, size=10).get_json()["id"]
        feed_whole(client, uid, payload=b"x" * 10, size=10)
        record = client.post(f"/api/upload/{uid}/finalize").get_json()

        landed = Path(record["path"]).resolve()
        assert landed.parent == relay._places().destination.resolve()
        assert "/" not in landed.name and "\\" not in landed.name
        assert ".." not in landed.name


# ------------------------------------------------------------------- chunks


class TestChunks:
    def test_chunk_lands_at_the_right_offset(self, client):
        uid = start(client).get_json()["id"]
        push(client, uid, 512, b"Z" * 128)
        data = (relay.PARTIALS / f"{uid}.part").read_bytes()
        assert data[512:640] == b"Z" * 128
        assert data[:512] == b"\x00" * 512

    def test_out_of_order_chunks_are_reassembled(self, client):
        uid = start(client).get_json()["id"]
        push(client, uid, 8192, PAYLOAD[8192:])
        push(client, uid, 0, PAYLOAD[:8192])
        state = client.get(f"/api/upload/{uid}").get_json()
        assert state["missing"] == []

    def test_duplicate_chunk_is_absorbed(self, client):
        uid = start(client).get_json()["id"]
        push(client, uid, 0, PAYLOAD[:1024])
        push(client, uid, 0, PAYLOAD[:1024])
        state = client.get(f"/api/upload/{uid}").get_json()
        assert state["missing"] == [[1024, len(PAYLOAD) - 1]]
        assert state["received_bytes"] == 1024

    def test_chunk_past_the_end_is_refused(self, client):
        uid = start(client).get_json()["id"]
        assert push(client, uid, len(PAYLOAD), b"x").status_code == 416

    def test_negative_offset_is_refused(self, client):
        uid = start(client).get_json()["id"]
        assert push(client, uid, -1, b"x").status_code == 416

    def test_empty_chunk_is_refused(self, client):
        uid = start(client).get_json()["id"]
        assert push(client, uid, 0, b"").status_code == 400

    def test_unknown_id_is_404(self, client):
        assert push(client, "0" * 16, 0, b"x").status_code == 404

    def test_id_must_be_hex_shaped(self, client):
        assert client.get("/api/upload/../../etc").status_code in (404, 308)

    def test_state_endpoint_reports_progress(self, client):
        uid = start(client).get_json()["id"]
        push(client, uid, 0, PAYLOAD[:2048])
        state = client.get(f"/api/upload/{uid}").get_json()
        assert state["received_bytes"] == 2048
        assert state["size"] == len(PAYLOAD)
        assert state["name"] == "clip.mp4"


# ----------------------------------------------------------------- finalize


class TestFinalize:
    def test_complete_upload_becomes_a_real_file(self, client):
        uid = start(client).get_json()["id"]
        feed_whole(client, uid)
        res = client.post(f"/api/upload/{uid}/finalize")
        assert res.status_code == 201
        record = res.get_json()
        assert record["bytes"] == len(PAYLOAD)
        assert record["kind"] == "video"
        assert Path(record["path"]).read_bytes() == PAYLOAD

    def test_partial_upload_is_refused_and_stays_partial(self, client):
        uid = start(client).get_json()["id"]
        push(client, uid, 0, PAYLOAD[:1024])
        res = client.post(f"/api/upload/{uid}/finalize")
        assert res.status_code == 409
        assert res.get_json()["missing"] == [[1024, len(PAYLOAD) - 1]]

    def test_finalize_clears_the_partial_files(self, client):
        uid = start(client).get_json()["id"]
        feed_whole(client, uid)
        client.post(f"/api/upload/{uid}/finalize")
        assert not list(relay.PARTIALS.glob(f"{uid}.*"))

    def test_cannot_finalize_twice(self, client):
        uid = start(client).get_json()["id"]
        feed_whole(client, uid)
        assert client.post(f"/api/upload/{uid}/finalize").status_code == 201
        assert client.post(f"/api/upload/{uid}/finalize").status_code == 404

    def test_finalized_file_appears_in_the_console(self, client):
        uid = start(client).get_json()["id"]
        feed_whole(client, uid)
        record = client.post(f"/api/upload/{uid}/finalize").get_json()
        names = [f["name"] for f in client.get("/api/files").get_json()["files"]]
        assert record["name"] in names

    def test_interrupted_then_resumed_upload_is_byte_exact(self, client):
        """The headline guarantee: a dropped link costs nothing."""
        first = start(client).get_json()
        uid = first["id"]
        push(client, uid, 0, PAYLOAD[:1024])
        push(client, uid, 1024, PAYLOAD[1024:4096])

        # Phone reloads the page and re-picks the same file.
        resumed = start(client).get_json()
        assert resumed["id"] == uid
        assert resumed["missing"] == [[4096, len(PAYLOAD) - 1]]

        feed_whole(client, uid)
        record = client.post(f"/api/upload/{uid}/finalize").get_json()
        assert Path(record["path"]).read_bytes() == PAYLOAD

    def test_resume_after_restart_reads_the_sidecar(self, client):
        uid = start(client).get_json()["id"]
        push(client, uid, 0, PAYLOAD[:8192])

        # Simulate a process restart: the in-memory path is all that is lost.
        reloaded = relay.Partial.load(relay.PARTIALS / f"{uid}.json")
        assert reloaded.received == [[0, 8191]]
        assert reloaded.missing() == [[8192, len(PAYLOAD) - 1]]

    def test_empty_file_survives_the_round_trip(self, client):
        uid = start(client, name="empty.txt", size=0).get_json()["id"]
        record = client.post(f"/api/upload/{uid}/finalize").get_json()
        assert Path(record["path"]).stat().st_size == 0

    def test_resumable_upload_fills_the_library(self, client, sandbox, monkeypatch):
        monkeypatch.setenv("OSMORELAY_LIBRARY", str(sandbox / "library"))
        uid = start(client).get_json()["id"]
        feed_whole(client, uid)
        record = client.post(f"/api/upload/{uid}/finalize").get_json()
        assert Path(record["imported_to"]).read_bytes() == PAYLOAD


# ------------------------------------------------------------------ sweeper


class TestSweeper:
    def test_removes_stale_partials(self, client):
        uid = start(client).get_json()["id"]
        meta = relay.PARTIALS / f"{uid}.json"
        payload = json.loads(meta.read_text())
        payload["created"] = 0
        meta.write_text(json.dumps(payload))
        assert relay.sweep_partials() == 1
        assert not meta.exists()
        assert not (relay.PARTIALS / f"{uid}.part").exists()

    def test_keeps_fresh_partials(self, client):
        uid = start(client).get_json()["id"]
        assert relay.sweep_partials() == 0
        assert (relay.PARTIALS / f"{uid}.part").exists()

    def test_corrupt_sidecar_is_swept_not_fatal(self, client):
        uid = start(client).get_json()["id"]
        (relay.PARTIALS / f"{uid}.json").write_text("{not json")
        assert relay.sweep_partials() == 1

    def test_sweeper_is_safe_on_a_missing_directory(self, monkeypatch, tmp_path):
        monkeypatch.setattr(relay, "PARTIALS", tmp_path / "absent")
        assert relay.sweep_partials() == 0


# ------------------------------------------------------- concurrency guards


class TestLockingAndCodes:
    """Regressions for two bugs that hung the server rather than failing it."""

    def test_finalize_does_not_deadlock(self, client):
        """Finalize registers a file while holding the session lock."""
        uid = start(client).get_json()["id"]
        feed_whole(client, uid)
        assert client.post(f"/api/upload/{uid}/finalize").status_code == 201

    def test_lock_is_reentrant(self):
        assert isinstance(relay._lock, type(__import__("threading").RLock()))

    def test_current_session_is_callable_under_the_lock(self):
        with relay._lock:
            assert relay.current_session().code is not None

    def test_codes_are_numeric(self, client):
        code = client.get("/api/status").get_json()["code"]
        assert len(code) == 6 and code.isdigit()

    def test_codes_do_not_repeat(self):
        seen = {relay._new_code() for _ in range(200)}
        assert len(seen) > 190  # collision-tolerant, not deterministic

    def test_code_generation_survives_a_full_table(self, monkeypatch):
        """A deterministic generator used to spin forever on a collision."""
        monkeypatch.setattr(relay, "_new_code", lambda: "123456")
        with relay._lock:
            relay._sessions.clear()
            relay._active_code = None
            assert relay.current_session().code == "123456"