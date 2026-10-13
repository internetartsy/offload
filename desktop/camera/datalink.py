"""The camera's UDP "datalink": handshake, registration, playback mode, media list.

Once the computer is on the camera's Wi-Fi, the camera listens on UDP
(``9004`` on most bodies) at ``192.168.2.1``. Each packet is::

    [8B transport header][12B routing header][DUML frame]

It is a sliding-window transport. The details that matter, all from the
Osmosis notes (``DumlTransport.kt`` / ``CameraSession.kt``, MIT):

* the handshake proposes a random, 8-aligned base sequence;
* our send sequence advances by 8 per packet and restarts at the camera's
  channel + 8 once its heartbeats have been drained;
* every command's routing header carries our *own* previous sequence as the
  ack — never the camera's — or writes are silently dropped;
* the camera will not keep streaming a window it does not see acknowledged,
  so the ACK echoes its download cursor back.

Only reads are used here (list + keep-alive); nothing on the card is changed.
"""

from __future__ import annotations

import random
import socket
import threading
import time
from dataclasses import dataclass, field
from typing import Callable

from . import duml, manifest

CAMERA_IP = "192.168.2.1"

HANDSHAKE = bytes.fromhex(
    "000064006400c005140000640000019001c005140000640014006400c00514000064000101040102"
)
APP_PRESENCE = bytes.fromhex("170046237c415050000000000002")
LIST_TEMPLATE = bytes.fromhex(
    "4a002a10010000000000010000002d000d0100ffffffffffffffff000100000000000000000000000000"
)
LIST_TRIGGER = bytes.fromhex("4a040e1001000000000001000000")
PAGE_SIZE = 45
NEWEST_SD = 0x00000001
NEWEST_INTERNAL = 0x40000001
MAX_PAGES = 200

Log = Callable[[str], None]


def app_device_info() -> bytes:
    """The 62-byte "APP" identity sent at registration (and to answer 0x00/0x81 over BLE)."""
    b = bytearray(62)
    b[1:4] = b"APP"
    b[41] = 0x02
    b[50] = 0x02
    b[51] = 0x08
    return bytes(b)


def udp_header(pkt_type: int, payload_len: int, session_id: int, seq: int) -> bytes:
    total = 8 + payload_len
    w0 = 0x8000 | (total & 0x3FFF)
    head = (w0.to_bytes(2, "little") + session_id.to_bytes(2, "little")
            + (seq & 0xFFFF).to_bytes(2, "little") + bytes([pkt_type]))
    xor = 0
    for b in head:
        xor ^= b
    return head + bytes([xor])


def routing_header(seq: int, counter: int) -> bytes:
    ack = (seq - 8) & 0xFFFF
    return (ack.to_bytes(2, "little") + (seq & 0xFFFF).to_bytes(2, "little")
            + b"\x00\x00\x00\x00" + bytes([counter & 0xFF, 0x01, 0x00, 0x00]))


def list_command(counter: int, cursor: int, page_size: int = PAGE_SIZE) -> bytes:
    cmd = bytearray(LIST_TEMPLATE)
    cmd[4] = counter
    cmd[10:14] = (cursor & 0xFFFFFFFF).to_bytes(4, "little")
    cmd[14] = page_size
    return bytes(cmd)


def tcp_poke_frame(pin: str = "osmo") -> bytes:
    """SetPairingPIN as written to TCP 7001 to arm the datalink on most bodies."""
    from .ble_pair import pairing_frame

    return pairing_frame(pin)


class Transport:
    """Socket, session id and sequencing. Blocking; one thread at a time."""

    def __init__(self, ip: str, port: int, log: Log = lambda _m: None):
        self.ip = ip
        self.port = port
        self.log = log
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.settimeout(0.2)
        self.session_id = random.randint(0x1000, 0xFFFE)
        self.base_seq = random.randint(0x1000, 0xF000) & 0xFFF8
        self.cam_channel = self.base_seq
        self.udp_seq = 0
        self.duml_seq = 0xA000
        self.counter = 0
        self.peer_cursor = 0
        self.peer_download_cursor = 0

    def close(self) -> None:
        try:
            self.sock.close()
        except OSError:
            pass

    def _send(self, packet: bytes) -> bool:
        try:
            self.sock.sendto(packet, (self.ip, self.port))
            return True
        except OSError:
            return False  # an AP going away mid-session must not crash the caller

    def _advance(self) -> None:
        self.udp_seq = (self.udp_seq + 8) & 0xFFFF

    def send_raw(self, pkt_type: int, payload: bytes) -> None:
        if self._send(udp_header(pkt_type, len(payload), self.session_id, self.udp_seq) + payload):
            self._advance()

    def send_ack(self) -> None:
        def group(v: int) -> bytes:
            return v.to_bytes(2, "little") * 2 + b"\x00" * 4

        payload = group(self.peer_cursor) + group(self.peer_download_cursor) + group(self.base_seq) + b"\x00\x00"
        self._send(udp_header(0x04, len(payload), self.session_id, 0) + payload)

    def send_duml(self, cmd_set: int, cmd_id: int, payload: bytes,
                  receiver_type: int, receiver_id: int, cmd_type: int = 2) -> None:
        self.counter += 1
        routing = routing_header(self.udp_seq, self.counter)
        frame = duml.Frame(
            target=duml.address(receiver_type, receiver_id),
            msg_id=self.duml_seq,
            type=(cmd_type << 5) | (cmd_set << 8) | (cmd_id << 16),
            payload=payload,
        ).encode()
        self.duml_seq = (self.duml_seq + 1) & 0xFFFF
        body = routing + frame
        if self._send(udp_header(0x05, len(body), self.session_id, self.udp_seq) + body):
            self._advance()

    def recv_all(self, seconds: float) -> list[bytes]:
        out: list[bytes] = []
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            try:
                data, _ = self.sock.recvfrom(65536)
            except socket.timeout:
                continue
            except ConnectionResetError:
                # Windows reports an earlier ICMP "port unreachable" as a reset on
                # the next receive; the session itself is fine.
                continue
            except OSError:
                break
            out.append(data)
            if len(data) >= 10:
                channel = data[8] | (data[9] << 8)
                if channel:
                    self.cam_channel = channel
            if len(data) == 34 and data[6] == 0x01:
                self.peer_cursor = data[10] | (data[11] << 8)
                self.peer_download_cursor = data[18] | (data[19] << 8)
        return out

    def handshake(self, attempts: int = 20) -> bytes | None:
        frame = bytearray(HANDSHAKE)
        frame[0:2] = self.base_seq.to_bytes(2, "little")
        for _ in range(attempts):
            self.send_raw(0x00, bytes(frame))
            for reply in self.recv_all(0.35):
                if len(reply) >= 8 and reply[6] == 0x00:
                    return reply
        return None

    def sync_to_peer(self) -> None:
        self.udp_seq = (self.cam_channel + 8) & 0xFFFF


@dataclass
class CameraStatus:
    playback: bool | None = None
    storage_total_mb: int | None = None
    storage_free_mb: int | None = None
    battery_percent: int | None = None
    extra: dict = field(default_factory=dict)


class CameraLink:
    """A media session with a DJI camera over its Wi-Fi."""

    def __init__(self, port: int = 9004, tcp_poke: bool = True, ip: str = CAMERA_IP,
                 log: Log = lambda _m: None, poke_port: int = 7001):
        self.ip = ip
        self.port = port
        self.tcp_poke = tcp_poke
        self.poke_port = poke_port
        self.log = log
        self.tx: Transport | None = None
        self.status = CameraStatus()
        self._keepalive: threading.Thread | None = None
        self._keepalive_on = False
        self._lock = threading.Lock()

    # ---- session ---------------------------------------------------------

    def open(self) -> bool:
        """Handshake and register. Returns False when the camera never answers."""
        self.close()
        self.status = CameraStatus()
        if self.tcp_poke:
            try:
                with socket.create_connection((self.ip, self.poke_port), timeout=1.2) as s:
                    s.sendall(tcp_poke_frame())
                    time.sleep(0.4)
            except OSError as exc:
                self.log(f"datalink: TCP {self.poke_port} poke skipped ({exc})")
        tx = Transport(self.ip, self.port, self.log)
        if tx.handshake() is None:
            self.log(f"datalink: no handshake reply on udp/{self.port}")
            tx.close()
            return False
        for _ in range(5):
            self._parse_status(tx.recv_all(0.4))
            tx.send_ack()
        tx.sync_to_peer()
        self.log(f"datalink: up on udp/{self.port} session=0x{tx.session_id:04x} channel=0x{tx.cam_channel:04x}")
        tx.send_duml(0x00, 0x81, app_device_info(), receiver_type=0x08, receiver_id=2, cmd_type=4)
        self._drain(tx, 0.4)
        tx.send_duml(0x00, 0x88, APP_PRESENCE, receiver_type=0x08, receiver_id=1)
        self._drain(tx, 0.4)
        tx.send_duml(0x03, 0xDA, bytes.fromhex("05ffffffff"), receiver_type=0x03, receiver_id=0)
        self._drain(tx, 0.4)
        self.tx = tx
        return True

    def close(self) -> None:
        self.stop_keepalive(release=True)
        if self.tx:
            self.tx.close()
            self.tx = None

    def _drain(self, tx: Transport, seconds: float) -> list[bytes]:
        got = tx.recv_all(seconds)
        self._parse_status(got)
        tx.send_ack()
        return got

    def _parse_status(self, datagrams: list[bytes]) -> None:
        for datagram in datagrams:
            for frame in duml.scan(datagram):
                p = frame.payload
                if frame.cmd_set == 0x02 and frame.cmd_id == 0x80 and len(p) >= 13:
                    flags = int.from_bytes(p[0:4], "little")
                    playback = bool(flags & 0x40000000)
                    if playback != self.status.playback:
                        self.log(f"datalink: camera reports playback={'yes' if playback else 'no'}")
                    self.status.playback = playback
                    total = int.from_bytes(p[5:9], "little")
                    free = int.from_bytes(p[9:13], "little")
                    if 0 < total < 50_000_000:
                        self.status.storage_total_mb = total
                    if 0 <= free < 50_000_000:
                        self.status.storage_free_mb = free
                elif frame.cmd_set == 0x0D and frame.cmd_id == 0x02 and len(p) >= 21 and p[20] <= 100:
                    self.status.battery_percent = p[20]

    # ---- playback mode ---------------------------------------------------

    def enter_playback(self, attempts: int = 3) -> bool:
        """Put the camera in playback (it stops filming, and lists completely).

        The reply to 0x02/0x0C only means "received"; bit 30 of the camera's own
        0x02/0x80 status is the real answer. Bodies that refuse it get the
        Pocket 3's 0x01/0x01 route.
        """
        tx = self._require()
        self._parse_status(tx.recv_all(0.12))
        if self.status.playback:
            return True
        for _ in range(attempts):
            tx.send_duml(0x02, 0x0C, bytes.fromhex("01010001"), receiver_type=0x01, receiver_id=0)
            deadline = time.monotonic() + 0.9
            while time.monotonic() < deadline:
                got = tx.recv_all(0.1)
                self._parse_status(got)
                if self.status.playback:
                    return True
                reply = duml.find_reply(got, 0x02, 0x0C)
                if reply and reply[0] != 0x00:
                    return self._enter_playback_via_control()
                tx.send_ack()
        return self._enter_playback_via_control()

    def _enter_playback_via_control(self) -> bool:
        tx = self._require()
        prelude = bytes.fromhex("0300000000040000000701")
        enter = bytes.fromhex("0000000000040000000401")
        deadline = time.monotonic() + 2.5
        sent = silent = 0
        while time.monotonic() < deadline:
            tx.send_duml(0x01, 0x01, prelude if sent < 6 else enter, receiver_type=0x01, receiver_id=0, cmd_type=0)
            sent += 1
            got = tx.recv_all(0.05)
            self._parse_status(got)
            if self.status.playback:
                return True
            silent = silent + 1 if not got else 0
            if silent >= 8:
                break
        self.log("datalink: playback not confirmed; listing anyway")
        return False

    # ---- media list ------------------------------------------------------

    def _collect_page(self, sd_cursor: int, internal_cursor: int, batches: int = 15,
                      older: bool = False) -> bytes:
        tx = self._require()
        tx.send_duml(0x00, 0x26, list_command(manifest.SD_QUERY_CTR, sd_cursor), receiver_type=0x01, receiver_id=0)
        blob = bytearray()
        last = -1
        stable = 0
        for batch in range(batches):
            for datagram in tx.recv_all(0.8):
                blob += datagram
            tx.send_ack()
            tx.send_duml(0x00, 0x88, APP_PRESENCE, receiver_type=0x08, receiver_id=1)  # hold playback
            if batch == 1:
                tx.send_duml(0x00, 0x26, LIST_TRIGGER, receiver_type=0x01, receiver_id=0)
            if batch == 2:
                tx.send_duml(0x00, 0x26, list_command(manifest.INTERNAL_QUERY_CTR, internal_cursor),
                             receiver_type=0x01, receiver_id=0)
            raw = bytes(blob)
            count = manifest.count_paths(manifest.reassemble(raw))
            if batch >= 3 and manifest.streams_ended(raw, manifest.SD_QUERY_CTR, manifest.INTERNAL_QUERY_CTR,
                                                     allow_empty=older):
                break
            if batch >= 4 and count > 0 and count == last:
                stable += 1
                if stable >= 2:
                    break
            else:
                stable = 0
            last = count
        return bytes(blob)

    def list_media(self, on_progress: Callable[[int], None] = lambda _n: None,
                   max_pages: int = MAX_PAGES) -> list[manifest.MediaFile]:
        """Every file on the camera, newest first, walking older pages per store."""
        files, slices = manifest.collect(self._collect_page(NEWEST_SD, NEWEST_INTERNAL))
        if not slices[manifest.SD_STORE].files:
            # The card may not be mounted the moment playback starts; ask once more.
            retry, retry_slices = manifest.collect(self._collect_page(NEWEST_SD, NEWEST_INTERNAL, batches=8))
            if len(retry) > len(files):
                files, slices = retry, retry_slices
        seen = {(f.storage, f.path) for f in files}
        on_progress(len(files))
        cursors = {
            manifest.SD_STORE: manifest.oldest_handle(files, manifest.SD_STORE, 1 << 62),
            manifest.INTERNAL_STORE: manifest.oldest_handle(files, manifest.INTERNAL_STORE, 1 << 62),
        }
        full = {store: len(s.files) >= PAGE_SIZE for store, s in slices.items()}
        pages = 1
        while pages < max_pages and any(full[s] and cursors[s] for s in cursors):
            sd = cursors[manifest.SD_STORE] if full[manifest.SD_STORE] and cursors[manifest.SD_STORE] else NEWEST_SD
            internal = (cursors[manifest.INTERNAL_STORE]
                        if full[manifest.INTERNAL_STORE] and cursors[manifest.INTERNAL_STORE] else NEWEST_INTERNAL)
            page, page_slices = manifest.collect(self._collect_page(sd, internal, older=True))
            pages += 1
            fresh = [f for f in page if (f.storage, f.path) not in seen]
            if not fresh:
                break
            for f in fresh:
                seen.add((f.storage, f.path))
            files.extend(fresh)
            on_progress(len(files))
            for store in cursors:
                below = cursors[store] or (1 << 62)
                nxt = manifest.oldest_handle(page, store, below)
                full[store] = bool(nxt) and len(page_slices[store].files) >= PAGE_SIZE
                cursors[store] = nxt or cursors[store]
        self.log(f"datalink: listed {len(files)} files over {pages} page(s)")
        return files

    # ---- keep-alive while downloading ------------------------------------

    def start_keepalive(self) -> None:
        """ACK, beat and hold playback ~1 Hz so the camera keeps its Wi-Fi up."""
        if self._keepalive_on:
            return
        self._keepalive_on = True
        self._release = False

        def run() -> None:
            tick = 0
            while self._keepalive_on and self.tx:
                with self._lock:
                    tx = self.tx
                    if tx is None:
                        break
                    self._parse_status(tx.recv_all(0.2))
                    tx.send_ack()
                    if tick % 3 == 0:
                        tx.send_duml(0x00, 0x88, APP_PRESENCE, receiver_type=0x08, receiver_id=1)
                    if tick % 33 == 0 and self.status.playback:
                        tx.send_duml(0x02, 0x0C, bytes.fromhex("01010001"), receiver_type=0x01, receiver_id=0)
                time.sleep(0.3)
                tick += 1
            if self._release and self.tx:
                with self._lock:
                    self.tx.send_duml(0x02, 0x0C, bytes.fromhex("01010000"), receiver_type=0x01, receiver_id=0)
                    self.tx.recv_all(0.15)

        self._keepalive = threading.Thread(target=run, name="datalink-keepalive", daemon=True)
        self._keepalive.start()

    def stop_keepalive(self, release: bool = False) -> None:
        if not self._keepalive_on:
            return
        self._release = release
        self._keepalive_on = False
        if self._keepalive:
            self._keepalive.join(timeout=1.5)
        self._keepalive = None

    def _require(self) -> Transport:
        if self.tx is None:
            raise RuntimeError("datalink is not open")
        return self.tx
