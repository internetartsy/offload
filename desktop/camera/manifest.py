"""Decode the DJI media list ("CompositePack" manifest) into files to download.

The camera answers a list query (``0x00/0x26``) with a run of ``0x00/0x27``
frames. Each carries a 10-byte sub-header (``4A <kind> .. .. <ctr> ..``) and,
for data frames (kind ``0x01``), a chunk of the manifest. Byte 4 of the
sub-header echoes the counter of the query being answered, which is how the
SD-card answer and the internal-storage answer are told apart.

Inside the reassembled manifest, every record carries length-delimited fields:

    1a <total> 00 00 00 01 "DCIM/…"   media path (anchor; one per record)
    0d <len> "<name>.<ext>"           filename, read for its extension
    [03|00] [ff|fe] 19 06             marker 8 bytes after the record head;
                                      handle = u32 at head, video size = u32 at head-4

Only what a download needs is decoded: path, extension, handle, size. Ported
from Osmosis ``CameraSession.kt`` (MIT); resolution/fps/star decoding is left out.
"""

from __future__ import annotations

from dataclasses import dataclass, field

from . import duml

VIDEO_EXTS = {"MP4", "MOV", "OSV", "INSV"}
PHOTO_EXTS = {"JPG", "JPEG", "DNG", "HEIC"}
PROXY_EXTS = {"LRF", "LRV", "XRF"}

SD_STORE = 0
INTERNAL_STORE = 1
SD_QUERY_CTR = 1
INTERNAL_QUERY_CTR = 2


@dataclass
class MediaFile:
    path: str  # e.g. DCIM/DJI_001/DJI_20260714225011_0078_D (no extension on most bodies)
    ext: str = ""
    handle: int = 0
    size: int = 0
    storage: int | None = None  # /v2?storage= mount; None until known
    proxy_ext: str | None = None
    resolution: str | None = None  # "3840x2160"; videos only
    fps: int | None = None

    @property
    def name(self) -> str:
        base = self.path.rsplit("/", 1)[-1]
        if self.ext and not base.upper().endswith("." + self.ext):
            return f"{base}.{self.ext}"
        return base

    @property
    def remote_path(self) -> str:
        """The path the HTTP API expects: the manifest path plus its extension."""
        if self.ext and not self.path.upper().endswith("." + self.ext):
            return f"{self.path}.{self.ext}"
        return self.path

    @property
    def is_video(self) -> bool:
        return self.ext in VIDEO_EXTS

    @property
    def slow_motion(self) -> bool:
        """Recorded at 100 fps or more (100/120/200/240): DJI's slow-motion rates.

        Only as reliable as the file list: a camera that stores slow motion
        already conformed to 30 fps reports 30, and the clip sorts as normal.
        """
        return bool(self.is_video and self.fps and self.fps >= 100)

    @property
    def category(self) -> str:
        """The quality folder this file is sorted into, e.g. "1080p 30fps Portrait"."""
        if self.is_video:
            parts = [resolution_label(self.resolution) or "Video"]
            if self.slow_motion:
                parts.insert(0, "Slow motion")
            if self.fps:
                parts.append(f"{self.fps}fps")
            shape = orientation(self.resolution)
            if shape:
                parts.append(shape)
            return " ".join(parts)
        if self.ext in PHOTO_EXTS:
            return "Photos"
        return "Other"

    def url_path(self, storage: int | None = None) -> str:
        mount = self.storage if storage is None else storage
        return f"/v2?storage={0 if mount is None else mount}&path={self.remote_path}"

    def to_dict(self) -> dict:
        return {
            "name": self.name,
            "path": self.remote_path,
            "ext": self.ext,
            "kind": "video" if self.is_video else "photo" if self.ext in PHOTO_EXTS else "other",
            "slow_motion": self.slow_motion,
            "size": self.size,
            "storage": self.storage,
            "handle": self.handle,
            "resolution": self.resolution,
            "resolution_label": resolution_label(self.resolution),
            "orientation": orientation(self.resolution),
            "category": self.category,
            "fps": self.fps,
        }


@dataclass
class Slice:
    """What one store's answer looked like: its files and whether the camera closed it."""

    files: list[MediaFile] = field(default_factory=list)
    ended: bool = False


# The video-format byte at head+7, empirically mapped by Osmosis against SD cards.
# DJI-wide: the same code means the same size on every body seen so far.
RESOLUTIONS = {
    10: "1920x1080", 12: "1920x1440", 16: "3840x2160", 45: "2688x1512",
    66: "1080x1920", 67: "1512x2688", 95: "2688x2016", 103: "3840x2880",
    105: "1080x1080", 106: "2160x2160", 107: "3072x3072", 108: "1728x3072",
    125: "3840x3840",
}


def orientation(resolution: str | None) -> str | None:
    """Landscape, Portrait or Square, from the recorded frame size."""
    if not resolution:
        return None
    w, h = (int(v) for v in resolution.split("x"))
    return "Landscape" if w > h else "Portrait" if h > w else "Square"


def resolution_label(resolution: str | None) -> str | None:
    """The name people use: 4K, 2.7K, 1080p … by the longer side."""
    if not resolution:
        return None
    w, h = (int(v) for v in resolution.split("x"))
    long_side, short_side = max(w, h), min(w, h)
    if long_side >= 3800:
        return "4K"
    if long_side >= 3000:
        return "3K"
    if short_side >= 2160:
        return "2160p"  # square 2160x2160: neither 4K wide nor 1080p
    if long_side >= 2600:
        return "2.7K"
    if short_side >= 1080:
        return "1080p"
    return f"{short_side}p"


def _next_head(data: bytes, head: int, hi: int) -> int:
    m = head + 9
    stop = min(hi, len(data)) - 4
    while m < stop:
        if data[m] in (0x03, 0x00) and data[m + 1] in (0xFF, 0xFE) and data[m + 2] == 0x19 and data[m + 3] == 0x06:
            return m - 8
        m += 1
    return hi


def _fps(data: bytes, start: int, end: int) -> int | None:
    """Frame rate from the record's rational (num/1000 or num/1001), bounded by the next record."""
    fps = None
    stop = min(end, len(data)) - 8
    for i in range(max(0, start), stop + 1):
        den = _u32(data, i + 4)
        if den in (1000, 1001):
            num = _u32(data, i)
            if 20_000 <= num <= 250_000:
                fps = round(num / den)
    return fps


def _u32(data: bytes, offset: int) -> int:
    return int.from_bytes(data[offset:offset + 4], "little")


def reassemble(raw: bytes, counter: int | None = None) -> bytes:
    """Concatenate the manifest chunks out of raw datagrams (sub-headers stripped).

    With ``counter`` set, only chunks answering that query are kept. Without it,
    falls back to ``raw`` itself when it holds more media paths than the
    reassembly — which is the case when ``raw`` is already a bare manifest.
    """
    out = bytearray()
    for frame in duml.scan(raw):
        p = frame.payload
        if frame.cmd_set != 0x00 or frame.cmd_id != 0x27 or len(p) <= 10:
            continue
        if p[0] != 0x4A or p[1] != 0x01:
            continue
        if counter is not None and p[4] != counter:
            continue
        out += p[10:]
    data = bytes(out)
    if counter is not None:
        return data
    return data if data and count_paths(data) >= count_paths(raw) else bytes(raw)


def chunk_tally(raw: bytes) -> dict[int, dict[int, int]]:
    """``{counter: {kind: frames}}`` for every ``0x00/0x27`` frame (kind 4 start, 1 data, 3 end)."""
    tally: dict[int, dict[int, int]] = {}
    for frame in duml.scan(raw):
        p = frame.payload
        if frame.cmd_set == 0x00 and frame.cmd_id == 0x27 and len(p) >= 10 and p[0] == 0x4A:
            kinds = tally.setdefault(p[4], {})
            kinds[p[1]] = kinds.get(p[1], 0) + 1
    return tally


def streams_ended(raw: bytes, *required: int, allow_empty: bool = False) -> bool:
    """Has the camera closed every answer it opened (and each ``required`` one)?

    A store closes with an end frame, or by opening and sending no data at all
    (an empty card). Unless ``allow_empty``, at least one store must have
    carried data; an older page past the end of the card legitimately carries none.
    """
    tally = chunk_tally(raw)
    if not allow_empty and not any(kinds.get(0x01, 0) for kinds in tally.values()):
        return False

    def closed(counter: int) -> bool:
        kinds = tally.get(counter)
        if kinds is None:
            return False
        return kinds.get(0x03, 0) > 0 or (kinds.get(0x04, 0) > 0 and kinds.get(0x01, 0) == 0)

    return all(closed(c) for c in required) and all(closed(c) for c in tally)


def _path_field(data: bytes, i: int, sub: int, prefix: str) -> tuple[str, int] | None:
    """``1a <total> 00 00 00 <sub> <ascii>`` at ``i`` → (value, end offset)."""
    if i + 6 > len(data) or data[i] != 0x1A or data[i + 2:i + 5] != b"\x00\x00\x00" or data[i + 5] != sub:
        return None
    size = data[i + 1] - 6
    if size < len(prefix) or i + 6 + size > len(data):
        return None
    raw = data[i + 6:i + 6 + size]
    if not all(0x20 <= b <= 0x7E for b in raw):
        return None
    value = raw.decode("ascii")
    return (value, i + 6 + size) if value.startswith(prefix) else None


def _media_fields(data: bytes) -> list[tuple[int, int, str]]:
    found = []
    i = 0
    while i < len(data):
        hit = _path_field(data, i, 1, "DCIM/")
        if hit:
            found.append((i, hit[1], hit[0]))
            i = hit[1]
        else:
            i += 1
    return found


def count_paths(data: bytes) -> int:
    return len({path for _, _, path in _media_fields(data)})


def _extension(data: bytes, base: str, lo: int, hi: int) -> tuple[str, str | None]:
    ext, proxy = "", None
    for n in range(lo, max(lo, hi - 2)):
        if data[n] != 0x0D:
            continue
        size = data[n + 1]
        if size <= len(base) or n + 2 + size > len(data):
            continue
        value = data[n + 2:n + 2 + size].decode("latin-1")
        if len(value) > len(base) + 1 and value.startswith(base) and value[len(base)] == ".":
            candidate = value[len(base) + 1:].upper()
            if candidate in VIDEO_EXTS or candidate in PHOTO_EXTS:
                ext = candidate
            elif candidate in PROXY_EXTS:
                proxy = candidate
    return ext, proxy


def _record_head(data: bytes, lo: int, self_pos: int) -> int:
    """Offset of the record head: 8 bytes before its ``[03|00] [ff|fe] 19 06`` marker.

    The scan stops at the record's own media path, never past it: running into
    the next record would hand this file a neighbour's handle.
    """
    m = max(lo, 8)
    while m < self_pos - 4:
        if data[m] in (0x03, 0x00) and data[m + 1] in (0xFF, 0xFE) and data[m + 2] == 0x19 and data[m + 3] == 0x06:
            return m - 8
        m += 1
    return -1


def _photo_size(data: bytes, lo: int, self_pos: int, tagged: bool) -> int:
    """A still's byte size: u32 14 bytes before its ``19 06`` tag."""
    if tagged:
        return _u32(data, self_pos - 21)
    for q in range(lo, self_pos - 3):
        if data[q] in (0xFF, 0xFE) and data[q + 1] == 0x19 and data[q + 2] == 0x06 and q + 1 >= 14:
            return _u32(data, q + 1 - 14)
    return 0


def decode(manifest: bytes) -> list[MediaFile]:
    """Every media record in a reassembled manifest, de-duplicated by path."""
    fields = _media_fields(manifest)
    files: dict[str, MediaFile] = {}
    for k, (pos, end, path) in enumerate(fields):
        if path in files:
            continue
        lo = fields[k - 1][1] if k else 0
        hi = fields[k + 1][0] if k + 1 < len(fields) else len(manifest)
        base = path.rsplit("/", 1)[-1]
        ext, proxy = _extension(manifest, base, lo, hi)
        head = _record_head(manifest, lo, pos)
        # The `19 06` tag sits at a fixed spot 7 bytes before the path field on
        # every body, including stills whose guard byte the head scan rejects.
        tagged = pos >= 21 and manifest[pos - 7:pos - 5] == b"\x19\x06"
        handle = _u32(manifest, head) if head >= 0 else 0
        if not handle and tagged:
            handle = _u32(manifest, pos - 17)
        if ext in VIDEO_EXTS:
            size = _u32(manifest, head - 4) if head >= 4 else 0
        else:
            size = _photo_size(manifest, lo, pos, tagged)
        resolution = fps = None
        if ext in VIDEO_EXTS and head >= 0:
            if head + 7 < len(manifest):
                resolution = RESOLUTIONS.get(manifest[head + 7])
            fps = _fps(manifest, head, _next_head(manifest, head, hi))
        files[path] = MediaFile(path=path, ext=ext, handle=handle, size=size, proxy_ext=proxy,
                                resolution=resolution, fps=fps)
    return list(files.values())


def collect(raw: bytes) -> tuple[list[MediaFile], dict[int, Slice]]:
    """Split one collected blob into per-store answers and decode each.

    Files from the SD query get ``storage=0`` and from the internal query
    ``storage=1``, the mount the HTTP API wants. When the camera does not echo
    the counter (or answers both queries with one list), the stores cannot be
    told apart, so the merged list comes back with ``storage=None`` for the
    caller to probe.
    """
    tally = chunk_tally(raw)
    slices: dict[int, Slice] = {}
    for counter, store in ((SD_QUERY_CTR, SD_STORE), (INTERNAL_QUERY_CTR, INTERNAL_STORE)):
        data = reassemble(raw, counter)
        files = decode(data) if data else []
        for f in files:
            f.storage = store
        slices[store] = Slice(files=files, ended=tally.get(counter, {}).get(0x03, 0) > 0)

    sd, internal = slices[SD_STORE].files, slices[INTERNAL_STORE].files
    same = sd and internal and {f.path for f in sd} == {f.path for f in internal}
    if (not sd and not internal) or same:
        return decode(reassemble(raw)), slices

    merged: dict[str, MediaFile] = {}
    for f in internal + sd:  # internal first; it is the larger store on every body seen
        merged.setdefault(f.path, f)
    return list(merged.values()), slices


def oldest_handle(files: list[MediaFile], store: int, below: int) -> int | None:
    """The cursor for the next older page of one store: its smallest handle under ``below``."""
    handles = [f.handle for f in files if f.storage == store and 0 < f.handle < below]
    return min(handles) if handles else None
