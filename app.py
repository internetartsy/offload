"""OsmoRelay - local receiver for DJI Osmo camera files.

Runs on the desktop (macOS / Windows / Linux). The phone joins the camera's
Wi-Fi, opens the URL shown by this server, and streams media straight to disk
over the local network. No cloud, no cables.
"""

from __future__ import annotations

import mimetypes
import os
import re
import secrets
import shutil
import socket
import sys
import threading
import time
import uuid
import json
from dataclasses import dataclass, field
from datetime import datetime, timezone
from functools import wraps
from pathlib import Path

import qrcode
from flask import Flask, abort, jsonify, make_response, render_template, request, send_file
from limits import Budget, Guard, RateLimiter
from werkzeug.utils import secure_filename

BASE_DIR = Path(__file__).resolve().parent
FROZEN = getattr(sys, "frozen", False)  # True inside a PyInstaller bundle


def _user_data_dir() -> Path:
    """Where a packaged build should keep files.

    Inside a bundle the code directory is replaced on upgrade and may be
    read-only, so footage must never live next to the executable.
    """
    if sys.platform == "darwin":
        base = Path.home() / "Library" / "Application Support"
    elif os.name == "nt":
        base = Path(os.environ.get("LOCALAPPDATA") or Path.home() / "AppData" / "Local")
    else:
        base = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local" / "share")
    return base / "OsmoRelay"


# Unpackaged builds stay next to the source, which is what you want while
# developing. Packaged builds go somewhere that survives an upgrade.
DATA_DIR = Path(os.environ.get("OSMORELAY_HOME") or (_user_data_dir() if FROZEN else BASE_DIR))

INBOX = DATA_DIR / "inbox"
IMPORTED = DATA_DIR / "imported"

VIDEO_EXT = {".mp4", ".mov", ".m4v", ".avi", ".mkv", ".insv", ".insvbin"}
PHOTO_EXT = {".jpg", ".jpeg", ".png", ".heic", ".heif", ".dng", ".raw", ".cr3", ".nef", ".arw"}
AUDIO_EXT = {".wav", ".aac", ".m4a", ".mp3", ".flac"}

CHUNK = 1024 * 1024
CHUNK_DEFAULT = 2 * 1024 * 1024
PARTIAL_TTL = 24 * 60 * 60
MULTIPART_SLACK = 8 * 1024  # room for the multipart envelope, not for payload

GIB = 1024**3


def _env_int(name: str, default: int) -> int:
    try:
        return int(os.environ.get(name, default))
    except (TypeError, ValueError):
        return default


# Per-request-class budgets. Reads are cheap, mutations are not, and a BLE scan
# is expensive enough that letting them repeat is its own denial of service.
POLICIES = {
    "read": Budget(rate=2.0, burst=20.0),
    "chunk": Budget(rate=8.0, burst=40.0),
    "write": Budget(rate=0.5, burst=12.0),
    "scan": Budget(rate=1 / 30.0, burst=2.0),
    # Looking for a camera is something a person retries while they switch it on.
    "camera_scan": Budget(rate=1 / 8.0, burst=3.0),
}

MAX_UPLOAD_BYTES = _env_int("OSMORELAY_MAX_UPLOAD", 64 * GIB)
MAX_PENDING_BYTES = _env_int("OSMORELAY_MAX_PENDING", 200 * GIB)
MAX_CONCURRENT = _env_int("OSMORELAY_MAX_CONCURRENT", 8)
MAX_CONNECTIONS = _env_int("OSMORELAY_MAX_CONNECTIONS", 64)

def tls_enabled() -> bool:
    # Read per request, not at import: tests and the wrapper set the
    # environment after this module loads. (Import-time reads already
    # caused one real bug in the shutdown gate; not repeating it.)
    return os.environ.get("OSMORELAY_TLS") == "1"


def scheme() -> str:
    return "https" if tls_enabled() else "http"

# The desktop wrapper sets this so its Stop button works. Left off by default:
# a shutdown endpoint reachable from the LAN is a denial-of-service button.
# Read per request, not at import: the wrapper sets it after this module loads.
def shutdown_allowed() -> bool:
    return os.environ.get("OSMORELAY_ALLOW_SHUTDOWN") == "1"

limiter = RateLimiter()
guard = Guard(max_concurrent=MAX_CONCURRENT, max_pending_bytes=MAX_PENDING_BYTES)

app = Flask(__name__)
app.config["MAX_CONTENT_LENGTH"] = None

_lock = threading.RLock()  # reentrant: handlers legitimately nest
_partials_lock = threading.RLock()
PARTIALS = INBOX / ".partials"


# --------------------------------------------------------------------------
# sessions
# --------------------------------------------------------------------------


@dataclass
class Session:
    code: str
    created_at: float = field(default_factory=time.time)
    files: list[dict] = field(default_factory=list)

    def to_dict(self) -> dict:
        return {
            "code": self.code,
            "age_seconds": round(time.time() - self.created_at),
            "files": self.files,
        }


_sessions: dict[str, Session] = {}
_active_code: str | None = None


def _new_code() -> str:
    return "".join(secrets.choice("0123456789") for _ in range(6))


def get_session(code: str) -> Session | None:
    with _lock:
        return _sessions.get(code)


def current_session() -> Session:
    global _active_code
    with _lock:
        if _active_code is None or _active_code not in _sessions:
            code = _new_code()
            for _ in range(50):  # bounded: never spin on a pathological collision
                if code not in _sessions:
                    break
                code = _new_code()
            _sessions[code] = Session(code=code)
            _active_code = code
        return _sessions[_active_code]


def classify(path: Path) -> str:
    ext = path.suffix.lower()
    if ext in VIDEO_EXT:
        return "video"
    if ext in PHOTO_EXT:
        return "photo"
    if ext in AUDIO_EXT:
        return "audio"
    return "other"


# --------------------------------------------------------------------------
# partial (resumable) uploads
# --------------------------------------------------------------------------


def merge_ranges(ranges: list[list[int]]) -> list[list[int]]:
    """Coalesce inclusive [start, end] pairs into a minimal sorted set."""
    out: list[list[int]] = []
    for start, end in sorted(ranges):
        if out and start <= out[-1][1] + 1:
            out[-1][1] = max(out[-1][1], end)
        else:
            out.append([start, end])
    return out


def missing_ranges(ranges: list[list[int]], size: int) -> list[list[int]]:
    """Inclusive gaps still needed to cover [0, size)."""
    out: list[list[int]] = []
    cursor = 0
    for start, end in merge_ranges(ranges):
        if start > cursor:
            out.append([cursor, start - 1])
        cursor = max(cursor, end + 1)
    if cursor < size:
        out.append([cursor, size - 1])
    return out


def covered_bytes(ranges: list[list[int]]) -> int:
    return sum(end - start + 1 for start, end in merge_ranges(ranges))


class Partial:
    """A resumable upload backed by a sparse file plus a JSON sidecar."""

    def __init__(self, uid: str, name: str, size: int, fingerprint: str, data: Path, meta: Path):
        self.id = uid
        self.name = name
        self.size = size
        self.fingerprint = fingerprint
        self.data = data
        self.meta = meta
        self.received: list[list[int]] = []
        self.created = time.time()

    @classmethod
    def create(cls, name: str, size: int, fingerprint: str) -> "Partial":
        PARTIALS.mkdir(parents=True, exist_ok=True)
        uid = uuid.uuid4().hex[:16]
        data = PARTIALS / f"{uid}.part"
        meta = PARTIALS / f"{uid}.json"
        with data.open("wb") as fh:
            fh.truncate(size)
        self = cls(uid, name, size, fingerprint, data, meta)
        self.save()
        return self

    @classmethod
    def load(cls, meta: Path) -> "Partial":
        payload = json.loads(meta.read_text())
        uid = payload["id"]
        self = cls(
            uid,
            payload["name"],
            int(payload["size"]),
            payload.get("fingerprint", ""),
            PARTIALS / f"{uid}.part",
            meta,
        )
        self.received = [[int(a), int(b)] for a, b in payload.get("received", [])]
        self.created = float(payload.get("created", time.time()))
        return self

    def save(self) -> None:
        tmp = self.meta.with_suffix(".json.tmp")
        tmp.write_text(
            json.dumps(
                {
                    "id": self.id,
                    "name": self.name,
                    "size": self.size,
                    "fingerprint": self.fingerprint,
                    "received": merge_ranges(self.received),
                    "created": self.created,
                }
            )
        )
        tmp.replace(self.meta)

    def write(self, offset: int, payload: bytes) -> None:
        if offset < 0 or offset + len(payload) > self.size:
            raise ValueError("chunk falls outside the file")
        with self.data.open("r+b") as fh:
            fh.seek(offset)
            fh.write(payload)
        self.received = merge_ranges(self.received + [[offset, offset + len(payload) - 1]])
        self.save()

    def missing(self) -> list[list[int]]:
        return missing_ranges(self.received, self.size)

    def complete(self) -> bool:
        return not self.missing()

    def finalize(self) -> Path:
        """Promote the sparse file into the inbox under a collision-free name."""
        INBOX.mkdir(parents=True, exist_ok=True)
        target = unique_path(INBOX, self.name)
        tmp = target.with_suffix(target.suffix + ".part")
        self.data.replace(tmp)
        tmp.replace(target)
        self.discard()
        return target

    def discard(self) -> None:
        self.data.unlink(missing_ok=True)
        self.meta.unlink(missing_ok=True)


def get_partial(uid: str) -> Partial | None:
    if not re.fullmatch(r"[0-9a-f]{16}", uid or ""):
        return None
    meta = PARTIALS / f"{uid}.json"
    if not meta.exists():
        return None
    try:
        return Partial.load(meta)
    except (ValueError, KeyError, json.JSONDecodeError):
        return None


def sweep_partials(max_age: float = PARTIAL_TTL) -> int:
    """Drop abandoned uploads so the sparse files do not eat the disk."""
    if not PARTIALS.is_dir():
        return 0
    removed = 0
    now = time.time()
    for meta in PARTIALS.glob("*.json"):
        try:
            stale = now - float(json.loads(meta.read_text()).get("created", 0)) > max_age
        except (ValueError, OSError, json.JSONDecodeError):
            stale = True
        if stale:
            partial = get_partial(meta.stem)
            if partial:
                partial.discard()
            else:
                meta.unlink(missing_ok=True)
            (PARTIALS / f"{meta.stem}.part").unlink(missing_ok=True)
            removed += 1
    return removed


def reclaim_capacity() -> int:
    """Re-reserve disk for uploads that survived a restart.

    The guard lives in memory, so after a crash it would believe there is room
    for eight more transfers when the partials already on disk say otherwise.
    """
    rehydrated = 0
    if not PARTIALS.is_dir():
        return 0
    for meta in PARTIALS.glob("*.json"):
        try:
            partial = Partial.load(meta)
        except (ValueError, KeyError, OSError, json.JSONDecodeError):
            continue
        guard.enter(partial.id, partial.size)
        rehydrated += 1
    return rehydrated


def client_key() -> str:
    """Identify the caller for rate limiting.

    Only the socket address is trusted. X-Forwarded-For is attacker-controlled
    unless a proxy you own sets it, so ignoring it is deliberate: letting it
    through would make the limiter trivially bypassable.
    """
    return request.remote_addr or "unknown"


def _policy_for(path: str) -> Budget:
    if path == "/api/scan":
        return POLICIES["scan"]
    if path == "/api/camera/scan":
        return POLICIES.get("camera_scan", POLICIES["scan"])
    if path in ("/api/camera/offload", "/api/settings") and request.method == "GET":
        return POLICIES["read"]  # the UI polls this once a second during a copy
    if path.endswith("/chunk"):
        return POLICIES["chunk"]
    if path.startswith("/api/"):
        return POLICIES["write"]
    return POLICIES["read"]


@app.before_request
def _enforce_budget():
    allowed, retry_after = limiter.check(client_key(), _policy_for(request.path))
    if not allowed:
        resp = jsonify({"error": "slow down", "retry_after": round(retry_after, 1)})
        resp.status_code = 429
        resp.headers["Retry-After"] = str(max(1, round(retry_after)))
        return resp
    return None


# --------------------------------------------------------------------------
# access token
# --------------------------------------------------------------------------

COOKIE = "osmorelay_token"
TOKEN = secrets.token_urlsafe(24)


def _presented_token() -> str:
    header = request.headers.get("Authorization", "")
    if header.lower().startswith("bearer "):
        header = header[7:]
    return (
        header.strip()
        or request.headers.get("X-Osmo-Token", "").strip()
        or request.args.get("token", "").strip()
        or request.cookies.get(COOKIE, "").strip()
    )


def token_is_valid(candidate: str) -> bool:
    return bool(candidate) and secrets.compare_digest(candidate, TOKEN)


def require_token(fn):
    """Gate a route on the session token and hand the browser a cookie."""

    @wraps(fn)
    def wrapper(*args, **kwargs):
        if not token_is_valid(_presented_token()):
            if request.path.startswith("/api/"):
                return jsonify({"error": "missing or invalid token"}), 401
            return render_template("locked.html"), 401

        # A correct token in the URL is remembered, so the pages can drop it
        # from subsequent requests and from shared screenshots.
        if request.args.get("token") == TOKEN:
            resp = make_response(fn(*args, **kwargs))
            resp.set_cookie(
                COOKIE,
                TOKEN,
                httponly=True,
                samesite="Lax",
                max_age=60 * 60 * 24 * 30,
            )
            return resp
        return fn(*args, **kwargs)

    return wrapper


# --------------------------------------------------------------------------
# networking helpers
# --------------------------------------------------------------------------


def lan_ip() -> str:
    """Best-effort primary LAN address without sending any traffic."""
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    try:
        s.connect(("8.8.8.8", 80))
        return s.getsockname()[0]
    except OSError:
        return "127.0.0.1"
    finally:
        s.close()


def port() -> int:
    return int(os.environ.get("OSMORELAY_PORT", "8787"))


def base_url() -> str:
    host = "localhost" if lan_ip() == "127.0.0.1" else lan_ip()
    return f"{scheme()}://{host}:{port()}"


def unique_path(folder: Path, filename: str) -> Path:
    """Return a collision-free path inside folder, guarding traversal."""
    safe = secure_filename(filename) or "unnamed"
    candidate = folder / safe
    if not candidate.exists():
        return candidate
    stem, ext = candidate.stem, candidate.suffix
    n = 1
    while True:
        candidate = folder / f"{stem}-{n}{ext}"
        if not candidate.exists():
            return candidate
        n += 1


# --------------------------------------------------------------------------
# routes
# --------------------------------------------------------------------------


WEB_INDEX = BASE_DIR / "static" / "app" / "index.html"


@app.get("/")
@require_token
def home():
    """The direct-from-camera app (React). Falls back to the classic console
    when the web bundle has not been built (`cd web && npm run build`)."""
    if not WEB_INDEX.exists():
        return dashboard()
    boot = json.dumps({"allow_shutdown": shutdown_allowed()}).replace("</", "<\\/")
    html = WEB_INDEX.read_text(encoding="utf-8").replace(
        "<!--OSMO_BOOT-->", f"<script>window.__OSMO__={boot}</script>", 1)
    resp = make_response(html)
    resp.headers["Content-Type"] = "text/html; charset=utf-8"
    resp.headers["Cache-Control"] = "no-store"
    return resp


@app.get("/classic")
@require_token
def dashboard():
    return render_template(
        "dashboard.html",
        base_url=base_url(),
        send_url=send_url(),
        session=current_session().to_dict(),
        allow_shutdown=shutdown_allowed(),
        tls_enabled=tls_enabled(),
        has_camera_app=WEB_INDEX.exists(),
    )


@app.get("/send")
@require_token
def send_page():
    return render_template("send.html", code=current_session().code)


@app.get("/api/status")
@require_token
def api_status():
    s = current_session()
    info: dict = {
        "base_url": base_url(),
        "code": s.code,
        "inbox": str(INBOX),
        "imported": str(IMPORTED),
        "files": s.files,
        "tls": tls_enabled(),
        "limits": {
            "max_upload_bytes": MAX_UPLOAD_BYTES,
            "max_pending_bytes": MAX_PENDING_BYTES,
            "max_concurrent": MAX_CONCURRENT,
            "max_connections": MAX_CONNECTIONS,
            "in_flight": guard.active,
            "reserved_bytes": guard.reserved_bytes,
        },
    }
    if tls_enabled():
        import tls as tls_mod

        cert_file, _ = tls_mod.cert_paths(DATA_DIR)
        if cert_file.exists():
            info["fingerprint"] = tls_mod.fingerprint(cert_file)
    return jsonify(info)


class UploadTooLarge(Exception):
    """Raised mid-stream when a transfer outgrows MAX_UPLOAD_BYTES."""


@app.post("/api/upload")
@require_token
def api_upload():
    """Stream one file to disk. Accepts multipart/form-data field 'file'."""
    session = current_session()
    upload = request.files.get("file")
    if upload is None or not upload.filename:
        return jsonify({"error": "no file field"}), 400

# Refuse before writing a byte. Slack only covers the multipart envelope,
    # so keep it small — a generous margin would let oversized files through.
    declared = request.content_length or 0
    if declared and declared > MAX_UPLOAD_BYTES + MULTIPART_SLACK:
        return jsonify({"error": "file is larger than the configured limit"}), 413

    INBOX.mkdir(parents=True, exist_ok=True)
    target = unique_path(INBOX, upload.filename)
    tmp = target.with_suffix(target.suffix + ".part")

    started = time.time()
    written = 0
    try:
        with tmp.open("wb") as fh:
            while True:
                chunk = upload.stream.read(CHUNK)
                if not chunk:
                    break
                written += len(chunk)
                # Content-Length can be absent or simply wrong. This is the
                # check that actually holds the line, so it runs per chunk.
                if written > MAX_UPLOAD_BYTES:
                    raise UploadTooLarge()
                fh.write(chunk)
        tmp.replace(target)
    except UploadTooLarge:
        tmp.unlink(missing_ok=True)
        return jsonify({"error": "file is larger than the configured limit"}), 413
    except Exception:
        tmp.unlink(missing_ok=True)
        raise

    record = {
        "id": uuid.uuid4().hex[:12],
        "name": target.name,
        "original": upload.filename,
        "bytes": written,
        "kind": classify(target),
        "mime": mimetypes.guess_type(target.name)[0] or "application/octet-stream",
        "received_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "elapsed": round(time.time() - started, 2),
        "path": str(target),
    }

    destination = _auto_import(target, record["kind"])
    record["imported_to"] = destination
    if destination:
        record["path"] = destination
    else:
        moved = _to_save_folder(target)
        if moved:
            record["path"] = moved
            record["name"] = Path(moved).name  # may have gained a -1 suffix there

    with _lock:
        session.files.insert(0, record)

    return jsonify(record), 201


@app.post("/api/upload/init")
@require_token
def api_upload_init():
    """Open (or re-attach to) a resumable upload and report what is missing."""
    payload = request.get_json(silent=True) or {}
    name = str(payload.get("name") or "").strip()
    try:
        size = int(payload.get("size", 0))
    except (TypeError, ValueError):
        return jsonify({"error": "size must be an integer"}), 400
    fingerprint = str(payload.get("fingerprint") or "")[:64]

    if not name:
        return jsonify({"error": "name is required"}), 400
    if size < 0:
        return jsonify({"error": "size must not be negative"}), 400
    if size > MAX_UPLOAD_BYTES:
        return (
            jsonify(
                {
                    "error": "file is larger than the configured limit",
                    "limit_bytes": MAX_UPLOAD_BYTES,
                }
            ),
            413,
        )
    if not secure_filename(name):
        return jsonify({"error": "name has no usable characters"}), 400

    with _partials_lock:
        # Re-attach to an identical upload so an interrupted send can continue.
        for meta in PARTIALS.glob("*.json") if PARTIALS.is_dir() else []:
            try:
                candidate = Partial.load(meta)
            except (ValueError, KeyError, OSError, json.JSONDecodeError):
                continue
            if (
                candidate.fingerprint == fingerprint
                and candidate.fingerprint
                and candidate.name == name
                and candidate.size == size
            ):
                return jsonify(
                    {
                        "id": candidate.id,
                        "chunk_size": CHUNK_DEFAULT,
                        "missing": candidate.missing(),
                        "resumed": True,
                    }
                )

        partial = Partial.create(name, size, fingerprint)
        ok, reason = guard.enter(partial.id, size)
        if not ok:
            partial.discard()
            resp = jsonify({"error": reason, "in_flight": guard.active})
            resp.status_code = 429
            resp.headers["Retry-After"] = "30"
            return resp
        return jsonify(
            {
                "id": partial.id,
                "chunk_size": CHUNK_DEFAULT,
                "missing": partial.missing(),
                "resumed": False,
            }
        )


@app.get("/api/upload/<uid>")
@require_token
def api_upload_state(uid: str):
    """Report progress for an in-flight upload so a client can re-sync."""
    partial = get_partial(uid)
    if partial is None:
        return jsonify({"error": "unknown upload id"}), 404
    return jsonify(
        {
            "id": partial.id,
            "name": partial.name,
            "size": partial.size,
            "received_bytes": covered_bytes(partial.received),
            "missing": partial.missing(),
            "age_seconds": round(time.time() - partial.created),
        }
    )


@app.post("/api/upload/<uid>/chunk")
@require_token
def api_upload_chunk(uid: str):
    """Accept raw bytes at a byte offset. Returns the remaining gaps."""
    try:
        offset = int(request.args.get("offset", -1))
    except ValueError:
        return jsonify({"error": "bad offset"}), 400

    partial = get_partial(uid)
    if partial is None:
        return jsonify({"error": "unknown upload id"}), 404

    body = request.get_data(cache=False)
    if not body:
        return jsonify({"error": "empty chunk"}), 400
    if offset < 0 or offset + len(body) > partial.size:
        return jsonify({"error": "chunk falls outside the file"}), 416

    with _partials_lock:
        partial.write(offset, body)
        return jsonify(
            {
                "id": partial.id,
                "received_bytes": covered_bytes(partial.received),
                "size": partial.size,
                "missing": partial.missing(),
            }
        )


@app.post("/api/upload/<uid>/finalize")
@require_token
def api_upload_finalize(uid: str):
    """Assemble a complete upload into the inbox and register it."""
    partial = get_partial(uid)
    if partial is None:
        return jsonify({"error": "unknown upload id"}), 404
    if not partial.complete():
        return jsonify({"error": "upload is incomplete", "missing": partial.missing()}), 409

    started = partial.created
    target = partial.finalize()
    guard.release(uid)
    size = target.stat().st_size

    record = {
        "id": uuid.uuid4().hex[:12],
        "name": target.name,
        "original": partial.name,
        "bytes": size,
        "kind": classify(target),
        "mime": mimetypes.guess_type(target.name)[0] or "application/octet-stream",
        "received_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "elapsed": round(time.time() - started, 2),
        "path": str(target),
    }
    destination = _auto_import(target, record["kind"])
    record["imported_to"] = destination
    if destination:
        record["path"] = destination
    else:
        moved = _to_save_folder(target)
        if moved:
            record["path"] = moved
            record["name"] = Path(moved).name  # may have gained a -1 suffix there

    session = current_session()
    with _lock:
        session.files.insert(0, record)
    return jsonify(record), 201


@app.get("/api/files")
@require_token
def api_files():
    return jsonify({"files": current_session().files})


@app.get("/api/files/<file_id>")
@require_token
def api_file(file_id: str):
    for record in current_session().files:
        if record["id"] == file_id:
            if not Path(record["path"]).exists():
                return jsonify({"error": "missing on disk"}), 410
            return send_file(record["path"], as_attachment=True, download_name=record["name"])
    abort(404)


@app.post("/api/files/<file_id>/import")
@require_token
def api_import(file_id: str):
    """Move a received file into the organised library."""
    record = _find(file_id)
    if record is None:
        abort(404)
    src = Path(record["path"])
    if not src.exists():
        return jsonify({"error": "missing on disk"}), 410
    dest = _auto_import(src, record["kind"], force=True)
    if dest is None:
        return jsonify({"error": "no destination configured"}), 409
    record["path"] = str(dest)
    record["imported_to"] = str(dest)
    return jsonify(record)


@app.post("/api/scan")
@require_token
def api_scan():
    """BLE scan for nearby DJI hardware. Proxies to the async scanner."""
    from ble_scan import scan

    seconds = min(max(float(request.args.get("seconds", 6)), 2), 20)
    try:
        devices = scan(duration=seconds)
    except Exception as exc:  # BLE stack missing / permission denied
        return jsonify({"error": str(exc), "devices": []}), 503
    return jsonify({"devices": devices})


# --------------------------------------------------------------------------
# direct camera offload (Bluetooth pairing -> camera Wi-Fi -> HTTP pull)
# --------------------------------------------------------------------------

DEMO_CAMERA_ID = "demo-camera"
_offload = None  # camera.offload.Offload | None
_demo_camera = None  # camera.simulator.FakeCamera | None


def _demo_enabled() -> bool:
    return os.environ.get("OSMORELAY_DEMO", "1") != "0"


def _camera_file_landed(path: Path, media, elapsed: float, demo: bool = False) -> str | None:
    """Register a file pulled from the camera exactly like a phone upload."""
    record = {
        "id": uuid.uuid4().hex[:12],
        "name": path.name,
        "original": media.name,
        "bytes": path.stat().st_size,
        "kind": classify(path),
        "mime": mimetypes.guess_type(path.name)[0] or "application/octet-stream",
        "received_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "elapsed": round(elapsed, 2),
        "path": str(path),
        "source": "demo" if demo else "camera",
    }
    # Camera pulls already land in the folder the person chose; only an explicit
    # OSMORELAY_LIBRARY re-files them by kind.
    destination = None if demo else _auto_import(path, record["kind"], force=True)
    record["imported_to"] = destination
    if destination:
        record["path"] = destination
    with _lock:
        current_session().files.insert(0, record)
    return destination


def _demo_environment():
    """A complete offload environment backed by the built-in stand-in camera."""
    global _demo_camera
    from camera.datalink import CameraLink
    from camera.offload import Environment
    from camera.simulator import FakeCamera, FakePairing

    if _demo_camera is None:
        _demo_camera = FakeCamera(file_size=_env_int("OSMORELAY_DEMO_FILE_BYTES", 6 * 1024 * 1024)).start()
    cam = _demo_camera
    return Environment(
        destination=DATA_DIR / "demo-inbox",
        pairing=lambda _id, on_event, log: FakePairing(on_event, log),
        join=lambda _creds, _log: True,
        reachable=lambda: True,
        link=lambda _model, log: CameraLink(port=cam.udp_port, ip="127.0.0.1",
                                            poke_port=cam.poke_port, log=log),
        http_host="127.0.0.1",
        http_port=cam.http_port,
        on_file=lambda p, m, t: _camera_file_landed(p, m, t, demo=True),
        sort_by_quality=_places().sort_by_quality,
    )


def _places():
    """The save-folder setting. OSMORELAY_DESTINATION overrides the default (tests, scripts)."""
    from camera.places import DEFAULT_DESTINATION, Places

    default = Path(os.environ.get("OSMORELAY_DESTINATION") or DEFAULT_DESTINATION).expanduser()
    settings = Path(os.environ.get("OSMORELAY_SETTINGS") or DATA_DIR / "settings.json")
    return Places(settings, default=default)


def _offload_running() -> bool:
    return _offload is not None and not _offload.finished


@app.get("/api/settings")
@require_token
def api_settings():
    return jsonify(_places().to_dict())


@app.post("/api/settings/destination")
@require_token
def api_settings_destination():
    """Set where camera footage is saved: a typed path or one of the recent folders."""
    from camera.places import PlaceError

    if _offload_running():
        return jsonify({"error": "wait for the current copy to finish"}), 409
    payload = request.get_json(silent=True) or {}
    places = _places()
    try:
        places.set_destination(str(payload.get("path") or ""))
    except PlaceError as exc:
        return jsonify({"error": str(exc)}), 400
    return jsonify(places.to_dict())


@app.post("/api/settings/sorting")
@require_token
def api_settings_sorting():
    """Turn "sort into folders by quality" on or off (remembered)."""
    if _offload_running():
        return jsonify({"error": "wait for the current copy to finish"}), 409
    payload = request.get_json(silent=True) or {}
    places = _places()
    places.set_sort_by_quality(bool(payload.get("enabled")))
    return jsonify(places.to_dict())


@app.post("/api/settings/destination/choose")
@require_token
def api_settings_choose():
    """Open the system folder picker; save the choice unless it was cancelled."""
    from camera.places import PlaceError, choose_folder

    if _offload_running():
        return jsonify({"error": "wait for the current copy to finish"}), 409
    places = _places()
    try:
        chosen = choose_folder(places.destination if places.destination.exists() else Path.home())
        if not chosen:
            return jsonify(dict(places.to_dict(), cancelled=True))
        places.set_destination(chosen)
    except PlaceError as exc:
        return jsonify({"error": str(exc)}), 400
    return jsonify(places.to_dict())


@app.post("/api/reveal")
@require_token
def api_reveal():
    """Show the save folder, or one copied file in it, in Finder."""
    from camera.places import PlaceError, reveal

    places = _places()
    payload = request.get_json(silent=True) or {}
    target = Path(str(payload.get("path") or places.destination))
    roots = [Path(p) for p in places.recent] + [DATA_DIR / "demo-inbox", INBOX]
    try:
        if target == places.destination:
            places.ensure()
        reveal(target, roots)
    except PlaceError as exc:
        return jsonify({"error": str(exc)}), 400
    return jsonify({"shown": str(target)})


@app.get("/api/camera/capabilities")
@require_token
def api_camera_capabilities():
    from camera.models import MODELS
    from camera.scanner import bluetooth_allowed

    return jsonify({
        "bluetooth": bluetooth_allowed(),
        "platform": sys.platform,
        "demo": _demo_enabled(),
        "destination": str(_places().destination),
        "models": [{"name": m.name, "verified": m.verified} for m in MODELS.values()],
    })


@app.post("/api/camera/scan")
@require_token
def api_camera_scan():
    """Look for DJI cameras over Bluetooth. Adds the demo camera when enabled."""
    from camera import scanner

    seconds = min(max(float(request.args.get("seconds", 6)), 2), 15)
    cameras: list[dict] = []
    error = None
    try:
        cameras = [a.to_dict() for a in scanner.scan(seconds)]
    except Exception as exc:  # no Bluetooth permission, adapter off, ...
        error = str(exc)
    if _demo_enabled():
        cameras.append({"id": DEMO_CAMERA_ID, "name": "Demo camera", "rssi": None,
                        "model": "Osmo Pocket 4 Pro (simulated)", "supported": True,
                        "verified": True, "demo": True})
    return jsonify({"cameras": cameras, "error": error})


@app.get("/api/camera/offload")
@require_token
def api_camera_offload_state():
    if _offload is None:
        return jsonify({"phase": "idle"})
    return jsonify(_offload.snapshot())


@app.post("/api/camera/offload")
@require_token
def api_camera_offload_start():
    """Start pulling new files from one camera. One offload at a time."""
    global _offload
    from camera.models import MODELS, resolve
    from camera.offload import Offload, real_environment

    payload = request.get_json(silent=True) or {}
    camera_id = str(payload.get("id") or "").strip()
    if not camera_id:
        return jsonify({"error": "camera id is required"}), 400
    with _lock:
        if _offload is not None and not _offload.finished:
            return jsonify({"error": "an offload is already running"}), 409
        if camera_id == DEMO_CAMERA_ID:
            if not _demo_enabled():
                return jsonify({"error": "the demo camera is disabled"}), 403
            model, name, env = MODELS[0x0022], "Demo camera", _demo_environment()
        else:
            name = str(payload.get("name") or "DJI camera")[:80]
            wanted = str(payload.get("model") or "")
            model = next((m for m in MODELS.values() if m.name == wanted), None) or resolve(None, name)
            if model is None:
                return jsonify({"error": f"{name} is not a supported camera"}), 400
            places = _places()
            env = real_environment(places.ensure(), lambda p, m, t: _camera_file_landed(p, m, t),
                                   sort_by_quality=places.sort_by_quality)
        _offload = Offload(camera_id, name, model, env)
        _offload.start()
    return jsonify(_offload.snapshot()), 202


@app.post("/api/camera/offload/cancel")
@require_token
def api_camera_offload_cancel():
    if _offload is None or _offload.finished:
        return jsonify({"error": "nothing is running"}), 409
    _offload.cancel()
    return jsonify({"cancelling": True})


@app.post("/api/shutdown")
@require_token
def api_shutdown():
    """Stop the receiver. Only reachable when the desktop wrapper asked for it."""
    if not shutdown_allowed():
        return jsonify({"error": "remote shutdown is disabled"}), 403
    threading.Thread(target=_shutdown, daemon=True).start()
    return jsonify({"stopping": True})


def _shutdown() -> None:
    os._exit(0)


@app.get("/qr.png")
@require_token
def qr():
    img = qrcode.make(send_url())
    path = BASE_DIR / ".qr.png"
    img.save(path)
    return send_file(path, mimetype="image/png")


# --------------------------------------------------------------------------
# helpers
# --------------------------------------------------------------------------


def _find(file_id: str) -> dict | None:
    for record in current_session().files:
        if record["id"] == file_id:
            return record
    return None


def _to_save_folder(src: Path) -> str | None:
    """Move a finished phone upload into the save folder the person chose.

    Same folder as camera pulls, so all footage is in one place. A failed move
    (disk full, drive unplugged) leaves the file safely in the inbox.
    """
    try:
        folder = _places().ensure()
        if src.parent.resolve() == folder.resolve():
            return None
        dest = unique_path(folder, src.name)
        shutil.move(str(src), str(dest))
        return str(dest)
    except OSError as exc:
        print(f"  Kept {src.name} in the inbox; could not move it to the save folder: {exc}", flush=True)
        return None


def _auto_import(src: Path, kind: str, force: bool = False) -> str | None:
    """Route a finished file into IMPORTED/<kind>. Returns new path or None."""
    target_root = os.environ.get("OSMORELAY_LIBRARY")
    if not target_root:
        return None
    root = Path(target_root).expanduser()
    dest_dir = root / kind
    dest_dir.mkdir(parents=True, exist_ok=True)
    dest = unique_path(dest_dir, src.name)
    if force or not src.with_suffix(src.suffix + ".part").exists():
        shutil.move(str(src), str(dest))
        return str(dest)
    return None


def send_url() -> str:
    """Pairing URL. The token rides in the query string so a scanned QR just works."""
    return f"{base_url()}/send?token={TOKEN}"


def _slug(value: str) -> str:
    return re.sub(r"[^A-Za-z0-9._-]", "_", value)[:120]


def _preflight(listen_port: int, bind: str) -> None:
    """Refuse to start on a busy port instead of printing a lie and dying."""
    import socket as _socket

    probe = _socket.socket(_socket.AF_INET, _socket.SOCK_STREAM)
    probe.setsockopt(_socket.SOL_SOCKET, _socket.SO_REUSEADDR, 1)
    try:
        probe.bind((bind, listen_port))
    except OSError as exc:
        raise SystemExit(
            f"\n  Cannot bind {bind}:{listen_port} — {exc.strerror}.\n"
            f"  Another OsmoRelay is probably still running; try:\n"
            f"      lsof -nP -iTCP:{listen_port} -sTCP:LISTEN\n"
            f"  Or pick a different port:\n"
            f"      OSMORELAY_PORT={listen_port + 1} python app.py\n"
        ) from exc
    finally:
        probe.close()


def server_kwargs() -> dict:
    """Configuration for the WSGI server.

    Kept pure and separate from the serve call so the policy is testable
    without binding a socket.
    """
    threads = min(MAX_CONNECTIONS, _env_int("OSMORELAY_THREADS", MAX_CONNECTIONS))
    return {
        "host": os.environ.get("OSMORELAY_BIND", "0.0.0.0"),
        "port": port(),
        "threads": threads,
        "connection_limit": MAX_CONNECTIONS,
        # Enforced on the byte stream, not just the declared Content-Length.
        "max_request_body_size": MAX_UPLOAD_BYTES + MULTIPART_SLACK,
        # We bind 0.0.0.0 and identify clients by socket address. Trusting
        # X-Forwarded-* would let any caller forge its own identity and defeat
        # the rate limiter.
        "clear_untrusted_proxy_headers": True,
        # Generous enough that a slow 4K push is not killed mid-transfer.
        # If it does drop, the client resumes from the last acknowledged gap.
        "channel_timeout": 300,
        "cleanup_interval": 30,
    }


def serve() -> None:
    if tls_enabled():
        serve_tls()
    else:
        from waitress import serve as waitress_serve

        waitress_serve(app, **server_kwargs())


def serve_tls() -> None:
    """Serve HTTPS via cheroot (waitress cannot do TLS)."""
    import tls as tls_mod
    from cheroot import wsgi
    from cheroot.ssl.builtin import BuiltinSSLAdapter

    (cert_file, key_file), renewed = tls_mod.ensure(DATA_DIR)
    if renewed:
        print("  Certificate renewed — the fingerprint below changed. "
              "Re-verify it on your phone.", flush=True)

    server = wsgi.Server(
        (os.environ.get("OSMORELAY_BIND", "0.0.0.0"), port()),
        app,
        numthreads=min(MAX_CONNECTIONS, _env_int("OSMORELAY_THREADS", MAX_CONNECTIONS)),
    )
    # cheroot 11 ignores unknown attributes, so a typo here would silently
    # serve PLAINTEXT on an https:// URL. There is a test that connects with
    # TLS and another that refuses plaintext; both must stay green.
    server.ssl_adapter = BuiltinSSLAdapter(str(cert_file), str(key_file))
    server.max_request_body_size = MAX_UPLOAD_BYTES + MULTIPART_SLACK
    server.timeout = 300
    server.start()


@app.get("/api/fingerprint")
@require_token
def api_fingerprint():
    """The certificate fingerprint, for out-of-band verification."""
    if not tls_enabled():
        return jsonify({"tls": False, "fingerprint": None})
    import tls as tls_mod

    cert_file, _ = tls_mod.cert_paths(DATA_DIR)
    return jsonify({"tls": True, "fingerprint": tls_mod.fingerprint(cert_file)})


if __name__ == "__main__":
    INBOX.mkdir(parents=True, exist_ok=True)
    PARTIALS.mkdir(parents=True, exist_ok=True)
    current_session()
    dropped = sweep_partials()
    resumed = reclaim_capacity()

    bind = os.environ.get("OSMORELAY_BIND", "0.0.0.0")
    _preflight(port(), bind)

    print(f"\n  OsmoRelay listening on {base_url()}")
    print(f"  Desktop: {base_url()}/?token={TOKEN}")
    print(f"  Phone:   {send_url()}")
    print(f"  Pairing code {current_session().code}  ·  token {TOKEN}")
    if tls_enabled():
        import tls as tls_mod

        (cert_file, _), renewed = tls_mod.ensure(DATA_DIR)
        print("  TLS on — certificate fingerprint:")
        print(f"  {tls_mod.fingerprint(cert_file)}")
        if renewed:
            print("  (new certificate: verify the fingerprint on your phone before accepting)")
    print(f"  Bound to {bind}:{port()}  ·  limits {MAX_UPLOAD_BYTES // GIB} GiB/file, "
          f"{MAX_CONCURRENT} concurrent, {MAX_PENDING_BYTES // GIB} GiB reserved, "
          f"{MAX_CONNECTIONS} connections")
    if dropped:
        print(f"  Swept {dropped} abandoned upload(s)")
    if resumed:
        print(f"  Re-reserved disk for {resumed} upload(s) in flight")
    if bind == "0.0.0.0":
        print("\n  Reachable by every device on this network. To restrict it:\n"
              "      OSMORELAY_BIND=127.0.0.1 python app.py\n")
    else:
        print()

    # serve() blocks forever, so anything still sitting in stdout's block
    # buffer would stay invisible to anyone reading the log or a pipe.
    sys.stdout.flush()
    serve()