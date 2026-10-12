"""Abuse controls for a receiver that sits on a network you do not control.

Everything here defends one asset: the disk, and the machine's availability.
A single leaked token would otherwise let a stranger fill the filesystem, pin a
core per connection, or keep the Bluetooth radio busy.

The unit of account is deliberately requests rather than bytes. Media transfer
is bursty by nature and byte-based ceilings punish exactly the honest client we
care about — someone pulling ten gigabytes off a camera.
"""

from __future__ import annotations

import threading
import time
from dataclasses import dataclass


@dataclass
class Budget:
    """Sustained rate plus burst allowance, per key."""

    rate: float  # tokens per second
    burst: float  # bucket depth

    @property
    def min_interval(self) -> float:
        return 1.0 / self.rate if self.rate > 0 else 0.0


class RateLimiter:
    """Token bucket, keyed by client.

    Idle keys are pruned so a long-running server cannot accumulate state for
    every address that ever touched it.
    """

    def __init__(self, ttl: float = 600.0, clock=time.monotonic):
        self._ttl = ttl
        self._clock = clock
        self._lock = threading.Lock()
        self._state: dict[str, tuple[float, float]] = {}  # key -> (tokens, seen_at)

    def _prune(self, now: float) -> None:
        cutoff = now - self._ttl
        for key in [k for k, (_, seen) in self._state.items() if seen < cutoff]:
            del self._state[key]

    def check(self, key: str, budget: Budget, cost: float = 1.0) -> tuple[bool, float]:
        """Return (allowed, retry_after_seconds)."""
        now = self._clock()
        with self._lock:
            self._prune(now)
            tokens, seen = self._state.get(key, (budget.burst, now))
            tokens = min(budget.burst, tokens + (now - seen) * budget.rate)

            if tokens >= cost:
                self._state[key] = (tokens - cost, now)
                return True, 0.0

            deficit = cost - tokens
            retry = deficit / budget.rate if budget.rate > 0 else self._ttl
            self._state[key] = (tokens, now)
            return False, max(retry, 0.1)

    def reset(self) -> None:
        with self._lock:
            self._state.clear()

    def tracked_keys(self) -> int:
        with self._lock:
            return len(self._state)


class Guard:
    """Caps concurrent work and reserved disk.

    Reservations are held in memory and keyed by upload id. Callers must pair
    every enter() with a release(), or reap() will eventually reclaim it.
    """

    def __init__(self, max_concurrent: int, max_pending_bytes: int, clock=time.monotonic):
        self.max_concurrent = max_concurrent
        self.max_pending_bytes = max_pending_bytes
        self._clock = clock
        self._lock = threading.Lock()
        self._active: dict[str, float] = {}  # upload id -> started_at
        self._sizes: dict[str, int] = {}  # upload id -> reserved bytes

    def enter(self, key: str, size: int, now: float | None = None) -> tuple[bool, str]:
        """Reserve capacity for a transfer. Returns (ok, reason)."""
        now = self._clock() if now is None else now
        with self._lock:
            self._reap(now)
            if len(self._active) >= self.max_concurrent:
                return False, "too many transfers in flight"
            reserved = sum(self._sizes.values()) + size
            if reserved > self.max_pending_bytes:
                return False, "not enough reserved space"
            self._active[key] = now
            self._sizes[key] = size
            return True, ""

    def release(self, key: str) -> None:
        with self._lock:
            self._active.pop(key, None)
            self._sizes.pop(key, None)

    def _reap(self, now: float, max_age: float = 3600.0) -> None:
        for key, started in list(self._active.items()):
            if now - started > max_age:
                del self._active[key]
                self._sizes.pop(key, None)

    @property
    def active(self) -> int:
        with self._lock:
            return len(self._active)

    @property
    def reserved_bytes(self) -> int:
        with self._lock:
            return sum(self._sizes.values())