"""A stand-in DJI camera for demos and tests: datalink over UDP plus the HTTP file API.

It speaks just enough of the protocol for :class:`camera.datalink.CameraLink`
to run unchanged — handshake, heartbeats, playback status, and a media list
streamed as ``0x00/0x27`` chunks — and serves deterministic file bytes over
``/v2?storage=N&path=…`` with Range support. The file list comes from a real
captured Osmo Pocket 4 manifest; file sizes are scaled down so a demo copy
takes seconds rather than minutes.
"""

from __future__ import annotations

import hashlib
import socket
import socketserver
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from . import duml, manifest
from .ble_pair import PairingError, WifiCredentials
from .datalink import udp_header

FIXTURE = Path(__file__).resolve().parent / "demo_manifest.bin"
CHUNK = 400


def _chunk_frames(counter: int, data: bytes) -> list[bytes]:
    """The 0x00/0x27 frames answering one list query: start, data…, end."""

    def frame(kind: int, seq: int, chunk: bytes = b"") -> bytes:
        sub = bytes([0x4A, kind, 0, 0, counter, 0]) + seq.to_bytes(2, "little") + b"\x00\x00"
        return duml.Frame(0x0201, 0x1000 + seq, duml.make_type(0x00, 0x27, 0x00), sub + chunk).encode()

    frames = [frame(0x04, 0)]
    for seq, start in enumerate(range(0, len(data), CHUNK), 1):
        frames.append(frame(0x01, seq, data[start:start + CHUNK]))
    frames.append(frame(0x03, len(frames)))
    return frames


class FakeCamera:
    """UDP datalink + HTTP media server on localhost."""

    def __init__(self, manifest_bytes: bytes | None = None, file_size: int = 6 * 1024 * 1024,
                 drop_after: int | None = None):
        self.manifest = manifest_bytes if manifest_bytes is not None else FIXTURE.read_bytes()
        self.files = {f.remote_path: f for f in manifest.decode(self.manifest)}
        self.file_size = file_size
        self.drop_after = drop_after  # cut each first GET after this many bytes, to test resume
        self.playback = False
        self.list_queries: list[tuple[int, int]] = []
        self._dropped: set[str] = set()
        self._stop = threading.Event()
        self.udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.udp.bind(("127.0.0.1", 0))
        self.udp.settimeout(0.1)
        self.udp_port = self.udp.getsockname()[1]
        self.poke = socketserver.TCPServer(("127.0.0.1", 0), _PokeHandler)
        self.poke_port = self.poke.server_address[1]
        self.http = ThreadingHTTPServer(("127.0.0.1", 0), _handler_for(self))
        self.http_port = self.http.server_address[1]
        self.session = 0
        self.channel = 0x5000
        self._threads: list[threading.Thread] = []

    # ---- lifecycle -------------------------------------------------------

    def start(self) -> "FakeCamera":
        for target in (self._udp_loop, self.http.serve_forever, self.poke.serve_forever):
            t = threading.Thread(target=target, daemon=True)
            t.start()
            self._threads.append(t)
        return self

    def stop(self) -> None:
        self._stop.set()
        self.http.shutdown()
        self.poke.shutdown()
        self.http.server_close()
        self.poke.server_close()
        self.udp.close()

    def content(self, path: str) -> bytes:
        seed = hashlib.sha256(path.encode()).digest()
        return (seed * (self.file_size // len(seed) + 1))[: self.file_size]

    # ---- datalink --------------------------------------------------------

    def _send(self, addr, pkt_type: int, payload: bytes) -> None:
        self.channel = (self.channel + 8) & 0xFFFF
        self.udp.sendto(udp_header(pkt_type, len(payload), self.session, self.channel) + payload, addr)

    def _status(self, addr) -> None:
        flags = 0x40000000 if self.playback else 0
        payload = flags.to_bytes(4, "little") + b"\x00" + (61035).to_bytes(4, "little") \
            + (40211).to_bytes(4, "little")
        frame = duml.Frame(0x0201, 0x2000, duml.make_type(0x02, 0x80, 0x00), payload).encode()
        self._send(addr, 0x01, b"\x00" * 12 + frame)
        heartbeat = bytearray(26)
        heartbeat[2:4] = (0x7000).to_bytes(2, "little")
        heartbeat[10:12] = (0x7000).to_bytes(2, "little")
        self._send(addr, 0x01, bytes(heartbeat))  # 34-byte window frame

    def _udp_loop(self) -> None:
        last_status = 0.0
        peer = None
        while not self._stop.is_set():
            try:
                data, addr = self.udp.recvfrom(65536)
            except socket.timeout:
                data = None
            except ConnectionResetError:
                # Windows: a status packet sent to the last client's closed port
                # comes back as a reset here; keep serving the next client.
                data = None
            except OSError:
                break
            if data is not None:
                peer = addr
                self._handle(data, addr)
            if peer and time.monotonic() - last_status > 0.3:
                last_status = time.monotonic()
                self._status(peer)

    def _handle(self, data: bytes, addr) -> None:
        if len(data) < 8:
            return
        pkt_type = data[6]
        if pkt_type == 0x00:
            self.session = int.from_bytes(data[2:4], "little")
            self.channel = int.from_bytes(data[8:10], "little") or 0x5000
            self._send(addr, 0x00, data[8:])
            return
        if pkt_type != 0x05:
            return
        for frame in duml.scan(data[20:]):
            key = (frame.cmd_set, frame.cmd_id)
            if key == (0x02, 0x0C):
                self.playback = frame.payload[-1:] == b"\x01"
                self._reply(addr, frame, b"\x00")
                self._status(addr)
            elif key == (0x00, 0x26) and frame.payload[:2] == b"\x4a\x00":
                counter = frame.payload[4]
                cursor = int.from_bytes(frame.payload[10:14], "little")
                self.list_queries.append((counter, cursor))
                newest = cursor in (0x00000001, 0x40000001)
                body = self.manifest if (counter == manifest.INTERNAL_QUERY_CTR and newest) else b""
                frames = _chunk_frames(counter, body) if body else _chunk_frames(counter, b"")[:1] + \
                    _chunk_frames(counter, b"")[-1:]
                for f in frames:
                    self._send(addr, 0x01, b"\x00" * 12 + f)
            elif frame.is_request:
                self._reply(addr, frame, b"\x00")

    def _reply(self, addr, frame: duml.Frame, payload: bytes) -> None:
        self._send(addr, 0x01, b"\x00" * 12 + frame.response(payload).encode())


class _PokeHandler(socketserver.BaseRequestHandler):
    def handle(self) -> None:
        self.request.recv(256)


def _handler_for(cam: FakeCamera):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_args) -> None:
            pass

        def _target(self) -> tuple[str, int] | None:
            parsed = urllib.parse.urlparse(self.path)
            if parsed.path != "/v2":
                return None
            query = urllib.parse.parse_qs(parsed.query)
            path = query.get("path", [""])[0]
            storage = int(query.get("storage", ["0"])[0])
            if path not in cam.files or storage != 1:
                return None
            return path, storage

        def do_HEAD(self) -> None:
            target = self._target()
            if not target:
                self.send_response(404)
                self.end_headers()
                return
            self.send_response(200)
            self.send_header("Content-Length", str(cam.file_size))
            self.end_headers()

        def do_GET(self) -> None:
            target = self._target()
            if not target:
                self.send_response(404)
                self.end_headers()
                return
            body = cam.content(target[0])
            start = 0
            ranged = self.headers.get("Range", "")
            if ranged.startswith("bytes="):
                start = int(ranged[6:].split("-")[0] or 0)
            chunk = body[start:]
            self.send_response(206 if start else 200)
            self.send_header("Content-Length", str(len(chunk)))
            self.end_headers()
            if cam.drop_after and target[0] not in cam._dropped and len(chunk) > cam.drop_after:
                cam._dropped.add(target[0])
                self.wfile.write(chunk[:cam.drop_after])
                self.wfile.flush()
                self.close_connection = True
                return
            for i in range(0, len(chunk), 64 * 1024):
                self.wfile.write(chunk[i:i + 64 * 1024])
                time.sleep(0.004)  # a little camera-like pacing so progress is visible

    return Handler


class FakePairing:
    """Plays the Bluetooth stage: connect, ask for approval, hand over credentials."""

    def __init__(self, on_event, log, approve_after: float = 2.0):
        self.on_event = on_event
        self.log = log
        self.approve_after = approve_after
        self.credentials: WifiCredentials | None = None
        self.error: str | None = None
        self._got = threading.Event()
        self._closed = threading.Event()

    def start(self) -> None:
        def run() -> None:
            steps = [(0.4, "connected"), (0.6, "approve"), (self.approve_after, "paired")]
            for delay, name in steps:
                if self._closed.wait(delay):
                    return
                self.on_event(name, None)
            if self._closed.wait(0.8):
                return
            self.credentials = WifiCredentials("OsmoPocket4P-DEMO", "demo-password")
            self.on_event("credentials", self.credentials)
            self._got.set()

        threading.Thread(target=run, daemon=True).start()

    def wait_for_credentials(self, timeout: float) -> WifiCredentials:
        if not self._got.wait(timeout) or self.credentials is None:
            raise PairingError("waiting")
        return self.credentials

    def close(self) -> None:
        self._closed.set()
