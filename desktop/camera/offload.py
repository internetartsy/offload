"""One offload job: pair → join the camera's Wi-Fi → list → copy new files.

The job runs on a background thread and publishes a single state dict that the
UI polls. Nothing on the camera is modified; files are only read.

Each external dependency (Bluetooth pairing, Wi-Fi join, media source, HTTP
base) is injectable, which is how the demo camera and the tests drive a full
run without hardware.

Brands differ only in how they pair and in their media source (how the card
is listed and where each file downloads from). Everything else here (choosing,
stop/resume, quality folders, the ledger, the disk guard) is shared.
"""

from __future__ import annotations

import hashlib
import http.client
import json
import os
import re
import shutil
import threading
import time
import urllib.parse
from dataclasses import dataclass, field
from datetime import datetime, timezone
from pathlib import Path
from typing import Callable, Protocol

from .ble_pair import BlePairing, PairingError, WifiCredentials
from .datalink import CAMERA_IP, CameraLink
from .manifest import MediaFile
from .models import CameraModel
from . import wifi

STEPS = [
    ("pair", "Pair over Bluetooth"),
    ("wifi", "Join camera Wi-Fi"),
    ("list", "Read the card"),
    ("copy", "Copy chosen files"),
]
TERMINAL = {"done", "error", "cancelled"}


class MediaSource(Protocol):
    """How one brand lists its card and locates each file on its HTTP server."""

    def open(self, check: Callable[[], None], progress: Callable[[str], None]) -> list[MediaFile]: ...
    def prepare(self, media: MediaFile, connection: Callable[[], http.client.HTTPConnection]) -> None: ...
    def path(self, media: MediaFile) -> str: ...
    def on_not_found(self, media: MediaFile) -> bool: ...
    def close(self) -> None: ...


class DjiSource:
    """DJI: list over the UDP datalink, download from ``/v2?storage=N&path=…``."""

    def __init__(self, model: CameraModel, link: Callable[[CameraModel, Callable[[str], None]], CameraLink],
                 log: Callable[[str], None]):
        self.model, self._link_factory, self.log = model, link, log
        self.link: CameraLink | None = None
        self._switched: set[str] = set()

    def open(self, check, progress) -> list[MediaFile]:
        progress("Opening a session with the camera…")
        link = self._link_factory(self.model, self.log)
        self.link = link
        if not link.open():
            alternate = self.model.alternate()
            self.log(f"datalink: retrying on udp/{alternate.datalink_port}")
            link.close()
            link = self._link_factory(alternate, self.log)
            self.link = link
            if not link.open():
                raise RuntimeError("The camera's Wi-Fi is up but it did not answer the media session.")
        check()
        progress("Switching the camera to playback…")
        link.enter_playback()
        check()
        media = link.list_media(on_progress=lambda n: progress(f"Found {n} files…"))
        link.start_keepalive()  # hold the camera's Wi-Fi up for the whole copy
        return media

    def prepare(self, media, connection) -> None:
        """Find which store (SD or internal) holds a file the list did not place."""
        if media.storage is not None:
            return
        for mount in (0, 1):
            conn = connection()
            try:
                conn.request("HEAD", self._url(media, mount))
                if conn.getresponse().status in (200, 206):
                    media.storage = mount
                    return
            except OSError:
                pass
            finally:
                conn.close()
        media.storage = 0

    def path(self, media) -> str:
        return self._url(media, media.storage or 0)

    def on_not_found(self, media) -> bool:
        # The store guess can be wrong on a body we have no capture for: try the other once.
        if media.remote_path in self._switched:
            return False
        self._switched.add(media.remote_path)
        before = media.storage or 0
        media.storage = 1 - before
        self.log(f"{media.name}: not on storage {before}; trying storage {media.storage}")
        return True

    def close(self) -> None:
        if self.link:
            self.link.close()

    @staticmethod
    def _url(media: MediaFile, mount: int) -> str:
        return f"/v2?storage={mount}&path={urllib.parse.quote(media.remote_path, safe='/')}"


class Pairing(Protocol):
    credentials: WifiCredentials | None

    def start(self) -> None: ...
    def wait_for_credentials(self, timeout: float) -> WifiCredentials: ...
    def close(self) -> None: ...


@dataclass
class Environment:
    """Everything an offload touches outside this module."""

    destination: Path
    pairing: Callable[[str, Callable[[str, object], None], Callable[[str], None]], Pairing]
    join: Callable[[WifiCredentials, Callable[[str], None]], bool]
    reachable: Callable[[], bool]
    link: Callable[[CameraModel, Callable[[str], None]], CameraLink]
    http_host: str = CAMERA_IP
    http_port: int = 80
    on_file: Callable[[Path, MediaFile, float], str | None] = lambda _p, _f, _t: None
    pair_timeout: float = 90.0
    reserve_bytes: int = 1024 ** 3  # never fill the disk to the last byte
    sort_by_quality: bool = False  # 4K 60fps Landscape/, 1080p 30fps Portrait/, Photos/ …
    manual_join_timeout: float = 240.0
    # The brand's media source. None means DJI, built from `link` above.
    source: Callable[[CameraModel, Callable[[str], None]], MediaSource] | None = None
    # Wait after reading the card for the person to pick files (select()).
    # Off for tests and scripted runs: everything new is copied.
    choose: bool = False


def real_environment(destination: Path, on_file: Callable[[Path, MediaFile, float], str | None],
                     sort_by_quality: bool = False, model: CameraModel | None = None) -> Environment:
    if model is not None and model.brand == "gopro":
        from . import gopro

        def gopro_join(creds, log):
            return wifi.join_and_wait(creds.ssid, creds.password, gopro.CAMERA_IP, port=gopro.HTTP_PORT, log=log)

        return Environment(
            destination=destination,
            pairing=lambda address, on_event, log: gopro.GoProPairing(address, on_event, log),
            join=gopro_join,
            reachable=lambda: wifi.camera_reachable(gopro.CAMERA_IP, gopro.HTTP_PORT),
            link=lambda _m, _log: None,  # GoPro has no datalink
            source=lambda _m, log: gopro.GoProSource(log=log),
            http_host=gopro.CAMERA_IP, http_port=gopro.HTTP_PORT,
            on_file=on_file, sort_by_quality=sort_by_quality)

    def pairing(address, on_event, log):
        return BlePairing(address, on_event, log)

    def join(creds, log):
        return wifi.join_and_wait(creds.ssid, creds.password, CAMERA_IP, log=log)

    def link(model, log):
        return CameraLink(port=model.datalink_port, tcp_poke=model.tcp_poke, log=log)

    return Environment(destination=destination, pairing=pairing, join=join,
                       reachable=lambda: wifi.camera_reachable(CAMERA_IP), link=link, on_file=on_file,
                       sort_by_quality=sort_by_quality)


class Cancelled(Exception):
    pass


class FileStopped(Exception):
    """The person stopped this one file; the job carries on with the next."""


@dataclass
class FileState:
    media: MediaFile
    # queued | copying | done | skipped | error | stopped (by the person) |
    # unselected (left out when choosing)
    status: str = "queued"
    received: int = 0
    local: str | None = None
    error: str | None = None
    stop_requested: bool = False

    def to_dict(self) -> dict:
        d = self.media.to_dict()
        d.update(status=self.status, received=self.received, local=self.local, error=self.error)
        return d


@dataclass
class Offload:
    camera_id: str
    camera_name: str
    model: CameraModel
    env: Environment
    phase: str = "starting"
    error: str | None = None
    steps: dict[str, dict] = field(default_factory=lambda: {
        key: {"key": key, "label": label, "status": "pending", "detail": ""} for key, label in STEPS})
    files: list[FileState] = field(default_factory=list)
    wifi_ssid: str | None = None
    manual_password: str | None = None
    log_lines: list[str] = field(default_factory=list)
    started_at: float = field(default_factory=time.time)
    finished_at: float | None = None
    _lock: threading.Lock = field(default_factory=threading.Lock)
    _cancel: threading.Event = field(default_factory=threading.Event)
    _chosen: threading.Event = field(default_factory=threading.Event)
    _queue_closed: bool = False  # set once the copy loop has taken its last file
    _source: MediaSource | None = None
    _thread: threading.Thread | None = None
    _rate_mark: tuple[float, int] = (0.0, 0)
    rate: float = 0.0

    # ---- public ----------------------------------------------------------

    def start(self) -> None:
        self._thread = threading.Thread(target=self._run, name="offload", daemon=True)
        self._thread.start()

    def cancel(self) -> None:
        self._cancel.set()

    def select(self, paths: list[str]) -> int:
        """While choosing: copy these files (by camera path), leave the rest. Returns how many."""
        wanted = set(paths)
        with self._lock:
            if self.phase != "choosing" or self._chosen.is_set():
                raise ValueError("not waiting for a choice")
            count = 0
            for f in self.files:
                if f.status in ("queued", "unselected"):
                    f.status = "queued" if f.media.remote_path in wanted else "unselected"
                    count += f.status == "queued"
            self._chosen.set()  # under the lock, so a second click can't re-choose
        return count

    def stop_file(self, path: str) -> bool:
        """Stop one file: a waiting one is dropped, the one copying stops mid-way.

        A stopped file keeps its .part, so resuming (now or on the next
        connect) carries on from the last byte.
        """
        with self._lock:
            f = self._file(path)
            if f is None:
                return False
            if f.status == "queued":
                f.status = "stopped"
                return True
            if f.status == "copying":
                f.stop_requested = True
                return True
            return False

    def resume_file(self, path: str) -> bool:
        """Put a stopped or left-out file back in the queue while the camera is still connected."""
        with self._lock:
            f = self._file(path)
            if f is None or f.status not in ("stopped", "unselected", "error") \
                    or self.phase != "copying" or self._queue_closed:
                return False
            f.status, f.error, f.stop_requested = "queued", None, False
            return True

    def _file(self, path: str) -> FileState | None:
        return next((f for f in self.files if f.media.remote_path == path), None)

    def join(self, timeout: float | None = None) -> None:
        if self._thread:
            self._thread.join(timeout)

    @property
    def finished(self) -> bool:
        return self.phase in TERMINAL

    def snapshot(self) -> dict:
        with self._lock:
            files = [f.to_dict() for f in self.files]
            wanted = [f for f in files if f["status"] in ("queued", "copying", "done", "error")]
            total = sum(f["size"] for f in wanted)
            done = sum(f["received"] for f in wanted)
            return {
                "phase": self.phase,
                "error": self.error,
                "camera": {"id": self.camera_id, "name": self.camera_name, "model": self.model.name,
                           "verified": self.model.verified},
                "steps": list(self.steps.values()),
                "wifi": {"ssid": self.wifi_ssid, "password": self.manual_password},
                "files": files,
                "totals": {
                    "files": len(files),
                    "new": len(wanted),
                    "stopped": sum(1 for f in files if f["status"] == "stopped"),
                    "unselected": sum(1 for f in files if f["status"] == "unselected"),
                    "copied": sum(1 for f in files if f["status"] == "done"),
                    "skipped": sum(1 for f in files if f["status"] == "skipped"),
                    "failed": sum(1 for f in files if f["status"] == "error"),
                    "bytes": total,
                    "received": done,
                    "rate": round(self.rate),
                },
                "destination": str(self.env.destination),
                "started_at": self.started_at,
                "finished_at": self.finished_at,
                "log": self.log_lines[-120:],
            }

    # ---- internals -------------------------------------------------------

    def log(self, message: str) -> None:
        stamp = datetime.now().strftime("%H:%M:%S")
        with self._lock:
            self.log_lines.append(f"{stamp} {message}")
            del self.log_lines[:-400]

    def _step(self, key: str, status: str, detail: str = "") -> None:
        with self._lock:
            self.steps[key]["status"] = status
            if detail or status in ("active", "done"):
                self.steps[key]["detail"] = detail

    def _set(self, **fields) -> None:
        with self._lock:
            for k, v in fields.items():
                setattr(self, k, v)

    def _check(self) -> None:
        if self._cancel.is_set():
            raise Cancelled()

    def _run(self) -> None:
        pairing: Pairing | None = None
        current = "pair"
        try:
            current = "pair"
            pairing = self._pair()
            current = "wifi"
            self._join_wifi(pairing.credentials)
            current = "list"
            media = self._list()
            if self.env.choose:
                self._wait_for_choice()
            current = "copy"
            self._copy(media)
            self._set(phase="done", finished_at=time.time())
            self.log("offload finished")
        except Cancelled:
            self._step(current, "error", "Cancelled")
            self._set(phase="cancelled", finished_at=time.time())
            self.log("offload cancelled")
        except Exception as exc:  # surfaced to the UI, never swallowed
            self._step(current, "error", str(exc))
            self._set(phase="error", error=str(exc), finished_at=time.time())
            self.log(f"error: {exc}")
        finally:
            if self._source is not None:
                self._source.close()
            if pairing:
                pairing.close()

    def _pair(self) -> Pairing:
        self._set(phase="pairing")
        self._step("pair", "active", f"Connecting to {self.camera_name}…")

        def on_event(name: str, detail: object) -> None:
            if name == "connected":
                self._step("pair", "active", "Connected. Asking the camera to pair…")
            elif name == "approve":
                self._set(phase="approve")
                self._step("pair", "active", "Tap ✓ on the camera screen to allow this computer.")
            elif name == "paired":
                self._set(phase="pairing")
                self._step("pair", "active", "Paired. Waking the camera's Wi-Fi…")
            elif name == "not_activated":
                self._step("pair", "active", "This camera has never been activated in DJI Mimo, "
                                             "so it has no Wi-Fi yet.")
            self.log(f"ble: {name}")

        pairing = self.env.pairing(self.camera_id, on_event, self.log)
        pairing.start()
        deadline = time.monotonic() + self.env.pair_timeout
        while True:
            self._check()
            try:
                creds = pairing.wait_for_credentials(min(0.5, max(0.0, deadline - time.monotonic())))
                break
            except PairingError:
                if time.monotonic() >= deadline or getattr(pairing, "error", None):
                    pairing.close()
                    raise
        self._set(wifi_ssid=creds.ssid)
        self._step("pair", "done", f"Paired · network {creds.ssid}")
        return pairing

    def _join_wifi(self, creds: WifiCredentials | None) -> None:
        if creds is None:
            raise RuntimeError("No Wi-Fi details from the camera.")
        self._set(phase="joining")
        self._step("wifi", "active", f"Joining {creds.ssid}…")
        if self.env.join(creds, self.log):
            self._step("wifi", "done", f"On {creds.ssid}")
            return
        # Could not automate it: show the details and wait for a manual join.
        self._set(phase="manual_join", manual_password=creds.password)
        self._step("wifi", "active", f"Join “{creds.ssid}” from the Wi-Fi menu. The password is shown below.")
        deadline = time.monotonic() + self.env.manual_join_timeout
        while time.monotonic() < deadline:
            self._check()
            if self.env.reachable():
                self._set(manual_password=None)
                self._step("wifi", "done", f"On {creds.ssid}")
                return
            time.sleep(1.0)
        raise RuntimeError(f"This computer never reached the camera on “{creds.ssid}”.")

    def _list(self) -> list[MediaFile]:
        self._set(phase="listing")
        self._step("list", "active", "Connecting to the camera's files…")
        if self.env.source is not None:
            self._source = self.env.source(self.model, self.log)
        else:
            self._source = DjiSource(self.model, self.env.link, self.log)
        media = self._source.open(self._check, lambda detail: self._step("list", "active", detail))
        with self._lock:
            self.files = [FileState(m) for m in media]
        self._mark_existing()
        new = sum(1 for f in self.files if f.status != "skipped")
        self._step("list", "done", f"{len(media)} files on the card · {new} new")
        return media

    def _wait_for_choice(self) -> None:
        if not any(f.status == "queued" for f in self.files):
            return  # nothing new: no question to ask
        self._set(phase="choosing")
        self._step("copy", "active", "Choose the files to download")
        self.log("waiting for the file choice")
        while not self._chosen.wait(0.5):
            self._check()
        self._check()

    # A small ledger in the destination remembers what each camera already
    # handed over, so a second connect copies only what is new.
    LEDGER = ".osmorelay-copied.json"

    def _ledger_key(self, media: MediaFile) -> str:
        return f"{self.model.name}|{media.remote_path}"

    def _read_ledger(self) -> dict:
        try:
            return json.loads((self.env.destination / self.LEDGER).read_text())
        except (OSError, ValueError):
            return {}

    def _remember(self, media: MediaFile, local: Path, size: int) -> None:
        ledger = self._read_ledger()
        ledger[self._ledger_key(media)] = {"local": str(local), "bytes": size}
        path = self.env.destination / self.LEDGER
        tmp = path.with_suffix(".tmp")
        tmp.write_text(json.dumps(ledger, indent=1))
        os.replace(tmp, path)

    def _folder_for(self, media: MediaFile) -> Path:
        if not self.env.sort_by_quality:
            return self.env.destination
        # Built from fixed labels, not camera text, so spaces stay readable.
        return self.env.destination / re.sub(r'[/\\:\x00]', "-", media.category).strip(" .")

    def _mark_existing(self) -> None:
        ledger = self._read_ledger()
        with self._lock:
            for f in self.files:
                entry = ledger.get(self._ledger_key(f.media))
                local = Path(entry["local"]) if entry else self._folder_for(f.media) / safe_name(f.media.name)
                if entry and not local.exists():
                    # The folder was moved (or the files were): look for it here by name,
                    # sorted or not.
                    name = Path(entry["local"]).name
                    candidates = [self._folder_for(f.media) / name, self.env.destination / name]
                    local = next((c for c in candidates if c.exists()), candidates[0])
                size = entry["bytes"] if entry else f.media.size
                if size and local.exists() and local.stat().st_size == size:
                    f.status, f.received, f.local = "skipped", size, str(local)
                    f.media.size = size

    def _copy(self, media: list[MediaFile]) -> None:
        self._set(phase="copying")
        if not any(f.status == "queued" for f in self.files):
            self._step("copy", "done", "Nothing chosen" if self.env.choose else "Nothing new to copy")
            return
        self.env.destination.mkdir(parents=True, exist_ok=True)
        handled: list[FileState] = []
        while True:
            self._check()
            # Re-read the queue each time: files can be stopped or resumed meanwhile.
            with self._lock:
                f = next((x for x in self.files if x.status == "queued"), None)
                remaining = sum(1 for x in self.files if x.status == "queued")
                if f is None:
                    self._queue_closed = True
            if f is None:
                break
            if f not in handled:
                handled.append(f)
            index = len([x for x in handled if x.status != "queued"]) + 1
            self._ensure_space(f, remaining=remaining)
            self._step("copy", "active", f"{index} of {index + remaining - 1} · {f.media.name}")
            self._download(f)
        copied = sum(1 for f in handled if f.status == "done")
        failed = sum(1 for f in handled if f.status == "error")
        stopped = sum(1 for f in handled if f.status == "stopped")
        detail = f"{copied} copied"
        if stopped:
            detail += f" · {stopped} stopped"
        if failed:
            self._step("copy", "error", f"{detail} · {failed} failed (connect again to retry)")
        else:
            self._step("copy", "done", f"{detail} to {self.env.destination}" if not stopped else detail)

    def _ensure_space(self, f: FileState, remaining: int) -> None:
        """Stop cleanly before a file that would fill the disk.

        Files already copied stay, and the ledger means the next connect
        carries on from here, so stopping costs nothing but a re-run.
        """
        free = shutil.disk_usage(self.env.destination).free
        part = self._folder_for(f.media) / (safe_name(f.media.name) + ".part")
        already = part.stat().st_size if part.exists() else 0
        needed = max(0, f.media.size - already) + self.env.reserve_bytes
        if free < needed:
            gib = 1024 ** 3
            raise RuntimeError(
                f"Not enough disk space: {f.media.name} needs {f.media.size / gib:.1f} GB and "
                f"{free / gib:.1f} GB is free (keeping {self.env.reserve_bytes / gib:.0f} GB spare). "
                f"{remaining} file(s) left on the camera; free some space and connect again."
            )

    # ---- HTTP ------------------------------------------------------------

    def _connection(self) -> http.client.HTTPConnection:
        return http.client.HTTPConnection(self.env.http_host, self.env.http_port, timeout=20)

    def _download(self, f: FileState, attempts: int = 6) -> None:
        media = f.media
        self._source.prepare(media, self._connection)
        folder = self._folder_for(media)
        folder.mkdir(parents=True, exist_ok=True)  # created on first use, reused after
        final = folder / safe_name(media.name)
        part = final.with_name(final.name + ".part")
        loose = self.env.destination / part.name
        if loose != part and loose.exists() and not part.exists():
            loose.replace(part)  # a transfer started before sorting was on: resume it here
        started = time.time()
        with self._lock:
            f.status, f.stop_requested = "copying", False
        try:
            self._download_loop(f, media, final, part, started, attempts)
        except FileStopped:
            with self._lock:
                f.status, f.stop_requested = "stopped", False
            self.log(f"{media.name}: stopped at {f.received} bytes; resume picks up from there")

    def _check_file(self, f: FileState) -> None:
        self._check()
        if f.stop_requested:
            raise FileStopped()

    def _download_loop(self, f, media, final, part, started, attempts) -> None:
        stalls = 0
        while stalls < attempts:
            self._check_file(f)
            offset = part.stat().st_size if part.exists() else 0
            conn = self._connection()
            try:
                headers = {"Connection": "close"}
                if offset:
                    headers["Range"] = f"bytes={offset}-"
                conn.request("GET", self._source.path(media), headers=headers)
                resp = conn.getresponse()
                if resp.status == 404 and not offset and self._source.on_not_found(media):
                    continue
                if resp.status not in (200, 206):
                    raise OSError(f"HTTP {resp.status}")
                if offset and resp.status == 200:
                    offset = 0  # range ignored: the body starts at byte 0, so start over
                length = resp.getheader("Content-Length")
                if length is not None:
                    total = offset + int(length)
                    with self._lock:
                        media.size = total
                with open(part, "r+b" if offset else "wb") as out:
                    out.seek(offset)
                    out.truncate()
                    received = offset
                    while True:
                        self._check_file(f)
                        chunk = resp.read(256 * 1024)
                        if not chunk:
                            break
                        out.write(chunk)
                        received += len(chunk)
                        with self._lock:
                            f.received = received
                        self._tick_rate()
                if media.size and received < media.size:
                    raise OSError(f"connection ended at {received} of {media.size} bytes")
                if final.exists():  # same name, different file: never overwrite
                    final = _unique(final)
                os.replace(part, final)
                with self._lock:
                    f.status, f.local, f.received = "done", str(final), received
                    if not media.size:
                        media.size = received
                self.log(f"copied {media.name} ({received} bytes)")
                try:
                    moved = self.env.on_file(final, media, time.time() - started)
                except Exception as exc:  # the copy itself succeeded
                    moved = None
                    self.log(f"library hand-off failed for {media.name}: {exc}")
                if moved:
                    final = Path(moved)
                    with self._lock:
                        f.local = str(final)
                self._remember(media, final, received)
                return
            except (Cancelled, FileStopped):
                raise
            except (OSError, http.client.HTTPException, ValueError) as exc:
                progressed = part.exists() and part.stat().st_size > offset
                if progressed:
                    # The camera cut a long transfer mid-way; pick up from here at once.
                    self.log(f"{media.name}: cut at {part.stat().st_size} bytes ({exc}); resuming")
                else:
                    stalls += 1
                    self.log(f"{media.name}: attempt failed ({exc}); retry {stalls} of {attempts}")
                    time.sleep(min(8.0, 0.5 * 2 ** stalls))
            finally:
                conn.close()
        with self._lock:
            f.status, f.error = "error", "The camera kept dropping this file."

    def _tick_rate(self) -> None:
        now = time.monotonic()
        with self._lock:
            total = sum(x.received for x in self.files if x.status in ("copying", "done"))
            mark_time, mark_bytes = self._rate_mark
            if not mark_time:
                self._rate_mark = (now, total)
            elif now - mark_time >= 1.0:
                self.rate = 0.7 * self.rate + 0.3 * ((total - mark_bytes) / (now - mark_time))
                self._rate_mark = (now, total)


def safe_name(name: str) -> str:
    """A file name from the camera, made safe to write: no separators, no dot-only names.

    The name comes from the device on the other end of a Wi-Fi network, so it
    is treated as untrusted input even though a real camera sends DJI_….MP4.
    """
    cleaned = re.sub(r"[^A-Za-z0-9._-]", "_", name.rsplit("/", 1)[-1].rsplit("\\", 1)[-1])[:200]
    if not cleaned.strip("."):
        cleaned = "camera-file-" + hashlib.sha1(name.encode()).hexdigest()[:10]
    return cleaned.lstrip(".") or cleaned


def _unique(path: Path) -> Path:
    for n in range(1, 10_000):
        candidate = path.with_name(f"{path.stem}-{n}{path.suffix}")
        if not candidate.exists():
            return candidate
    raise OSError(f"no free name for {path.name}")


def iso_now() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")
