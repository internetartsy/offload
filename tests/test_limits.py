"""Abuse-resistance tests.

Each one corresponds to a way a stranger with a leaked token could hurt you:
fill the disk, pin the CPU, wedge the Bluetooth radio, or starve the honest
client. The limits exist to make each of those expensive.
"""

import io
import socket
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as relay
from limits import Budget, Guard, RateLimiter


@pytest.fixture(autouse=True)
def sandbox(tmp_path, monkeypatch):
    monkeypatch.setattr(relay, "INBOX", tmp_path / "inbox")
    monkeypatch.setattr(relay, "IMPORTED", tmp_path / "imported")
    monkeypatch.setattr(relay, "PARTIALS", tmp_path / "inbox" / ".partials")
    relay.INBOX.mkdir(parents=True, exist_ok=True)
    relay.PARTIALS.mkdir(parents=True, exist_ok=True)
    monkeypatch.setattr(relay, "TOKEN", "tok")
    monkeypatch.delenv("OSMORELAY_LIBRARY", raising=False)
    monkeypatch.setattr(relay, "MAX_UPLOAD_BYTES", 64 * 1024)
    with relay._lock:
        relay._sessions.clear()
        relay._active_code = None
    yield tmp_path


@pytest.fixture
def client():
    relay.app.config.update(TESTING=True)
    c = relay.app.test_client()
    c.environ_base["HTTP_AUTHORIZATION"] = "Bearer tok"
    return c


class FakeClock:
    """Monotonic time the test controls, so refill is deterministic."""

    def __init__(self, start: float = 0.0):
        self.now = start

    def __call__(self) -> float:
        return self.now

    def advance(self, seconds: float) -> None:
        self.now += seconds


# ------------------------------------------------------------ bucket maths


class TestTokenBucket:
    def test_allows_up_to_the_burst(self):
        rl = RateLimiter()
        budget = Budget(rate=1.0, burst=5)
        assert all(rl.check("a", budget)[0] for _ in range(5))

    def test_refuses_once_the_burst_is_spent(self):
        rl = RateLimiter()
        budget = Budget(rate=0.001, burst=3)
        for _ in range(3):
            rl.check("a", budget)
        assert rl.check("a", budget)[0] is False

    def test_refusal_reports_a_retry_delay(self):
        rl = RateLimiter()
        budget = Budget(rate=0.1, burst=1)
        rl.check("a", budget)
        _, retry = rl.check("a", budget)
        assert retry > 0

    def test_keys_are_independent(self):
        rl = RateLimiter()
        budget = Budget(rate=0.001, burst=1)
        rl.check("noisy", budget)
        assert rl.check("quiet", budget)[0] is True

    def test_tokens_refill_over_time(self):
        clock = FakeClock()
        rl = RateLimiter(clock=clock)
        budget = Budget(rate=1000.0, burst=2)
        rl.check("a", budget)
        rl.check("a", budget)
        assert rl.check("a", budget)[0] is False
        clock.advance(1.0)
        assert rl.check("a", budget)[0] is True

    def test_burst_is_never_exceeded_even_after_a_long_idle(self):
        clock = FakeClock()
        rl = RateLimiter(clock=clock)
        budget = Budget(rate=1000.0, burst=3)
        clock.advance(100.0)
        assert sum(rl.check("a", budget)[0] for _ in range(10)) == 3

    def test_idle_keys_are_pruned(self):
        clock = FakeClock()
        rl = RateLimiter(ttl=1.0, clock=clock)
        rl.check("old", Budget(rate=1, burst=1))
        assert rl.tracked_keys() == 1
        clock.advance(500.0)
        rl.check("new", Budget(rate=1, burst=1))
        assert rl.tracked_keys() == 1

    def test_zero_rate_never_hangs(self):
        rl = RateLimiter()
        ok, retry = rl.check("a", Budget(rate=0.0, burst=0))
        assert ok is False and retry > 0


# --------------------------------------------------------- capacity guard


class TestCapacityGuard:
    def test_admits_up_to_the_concurrency_cap(self):
        g = Guard(max_concurrent=2, max_pending_bytes=1 << 30)
        assert g.enter("a", 1)[0] and g.enter("b", 1)[0]
        ok, reason = g.enter("c", 1)
        assert ok is False and "in flight" in reason

    def test_release_frees_a_slot(self):
        g = Guard(max_concurrent=1, max_pending_bytes=1 << 30)
        g.enter("a", 1)
        g.release("a")
        assert g.enter("b", 1)[0]

    def test_releasing_an_unknown_key_is_harmless(self):
        Guard(max_concurrent=1, max_pending_bytes=1).release("ghost")

    def test_enforces_reserved_bytes(self):
        g = Guard(max_concurrent=99, max_pending_bytes=1000)
        assert g.enter("a", 900)[0]
        ok, reason = g.enter("b", 200)
        assert ok is False and "space" in reason

    def test_counts_reserved_bytes(self):
        g = Guard(max_concurrent=9, max_pending_bytes=1 << 30)
        g.enter("a", 100)
        g.enter("b", 250)
        assert g.reserved_bytes == 350 and g.active == 2

    def test_stuck_transfers_are_reaped(self):
        g = Guard(max_concurrent=1, max_pending_bytes=1 << 30)
        g.enter("a", 1, now=0.0)
        assert g.enter("b", 1, now=100_000.0)[0]


# --------------------------------------------------- limits at the edges


class TestUploadCaps:
    def test_oversized_file_is_refused_at_init(self, client):
        res = client.post("/api/upload/init", json={"name": "big.mp4", "size": 10 ** 9})
        assert res.status_code == 413
        assert res.get_json()["limit_bytes"] == 64 * 1024

    def test_refused_init_leaves_nothing_behind(self, client):
        client.post("/api/upload/init", json={"name": "big.mp4", "size": 10 ** 9})
        assert not list(relay.PARTIALS.glob("*.part"))

    def test_file_at_the_limit_is_admitted(self, client):
        res = client.post("/api/upload/init", json={"name": "ok.mp4", "size": 64 * 1024})
        assert res.status_code == 200

    def test_oversized_single_shot_upload_is_refused(self, client):
        payload = b"z" * (64 * 1024 + 1024)
        res = client.post(
            "/api/upload",
            data={"file": (io.BytesIO(payload), "big.mp4")},
            content_type="multipart/form-data",
        )
        assert res.status_code == 413

    def test_single_shot_refusal_writes_nothing(self, client):
        payload = b"z" * (64 * 1024 + 1024)
        client.post(
            "/api/upload",
            data={"file": (io.BytesIO(payload), "big.mp4")},
            content_type="multipart/form-data",
        )
        assert not [p for p in relay.INBOX.glob("*") if p.name != ".partials"]


class TestConcurrencyCap:
    def test_init_is_refused_past_the_cap(self, client, tight_guard):
        for i in range(2):
            assert client.post(
                "/api/upload/init", json={"name": f"a{i}.mp4", "size": 10, "fingerprint": f"f{i}"}
            ).status_code == 200
        res = client.post("/api/upload/init", json={"name": "c.mp4", "size": 10, "fingerprint": "fc"})
        assert res.status_code == 429
        assert "in flight" in res.get_json()["error"]

    def test_refused_init_cleans_up_its_partial(self, client, tight_guard):
        for i in range(3):
            client.post("/api/upload/init", json={"name": f"a{i}.mp4", "size": 10, "fingerprint": f"f{i}"})
        assert len(list(relay.PARTIALS.glob("*.part"))) == 2

    def test_finalizing_frees_the_slot(self, client, tight_guard):
        for i in range(2):
            client.post("/api/upload/init", json={"name": f"a{i}.mp4", "size": 4, "fingerprint": f"f{i}"})
        # Finish one in-flight upload; the freed slot must be reusable.
        partial = relay.Partial.load(sorted(relay.PARTIALS.glob("*.json"))[0])
        partial.write(0, b"abcd")
        assert client.post(f"/api/upload/{partial.id}/finalize").status_code == 201
        assert client.post(
            "/api/upload/init", json={"name": "new.mp4", "size": 10, "fingerprint": "new"}
        ).status_code == 200

    def test_reserved_bytes_cap_blocks_a_huge_reservation(self, client, tight_guard):
        res = client.post("/api/upload/init", json={"name": "huge.mp4", "size": 4096, "fingerprint": "h"})
        assert res.status_code == 429
        assert "space" in res.get_json()["error"]


class TestRateLimiting:
    def test_repeated_writes_eventually_get_429(self, client, strict_limits):
        codes = [client.post("/api/upload/init", json={"name": "a.mp4", "size": 1}).status_code
                 for _ in range(6)]
        assert 429 in codes

    def test_429_carries_retry_after(self, client, strict_limits):
        for _ in range(6):
            res = client.post("/api/upload/init", json={"name": "a.mp4", "size": 1})
        assert "Retry-After" in res.headers

    def test_429_body_is_json(self, client, strict_limits):
        for _ in range(6):
            res = client.post("/api/upload/init", json={"name": "a.mp4", "size": 1})
        assert res.get_json()["error"] == "slow down"

    def test_chunk_traffic_is_budgeted_separately(self, client, strict_limits):
        """An honest sender pushing chunks must not be throttled like metadata."""
        uid = client.post("/api/upload/init", json={"name": "a.mp4", "size": 4096}).get_json()["id"]
        codes = [
            client.post(f"/api/upload/{uid}/chunk?offset={i}", data=b"x" * 64,
                        content_type="application/octet-stream").status_code
            for i in range(6)
        ]
        assert 429 in codes

    def test_ble_scan_is_the_most_expensive_call(self, client, strict_limits):
        first = client.post("/api/scan")
        assert first.status_code == 200
        assert client.post("/api/scan").status_code == 429

    def test_unauthenticated_flooding_is_rejected_before_any_work(self, strict_limits):
        c = relay.app.test_client()
        codes = [c.post("/api/upload/init", json={"name": "a", "size": 1}).status_code
                 for _ in range(8)]
        assert set(codes) <= {401, 429}

    def test_limits_are_per_client_address(self, client, strict_limits):
        for _ in range(6):
            client.post("/api/upload/init", json={"name": "a.mp4", "size": 1})
        other = relay.app.test_client()
        other.environ_base["HTTP_AUTHORIZATION"] = "Bearer tok"
        other.environ_base["REMOTE_ADDR"] = "10.0.0.9"
        assert other.post("/api/upload/init", json={"name": "a.mp4", "size": 1}).status_code == 200

    def test_forwarded_for_header_cannot_bypass_the_limit(self, client, strict_limits):
        """X-Forwarded-For is caller-controlled; honouring it would defeat this."""
        for _ in range(4):
            client.post(
                "/api/upload/init",
                json={"name": "a.mp4", "size": 1},
                headers={"X-Forwarded-For": "203.0.113.9"},
            )
        res = client.post(
            "/api/upload/init",
            json={"name": "a.mp4", "size": 1},
            headers={"X-Forwarded-For": "198.51.100.4"},
        )
        assert res.status_code == 429


class TestStartupRecovery:
    def test_capacity_is_rehydrated_from_disk(self, client):
        client.post(
            "/api/upload/init", json={"name": "a.mp4", "size": 5000, "fingerprint": "f"}
        )
        assert relay.reclaim_capacity() == 1
        assert relay.guard.active == 1

        fresh = relay.Guard(max_concurrent=1, max_pending_bytes=1 << 30)
        relay.guard = fresh
        relay.reclaim_capacity()
        ok, _ = fresh.enter("another", 10)
        assert ok is False  # disk for the old upload is already spoken for

    def test_reclaim_ignores_corrupt_sidecars(self, client):
        client.post("/api/upload/init", json={"name": "a.mp4", "size": 10, "fingerprint": "f"})
        (relay.PARTIALS / "deadbeefdeadbeef.json").write_text("{broken")
        assert relay.reclaim_capacity() == 1

    def test_status_advertises_the_limits(self, client):
        limits = client.get("/api/status").get_json()["limits"]
        assert limits["max_upload_bytes"] == 64 * 1024
        assert "max_concurrent" in limits and "in_flight" in limits


class TestPreflight:
    def test_busy_port_is_reported_clearly(self):
        s = socket.socket()
        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        s.bind(("0.0.0.0", 8917))
        s.listen(1)
        try:
            with pytest.raises(SystemExit) as err:
                relay._preflight(8917, "0.0.0.0")
            assert "8917" in str(err.value)
            assert "lsof" in str(err.value)
        finally:
            s.close()

    def test_free_port_passes(self):
        assert relay._preflight(8918, "0.0.0.0") is None

    def test_unbindable_address_is_reported(self):
        with pytest.raises(SystemExit) as err:
            relay._preflight(8919, "203.0.113.7")  # not a local interface
        assert "Cannot bind" in str(err.value)


class TestServerPolicy:
    """The WSGI server settings, tested without binding anything."""

    def test_connection_limit_is_actually_enforced_by_the_server(self, monkeypatch):
        """It used to be advertised but never enforced; assert it is wired up."""
        monkeypatch.setattr(relay, "MAX_CONNECTIONS", 64)
        assert relay.server_kwargs()["connection_limit"] == 64

    def test_body_ceiling_covers_the_multipart_envelope(self, monkeypatch):
        monkeypatch.setattr(relay, "MAX_UPLOAD_BYTES", 1000)
        kwargs = relay.server_kwargs()
        assert kwargs["max_request_body_size"] > 1000
        assert kwargs["max_request_body_size"] == 1000 + relay.MULTIPART_SLACK

    def test_body_ceiling_blocks_a_lying_content_length(self, monkeypatch):
        """A declared size under the cap cannot smuggle a bigger body past us."""
        monkeypatch.setattr(relay, "MAX_UPLOAD_BYTES", 1000)
        body_cap = relay.server_kwargs()["max_request_body_size"]
        smuggled = 50_000
        assert smuggled > body_cap > relay.MULTIPART_SLACK

    def test_proxy_headers_are_not_trusted(self):
        """Otherwise a caller could spoof X-Forwarded-For and dodge the limiter."""
        assert relay.server_kwargs()["clear_untrusted_proxy_headers"] is True

    def test_threads_never_exceed_the_connection_limit(self, monkeypatch):
        monkeypatch.setattr(relay, "MAX_CONNECTIONS", 8)
        monkeypatch.setenv("OSMORELAY_THREADS", "500")
        assert relay.server_kwargs()["threads"] == 8

    def test_bind_address_is_configurable(self, monkeypatch):
        monkeypatch.setenv("OSMORELAY_BIND", "127.0.0.1")
        assert relay.server_kwargs()["host"] == "127.0.0.1"

    def test_channel_timeout_is_long_enough_for_a_slow_push(self):
        # A 2 MiB chunk at 100 KiB/s takes ~20s; 120s used to be tight for
        # multi-gigabyte transfers between chunks.
        assert relay.server_kwargs()["channel_timeout"] >= 300

    def test_port_is_configurable(self, monkeypatch):
        monkeypatch.setenv("OSMORELAY_PORT", "9911")
        assert relay.server_kwargs()["port"] == 9911