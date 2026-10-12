"""Shared fixtures for V2's receiver.

The rate limiter and the concurrency guard are process-wide singletons, which
is correct for a server and wrong for a test suite: state would leak between
tests and the limits would throttle the tests themselves. Every test gets
fresh, effectively unlimited instances unless it asks otherwise.

Tests never reach the person's machine: the inbox, the save folder and the
settings live in a temp dir, and anything that would put a window on screen
(osascript, open) is refused. Without that, uploads from a test once landed in
the project's real inbox, and a folder picker once opened mid-run.
"""

import subprocess
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as relay
import places
from limits import Budget, Guard, RateLimiter

WIDE_OPEN = Budget(rate=1e9, burst=1e9)


@pytest.fixture(autouse=True)
def isolated_machine(monkeypatch, tmp_path):
    monkeypatch.setattr(relay, "INBOX", tmp_path / "inbox")
    monkeypatch.setattr(relay, "PARTIALS", tmp_path / "inbox" / ".partials")
    relay.PARTIALS.mkdir(parents=True, exist_ok=True)
    monkeypatch.setenv("OSMORELAY_DESTINATION", str(tmp_path / "Movies" / "OsmoRelay"))
    monkeypatch.setenv("OSMORELAY_SETTINGS", str(tmp_path / "settings.json"))
    monkeypatch.setattr(places, "folder_chooser", lambda start: None)
    monkeypatch.setattr(places.subprocess, "run", _refuse_on_screen(places.subprocess.run))


@pytest.fixture(autouse=True)
def isolated_limits(monkeypatch):
    monkeypatch.setattr(relay, "POLICIES", {"read": WIDE_OPEN, "chunk": WIDE_OPEN, "write": WIDE_OPEN})
    monkeypatch.setattr(relay, "limiter", RateLimiter())
    monkeypatch.setattr(relay, "guard", Guard(max_concurrent=10_000, max_pending_bytes=1 << 62))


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


def _refuse_on_screen(real_run):
    """Let ordinary subprocesses through, but never ones that open windows."""

    def run(cmd, *args, **kwargs):
        if cmd and cmd[0] in ("osascript", "open", "explorer", "xdg-open"):
            return subprocess.CompletedProcess(cmd, 1, "", "")
        return real_run(cmd, *args, **kwargs)

    return run
