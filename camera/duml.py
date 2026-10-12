"""DJI DUML frames: checksums, encoding, and scanning a byte stream for frames.

Frame layout (BLE and datalink alike)::

    55 | len:10 bits + version:6 bits (LE) | crc8 | target:u16 | id:u16 | type:u24 | payload | crc16

``type`` packs ``flags | cmd_set << 8 | cmd_id << 16``; flags ``0x40`` is a
request, ``0xC0`` a response. ``target`` packs the sender in the low byte and
the receiver in the high byte, each as ``(id << 5) | type``.

Ported from Osmosis ``DjiCrc.kt`` / ``DjiMessage.kt`` / ``DumlTransport.kt`` (MIT).
"""

from __future__ import annotations

from dataclasses import dataclass

SOF = 0x55
REQUEST = 0x40
RESPONSE = 0xC0


def _reflected_crc(data: bytes, init: int, poly: int, mask: int) -> int:
    crc = init
    for byte in data:
        crc ^= byte
        for _ in range(8):
            crc = (crc >> 1) ^ poly if crc & 1 else crc >> 1
    return crc & mask


def crc8(data: bytes) -> int:
    """CRC-8 over the first three header bytes (init 0xEE, poly 0x31, reflected)."""
    return _reflected_crc(data, 0x77, 0x8C, 0xFF)


def crc16(data: bytes) -> int:
    """CRC-16 over the whole frame minus its last two bytes (init 0x496C, poly 0x1021, reflected)."""
    return _reflected_crc(data, 0x3692, 0x8408, 0xFFFF)


@dataclass
class Frame:
    target: int
    msg_id: int
    type: int
    payload: bytes = b""

    @property
    def flags(self) -> int:
        return self.type & 0xFF

    @property
    def cmd_set(self) -> int:
        return (self.type >> 8) & 0xFF

    @property
    def cmd_id(self) -> int:
        return (self.type >> 16) & 0xFF

    @property
    def is_request(self) -> bool:
        return self.flags == REQUEST

    def encode(self) -> bytes:
        length = 13 + len(self.payload)
        if length > 0x3FF:
            raise ValueError("DUML frame too long")
        head = bytes([SOF, length & 0xFF, ((length >> 8) & 0x03) | (1 << 2)])
        body = (
            head
            + bytes([crc8(head)])
            + self.target.to_bytes(2, "little")
            + self.msg_id.to_bytes(2, "little")
            + self.type.to_bytes(3, "little")
            + self.payload
        )
        return body + crc16(body).to_bytes(2, "little")

    def response(self, payload: bytes | None = None) -> "Frame":
        """The reply a request expects: swapped target, same id, flags 0xC0."""
        swapped = ((self.target & 0xFF) << 8) | (self.target >> 8)
        return Frame(swapped, self.msg_id, (self.type & 0xFFFF00) | RESPONSE,
                     self.payload if payload is None else payload)


def make_type(cmd_set: int, cmd_id: int, flags: int = REQUEST) -> int:
    return flags | (cmd_set << 8) | (cmd_id << 16)


def address(receiver_type: int, receiver_id: int, sender: int = 0x02) -> int:
    """``target`` for a frame from the app (sender ``0x02``) to a receiver."""
    return sender | (((receiver_id << 5) | receiver_type) << 8)


def decode(data: bytes) -> Frame:
    """Decode exactly one frame, verifying both checksums. Raises ValueError."""
    if len(data) < 13 or data[0] != SOF:
        raise ValueError("not a DUML frame")
    length = (data[1] | (data[2] << 8)) & 0x3FF
    if length != len(data):
        raise ValueError("length mismatch")
    if crc8(data[:3]) != data[3]:
        raise ValueError("bad header CRC")
    if crc16(data[:-2]) != int.from_bytes(data[-2:], "little"):
        raise ValueError("bad CRC")
    return Frame(
        target=int.from_bytes(data[4:6], "little"),
        msg_id=int.from_bytes(data[6:8], "little"),
        type=int.from_bytes(data[8:11], "little"),
        payload=bytes(data[11:-2]),
    )


def try_decode(data: bytes) -> Frame | None:
    try:
        return decode(data)
    except ValueError:
        return None


def scan(raw: bytes) -> list[Frame]:
    """Every CRC-valid frame in ``raw``, found by sliding one byte at a time.

    Datagrams carry transport headers in front of the frame and a frame can be
    split across datagrams, so frames are located rather than assumed. Both
    checksums must pass, which keeps a stray 0x55 from becoming a phantom frame.
    """
    frames: list[Frame] = []
    i = 0
    n = len(raw)
    while i + 13 <= n:
        if raw[i] != SOF:
            i += 1
            continue
        length = (raw[i + 1] | (raw[i + 2] << 8)) & 0x3FF
        version = raw[i + 2] >> 2
        if version != 1 or length < 13 or i + length > n or crc8(raw[i:i + 3]) != raw[i + 3]:
            i += 1
            continue
        frame = try_decode(bytes(raw[i:i + length]))
        if frame is None:
            i += 1
            continue
        frames.append(frame)
        i += length
    return frames


def find_reply(datagrams: list[bytes], cmd_set: int, cmd_id: int) -> bytes | None:
    """Payload of the first non-empty frame with this command across ``datagrams``.

    The camera sends an empty transport ACK before the real answer; skipping
    empty payloads is what keeps that ACK from looking like the reply.
    """
    for datagram in datagrams:
        for frame in scan(datagram):
            if frame.cmd_set == cmd_set and frame.cmd_id == cmd_id and frame.payload:
                return frame.payload
    return None


def pack_string(value: str) -> bytes:
    """DJI string field: ``len:u8`` then UTF-8 bytes."""
    data = value.encode("utf-8")
    if len(data) > 255:
        raise ValueError("string too long for a DJI pack string")
    return bytes([len(data)]) + data


def unpack_status_string(payload: bytes) -> str | None:
    """``[status:u8][len:u8][ascii]`` — the shape of the SSID and password replies."""
    if len(payload) < 2:
        return None
    size = payload[1]
    if 2 + size > len(payload):
        return None
    return payload[2:2 + size].decode("ascii", errors="replace")
