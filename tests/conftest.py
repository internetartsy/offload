"""Shared fixtures.

The rate limiter and the concurrency guard are process-wide singletons, which
is correct for a server and wrong for a test suite: state would leak between
tests and the limits would throttle the tests themselves. Every test gets
fresh, effectively unlimited instances unless it asks otherwise.
"""

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as relay
import ble_scan
from limits import Budget, Guard, RateLimiter

WIDE_OPEN = Budget(rate=1e9, burst=1e9)


@pytest.fixture(autouse=True)
def isolated_destination(monkeypatch, tmp_path):
    """Never let a test write into the real ~/Movies/OsmoRelay."""
    monkeypatch.setenv("OSMORELAY_DESTINATION", str(tmp_path / "Movies" / "OsmoRelay"))


@pytest.fixture(autouse=True)
def isolated_limits(monkeypatch):
    fresh_limiter = RateLimiter()
    fresh_guard = Guard(max_concurrent=10_000, max_pending_bytes=1 << 62)
    monkeypatch.setattr(
        relay,
        "POLICIES",
        {"read": WIDE_OPEN, "chunk": WIDE_OPEN, "write": WIDE_OPEN, "scan": WIDE_OPEN},
    )
    monkeypatch.setattr(relay, "limiter", fresh_limiter)
    monkeypatch.setattr(relay, "guard", fresh_guard)
    monkeypatch.setattr(ble_scan, "scan", lambda duration=6: [])
    yield


@pytest.fixture
def strict_limits(monkeypatch):
    """Install a deliberately tight limiter for abuse tests."""
    tight = RateLimiter()
    monkeypatch.setattr(
        relay,
        "POLICIES",
        {
            "read": Budget(rate=0.01, burst=3),
            "chunk": Budget(rate=0.01, burst=3),
            "write": Budget(rate=0.01, burst=3),
            "scan": Budget(rate=1 / 60.0, burst=1),
        },
    )
    monkeypatch.setattr(relay, "limiter", tight)
    return tight


@pytest.fixture
def tight_guard(monkeypatch):
    """A guard that allows only two transfers and 1 KiB in total."""
    guard = Guard(max_concurrent=2, max_pending_bytes=1024)
    monkeypatch.setattr(relay, "guard", guard)
    return guard