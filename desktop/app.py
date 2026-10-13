"""Offload Desktop (V1): copy footage straight from a DJI Osmo camera.

Runs on the computer. Pairs with the camera over Bluetooth, joins its Wi-Fi,
lists the card and copies new files into a folder of the person's choosing.
No phone, no cable, no cloud. The UI is the React app in web/ (built into
static/app); this module is its local API.

The phone flow (iPhone/Android apps and their receiver) is the separate V2 in
../phone/.
"""

from __future__ import annotations

import os
import secrets
import shutil
import sys
import threading
from functools import wraps
from pathlib import Path

from flask import Flask, jsonify, make_response, render_template, request
from limits import Budget, RateLimiter
from werkzeug.utils import secure_filename

APP_NAME = "Offload"
BASE_DIR = Path(__file__).resolve().parent
FROZEN = getattr(sys, "frozen", False)  # True inside a PyInstaller bundle


def _read_version() -> str:
    """desktop/VERSION, bundled next to app.py in packaged builds."""
    try:
        return (BASE_DIR / "VERSION").read_text(encoding="utf-8").strip() or "dev"
    except OSError:
        return "dev"


VERSION = _read_version()


def _user_data_dir() -> Path:
    """Where a packaged build keeps its settings (never next to the executable)."""
    if sys.platform == "darwin":
        base = Path.home() / "Library" / "Application Support"
    elif os.name == "nt":
        base = Path(os.environ.get("LOCALAPPDATA") or Path.home() / "AppData" / "Local")
    else:
        base = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local" / "share")
    return base / "Offload"


# Unpackaged runs keep settings next to the source; packaged builds use the
# per-user data directory, which survives upgrades.
DATA_DIR = Path(os.environ.get("OSMORELAY_HOME") or (_user_data_dir() if FROZEN else BASE_DIR))

VIDEO_EXT = {".mp4", ".mov", ".m4v", ".avi", ".mkv", ".insv", ".insvbin"}
PHOTO_EXT = {".jpg", ".jpeg", ".png", ".heic", ".heif", ".dng", ".raw", ".cr3", ".nef", ".arw"}
AUDIO_EXT = {".wav", ".aac", ".m4a", ".mp3", ".flac"}


def _env_int(name: str, default: int) -> int:
    try:
        return int(os.environ.get(name, default))
    except (TypeError, ValueError):
        return default


# Per-request budgets. The UI polls reads once a second; a Bluetooth scan is
# something a person retries while switching the camera on.
POLICIES = {
    "read": Budget(rate=2.0, burst=20.0),
    "write": Budget(rate=0.5, burst=12.0),
    "camera_scan": Budget(rate=1 / 8.0, burst=3.0),
}

MAX_CONNECTIONS = _env_int("OSMORELAY_MAX_CONNECTIONS", 16)


# The desktop wrapper sets this so its Stop button works. Read per request:
# the wrapper sets it after this module loads.
def shutdown_allowed() -> bool:
    return os.environ.get("OSMORELAY_ALLOW_SHUTDOWN") == "1"


limiter = RateLimiter()

app = Flask(__name__)
app.config["MAX_CONTENT_LENGTH"] = 1024 * 1024  # JSON only; nothing is uploaded to V1

_lock = threading.RLock()


def classify(path: Path) -> str:
    ext = path.suffix.lower()
    if ext in VIDEO_EXT:
        return "video"
    if ext in PHOTO_EXT:
        return "photo"
    if ext in AUDIO_EXT:
        return "audio"
    return "other"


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
# rate limiting
# --------------------------------------------------------------------------


def client_key() -> str:
    """Only the socket address is trusted; X-Forwarded-For is ignored on purpose."""
    return request.remote_addr or "unknown"


def _policy_for(path: str) -> Budget:
    if path == "/api/camera/scan":
        return POLICIES.get("camera_scan", POLICIES["write"])
    if path in ("/api/camera/offload", "/api/settings", "/api/beta/phone") and request.method == "GET":
        return POLICIES["read"]  # the UI polls these once a second during a copy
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


def port() -> int:
    return int(os.environ.get("OSMORELAY_PORT", "8787"))


# --------------------------------------------------------------------------
# the app page
# --------------------------------------------------------------------------

WEB_INDEX = BASE_DIR / "static" / "app" / "index.html"


@app.get("/")
@require_token
def home():
    """The React app, with a little boot config injected (never the token)."""
    if not WEB_INDEX.exists():
        return ("The web UI is not built yet. Run:  cd web && npm install && npm run build", 503,
                {"Content-Type": "text/plain; charset=utf-8"})
    import json

    boot = json.dumps({"allow_shutdown": shutdown_allowed()}).replace("</", "<\\/")
    html = WEB_INDEX.read_text(encoding="utf-8").replace(
        "<!--OSMO_BOOT-->", f"<script>window.__OSMO__={boot}</script>", 1)
    resp = make_response(html)
    resp.headers["Content-Type"] = "text/html; charset=utf-8"
    resp.headers["Cache-Control"] = "no-store"
    return resp


# --------------------------------------------------------------------------
# direct camera offload (Bluetooth pairing -> camera Wi-Fi -> HTTP pull)
# --------------------------------------------------------------------------

DEMO_CAMERA_ID = "demo-camera"
_offload = None  # camera.offload.Offload | None
_demo_camera = None  # camera.simulator.FakeCamera | None


def _demo_enabled() -> bool:
    return os.environ.get("OSMORELAY_DEMO", "1") != "0"


def _camera_file_landed(path: Path, media, elapsed: float, demo: bool = False) -> str | None:
    """A file arrived from the camera. Files it into OSMORELAY_LIBRARY/<kind> when set."""
    if demo:
        return None
    return _auto_import(path, classify(path), force=True)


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
        choose=True,
    )


def _places():
    """The save-folder setting. OSMORELAY_DESTINATION overrides the default (tests, scripts)."""
    from places import DEFAULT_DESTINATION, Places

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
    from places import PlaceError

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
    from places import PlaceError, choose_folder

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
    from places import PlaceError, reveal

    places = _places()
    payload = request.get_json(silent=True) or {}
    target = Path(str(payload.get("path") or places.destination))
    roots = [Path(p) for p in places.recent] + [DATA_DIR / "demo-inbox"]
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
        "version": VERSION,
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
            env.choose = True  # after reading the card, wait for the person to pick files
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


def _running_offload():
    if _offload is None or _offload.finished:
        return None
    return _offload


@app.post("/api/camera/offload/select")
@require_token
def api_camera_offload_select():
    """The files to download, by camera path. Everything else on the card is left alone."""
    job = _running_offload()
    paths = (request.get_json(silent=True) or {}).get("paths")
    if job is None:
        return jsonify({"error": "nothing is running"}), 409
    if not isinstance(paths, list) or not all(isinstance(p, str) for p in paths):
        return jsonify({"error": "paths must be a list of camera paths"}), 400
    try:
        count = job.select(paths)
    except ValueError as exc:
        return jsonify({"error": str(exc)}), 409
    return jsonify({"selected": count})


def _file_action(action: str):
    job = _running_offload()
    path = (request.get_json(silent=True) or {}).get("path")
    if job is None:
        return jsonify({"error": "nothing is running"}), 409
    if not isinstance(path, str) or not path:
        return jsonify({"error": "path is required"}), 400
    ok = job.stop_file(path) if action == "stop" else job.resume_file(path)
    if not ok:
        message = ("That file has already finished." if action == "stop"
                   else "That file can't be resumed now; connect again to get it.")
        return jsonify({"error": message}), 409
    return jsonify({action: path})


@app.post("/api/camera/offload/file/stop")
@require_token
def api_camera_offload_file_stop():
    return _file_action("stop")


@app.post("/api/camera/offload/file/resume")
@require_token
def api_camera_offload_file_resume():
    return _file_action("resume")


# --------------------------------------------------------------------------
# beta: receive from phone (V2's receiver inside Offload, off by default)
# --------------------------------------------------------------------------


def _beta_phone_enabled() -> bool:
    return bool(_places()._load().get("beta_phone", False))


def _set_beta_phone(enabled: bool) -> None:
    places = _places()
    data = places._load()
    data["beta_phone"] = bool(enabled)
    places._save(data)


@app.get("/api/beta/phone")
@require_token
def api_beta_phone():
    import phone_beta

    return jsonify({"enabled": _beta_phone_enabled(), **phone_beta.status()})


@app.post("/api/beta/phone")
@require_token
def api_beta_phone_toggle():
    """Turn phone receiving on (opens a port on the local network) or off."""
    import phone_beta

    enabled = bool((request.get_json(silent=True) or {}).get("enabled"))
    try:
        phone_beta.start() if enabled else phone_beta.stop()
    except OSError as exc:
        return jsonify({"error": f"Couldn't start phone receiving: {exc}"}), 503
    _set_beta_phone(enabled)
    return jsonify({"enabled": enabled, **phone_beta.status()})


@app.get("/api/beta/phone/qr.png")
@require_token
def api_beta_phone_qr():
    import phone_beta

    if not phone_beta.running():
        return jsonify({"error": "phone receiving is off"}), 409
    resp = make_response(phone_beta.qr_png())
    resp.headers["Content-Type"] = "image/png"
    resp.headers["Cache-Control"] = "no-store"
    return resp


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




# --------------------------------------------------------------------------
# helpers and server
# --------------------------------------------------------------------------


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




def _preflight(listen_port: int, bind: str) -> None:
    """Refuse to start on a busy port instead of printing a lie and dying."""
    import socket as _socket

    probe = _socket.socket(_socket.AF_INET, _socket.SOCK_STREAM)
    # Windows: SO_REUSEADDR would let this bind succeed on a busy port.
    if os.name == "nt":
        probe.setsockopt(_socket.SOL_SOCKET, _socket.SO_EXCLUSIVEADDRUSE, 1)
    else:
        probe.setsockopt(_socket.SOL_SOCKET, _socket.SO_REUSEADDR, 1)
    try:
        probe.bind((bind, listen_port))
    except OSError as exc:
        raise SystemExit(
            f"\n  Cannot bind {bind}:{listen_port} — {exc.strerror}.\n"
            f"  Another Offload is probably still running; try:\n"
            f"      lsof -nP -iTCP:{listen_port} -sTCP:LISTEN\n"
            f"  Or pick a different port:\n"
            f"      OSMORELAY_PORT={listen_port + 1} python app.py\n"
        ) from exc
    finally:
        probe.close()


def server_kwargs() -> dict:
    """Waitress configuration. Local-only by default: V1 needs no LAN clients."""
    return {
        "host": os.environ.get("OSMORELAY_BIND", "127.0.0.1"),
        "port": port(),
        "threads": min(MAX_CONNECTIONS, _env_int("OSMORELAY_THREADS", 8)),
        "connection_limit": MAX_CONNECTIONS,
        "clear_untrusted_proxy_headers": True,
        "channel_timeout": 120,
    }


def prepare() -> None:
    """Start-up housekeeping before serving (shared entry point for desktop.py)."""
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    if _beta_phone_enabled():  # the beta switch was left on last time
        import phone_beta

        try:
            phone_beta.start()
        except OSError as exc:
            print(f"  Phone receiving (beta) didn't start: {exc}", flush=True)


def serve() -> None:
    from waitress import serve as waitress_serve

    waitress_serve(app, **server_kwargs())


if __name__ == "__main__":
    prepare()
    bind = os.environ.get("OSMORELAY_BIND", "127.0.0.1")
    _preflight(port(), bind)
    print(f"\n  {APP_NAME} on http://localhost:{port()}/?token={TOKEN}\n", flush=True)
    serve()
