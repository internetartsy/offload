"""Beta: receive clips from a phone, inside Offload.

The receiver is V2's server (receiver.py, an identical copy of
phone/receiver/app.py), started on the local network only while the beta
switch is on. Offload itself stays on 127.0.0.1; this opens one extra port for
phones, and only for as long as someone wants it open.

Finished uploads land in the same save folder as camera pulls.
"""

from __future__ import annotations

import socket
import threading
from io import BytesIO

DEFAULT_PORT = 8788

_server = None  # waitress server while running
_thread: threading.Thread | None = None
_lock = threading.Lock()
_stopping = threading.Event()


def _receiver():
    import receiver

    # The phone page must never be able to stop Offload itself.
    receiver.shutdown_allowed = lambda: False
    return receiver


def _free_port(preferred: int) -> int:
    for candidate in (preferred, 0):
        probe = socket.socket()
        try:
            probe.bind(("0.0.0.0", candidate))
            return probe.getsockname()[1]
        except OSError:
            continue
        finally:
            probe.close()
    raise OSError("no free port for the phone receiver")


def running() -> bool:
    return _server is not None


def start(port: int = DEFAULT_PORT) -> None:
    """Start the receiver on the LAN. Safe to call when it is already running."""
    global _server, _thread
    with _lock:
        if _server is not None:
            return
        from waitress import create_server

        rx = _receiver()
        chosen = _free_port(port)
        rx.port = lambda: chosen  # its URLs and QR code use the port it really has
        rx.prepare()
        server = create_server(rx.app, host="0.0.0.0", port=chosen, threads=8,
                               clear_untrusted_proxy_headers=True, channel_timeout=300)
        thread = threading.Thread(target=_serve, args=(server,), name="phone-receiver", daemon=True)
        thread.start()
        _server, _thread = server, thread


def _serve(server) -> None:
    try:
        server.run()
    except OSError:
        if not _stopping.is_set():  # closing the socket is how waitress stops; anything else is real
            raise


def stop() -> None:
    global _server, _thread
    with _lock:
        if _server is None:
            return
        _stopping.set()
        _server.close()
        if _thread:
            _thread.join(timeout=3)
        _server, _thread = None, None
        _stopping.clear()


def status() -> dict:
    if not running():
        return {"running": False}
    rx = _receiver()
    session = rx.current_session()
    return {
        "running": True,
        "url": rx.send_url(),
        "host": rx.base_url().split("://", 1)[-1],
        "code": session.code,
        "files": session.files[:50],
    }


def qr_png() -> bytes:
    import qrcode

    img = qrcode.make(_receiver().send_url())
    out = BytesIO()
    img.save(out, format="PNG")
    return out.getvalue()
