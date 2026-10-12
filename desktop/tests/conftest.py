"""Shared fixtures for V1 Desktop.

The rate limiter is a process-wide singleton, which is right for a server and
wrong for a test suite, so every test gets a fresh, effectively unlimited one
unless it asks for `strict_limits`.

Tests never reach the person's machine: settings and the save folder live in
a temp dir, real Bluetooth scans are stubbed, and anything that would put a
window on screen (osascript, open) is refused. Without that, a test once
opened a real macOS folder picker mid-run.
"""

import subprocess
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as relay
import places
from camera import scanner
from limits import Budget, RateLimiter

WIDE_OPEN = Budget(rate=1e9, burst=1e9)


@pytest.fixture(autouse=True)
def isolated_machine(monkeypatch, tmp_path):
    monkeypatch.setenv("OSMORELAY_DESTINATION", str(tmp_path / "Movies" / "Offload"))
    monkeypatch.setenv("OSMORELAY_SETTINGS", str(tmp_path / "settings.json"))
    monkeypatch.setattr(places, "folder_chooser", lambda start: None)
    monkeypatch.setattr(places.subprocess, "run", _refuse_on_screen(places.subprocess.run))
    monkeypatch.setattr(scanner, "scan", lambda seconds=6: [])


@pytest.fixture(autouse=True)
def isolated_limits(monkeypatch):
    monkeypatch.setattr(relay, "POLICIES", {"read": WIDE_OPEN, "write": WIDE_OPEN, "camera_scan": WIDE_OPEN})
    monkeypatch.setattr(relay, "limiter", RateLimiter())


@pytest.fixture
def strict_limits(monkeypatch):
    """A deliberately tight limiter for abuse tests."""
    tight = RateLimiter()
    monkeypatch.setattr(
        relay,
        "POLICIES",
        {
            "read": Budget(rate=0.01, burst=3),
            "write": Budget(rate=0.01, burst=3),
            "camera_scan": Budget(rate=1 / 60.0, burst=1),
        },
    )
    monkeypatch.setattr(relay, "limiter", tight)
    return tight


def _refuse_on_screen(real_run):
    """Let ordinary subprocesses through, but never ones that open windows."""

    def run(cmd, *args, **kwargs):
        if cmd and cmd[0] in ("osascript", "open", "explorer", "xdg-open"):
            return subprocess.CompletedProcess(cmd, 1, "", "")
        return real_run(cmd, *args, **kwargs)

    return run


@pytest.fixture(autouse=True)
def roomy_disk(monkeypatch):
    """Report plenty of free space, so the disk guard never depends on this Mac.

    Camera file lists carry real sizes (a 3.5 GB clip) while the stand-in
    camera serves small files; a nearly full disk would stop a copy early.
    The disk-full test sets its own figures on top of this.
    """
    import shutil
    from collections import namedtuple

    usage = namedtuple("usage", "total used free")
    monkeypatch.setattr(shutil, "disk_usage", lambda _path: usage(10**13, 0, 10**13))
