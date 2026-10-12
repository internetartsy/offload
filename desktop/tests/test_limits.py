"""Abuse-resistance tests for V1 Desktop.

The token bucket and capacity guard tests cover limits.py, which is shared
identically with V2's receiver. The rest checks this app's own budgets and
its local-only server policy.
"""

import socket
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as relay
from limits import Budget, Guard, RateLimiter


@pytest.fixture(autouse=True)
def sandbox(monkeypatch):
    monkeypatch.setattr(relay, "TOKEN", "tok")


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



class TestRateLimiting:
    def test_repeated_writes_eventually_get_429(self, client, strict_limits):
        codes = [client.post("/api/camera/offload/cancel").status_code for _ in range(8)]
        assert 429 in codes

    def test_429_carries_retry_after_and_json(self, client, strict_limits):
        for _ in range(8):
            res = client.post("/api/camera/offload/cancel")
        assert res.status_code == 429
        assert int(res.headers["Retry-After"]) >= 1
        assert res.get_json()["error"] == "slow down"

    def test_camera_scan_has_its_own_budget(self):
        with relay.app.test_request_context("/api/camera/scan", method="POST"):
            assert relay._policy_for("/api/camera/scan") is relay.POLICIES["camera_scan"]

    def test_progress_polling_counts_as_a_read(self):
        with relay.app.test_request_context("/api/camera/offload", method="GET"):
            assert relay._policy_for("/api/camera/offload") is relay.POLICIES["read"]

    def test_unauthenticated_flooding_is_rejected_before_any_work(self, strict_limits):
        c = relay.app.test_client()
        codes = [c.post("/api/camera/offload", json={"id": "x"}).status_code for _ in range(8)]
        assert set(codes) <= {401, 429}

    def test_forwarded_for_header_cannot_bypass_the_limit(self, client, strict_limits):
        """X-Forwarded-For is caller-controlled; honouring it would defeat this."""
        for _ in range(4):
            client.post("/api/camera/offload/cancel", headers={"X-Forwarded-For": "203.0.113.9"})
        res = client.post("/api/camera/offload/cancel", headers={"X-Forwarded-For": "198.51.100.4"})
        assert res.status_code == 429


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

    def test_local_only_by_default(self, monkeypatch):
        """V1 has no LAN clients, so nothing else on the network can reach it."""
        monkeypatch.delenv("OSMORELAY_BIND", raising=False)
        assert relay.server_kwargs()["host"] == "127.0.0.1"

    def test_connection_limit_is_enforced_by_the_server(self, monkeypatch):
        monkeypatch.setattr(relay, "MAX_CONNECTIONS", 16)
        assert relay.server_kwargs()["connection_limit"] == 16

    def test_proxy_headers_are_not_trusted(self):
        assert relay.server_kwargs()["clear_untrusted_proxy_headers"] is True

    def test_threads_never_exceed_the_connection_limit(self, monkeypatch):
        monkeypatch.setattr(relay, "MAX_CONNECTIONS", 8)
        monkeypatch.setenv("OSMORELAY_THREADS", "500")
        assert relay.server_kwargs()["threads"] == 8

    def test_port_is_configurable(self, monkeypatch):
        monkeypatch.setenv("OSMORELAY_PORT", "9911")
        assert relay.server_kwargs()["port"] == 9911
