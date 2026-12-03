//! DJI DUML frames: checksums, encoding, and scanning a byte stream for frames.
//!
//! Frame layout (Bluetooth and datalink alike):
//!
//! ```text
//! 55 | len:10 bits + version:6 bits (LE) | crc8 | target:u16 | id:u16 | type:u24 | payload | crc16
//! ```
//!
//! `type` packs `flags | cmd_set << 8 | cmd_id << 16`; flags `0x40` is a
//! request, `0xC0` a response. `target` packs the sender in the low byte and
//! the receiver in the high byte, each as `(id << 5) | type`.
//!
//! Port of `desktop/camera/duml.py`, itself from Osmosis `DjiCrc.kt` /
//! `DjiMessage.kt` / `DumlTransport.kt` (MIT).

pub const SOF: u8 = 0x55;
pub const REQUEST: u8 = 0x40;
pub const RESPONSE: u8 = 0xC0;

/// Shortest possible frame: header, target, id, type and CRC with no payload.
pub const MIN_FRAME: usize = 13;
const MAX_FRAME: usize = 0x3FF;

fn reflected_crc(data: &[u8], init: u32, poly: u32, mask: u32) -> u32 {
    let mut crc = init;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ poly } else { crc >> 1 };
        }
    }
    crc & mask
}

/// CRC-8 over the first three header bytes.
pub fn crc8(data: &[u8]) -> u8 {
    reflected_crc(data, 0x77, 0x8C, 0xFF) as u8
}

/// CRC-16 over the whole frame minus its last two bytes.
pub fn crc16(data: &[u8]) -> u16 {
    reflected_crc(data, 0x3692, 0x8408, 0xFFFF) as u16
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub target: u16,
    pub msg_id: u16,
    /// `flags | cmd_set << 8 | cmd_id << 16` (24 bits).
    pub kind: u32,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    NotAFrame,
    LengthMismatch,
    BadHeaderCrc,
    BadCrc,
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotAFrame => "not a DUML frame",
            Self::LengthMismatch => "length mismatch",
            Self::BadHeaderCrc => "bad header CRC",
            Self::BadCrc => "bad CRC",
        })
    }
}

impl std::error::Error for DecodeError {}

impl Frame {
    pub fn new(target: u16, msg_id: u16, kind: u32, payload: impl Into<Vec<u8>>) -> Self {
        Self { target, msg_id, kind, payload: payload.into() }
    }

    pub fn flags(&self) -> u8 {
        (self.kind & 0xFF) as u8
    }

    pub fn cmd_set(&self) -> u8 {
        ((self.kind >> 8) & 0xFF) as u8
    }

    pub fn cmd_id(&self) -> u8 {
        ((self.kind >> 16) & 0xFF) as u8
    }

    pub fn is_request(&self) -> bool {
        self.flags() == REQUEST
    }

    /// The frame as bytes. Panics if the payload would push it past 1023 bytes,
    /// which no command this app sends comes near.
    pub fn encode(&self) -> Vec<u8> {
        let length = MIN_FRAME + self.payload.len();
        assert!(length <= MAX_FRAME, "DUML frame too long");
        let head = [SOF, (length & 0xFF) as u8, (((length >> 8) & 0x03) as u8) | (1 << 2)];
        let mut out = Vec::with_capacity(length);
        out.extend_from_slice(&head);
        out.push(crc8(&head));
        out.extend_from_slice(&self.target.to_le_bytes());
        out.extend_from_slice(&self.msg_id.to_le_bytes());
        out.extend_from_slice(&self.kind.to_le_bytes()[..3]);
        out.extend_from_slice(&self.payload);
        let crc = crc16(&out);
        out.extend_from_slice(&crc.to_le_bytes());
        out
    }

    /// The reply a request expects: swapped target, same id, flags 0xC0.
    pub fn response(&self, payload: Option<Vec<u8>>) -> Frame {
        let swapped = ((self.target & 0xFF) << 8) | (self.target >> 8);
        Frame {
            target: swapped,
            msg_id: self.msg_id,
            kind: (self.kind & 0xFF_FF00) | RESPONSE as u32,
            payload: payload.unwrap_or_else(|| self.payload.clone()),
        }
    }
}

pub fn make_type(cmd_set: u8, cmd_id: u8, flags: u8) -> u32 {
    flags as u32 | (cmd_set as u32) << 8 | (cmd_id as u32) << 16
}

/// `target` for a frame from the app (sender `0x02`) to a receiver.
pub fn address(receiver_type: u8, receiver_id: u8) -> u16 {
    0x02 | ((((receiver_id as u16) << 5) | receiver_type as u16) << 8)
}

fn u16_le(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([data[at], data[at + 1]])
}

/// Decode exactly one frame, verifying both checksums.
pub fn decode(data: &[u8]) -> Result<Frame, DecodeError> {
    if data.len() < MIN_FRAME || data[0] != SOF {
        return Err(DecodeError::NotAFrame);
    }
    let length = (u16_le(data, 1) & 0x3FF) as usize;
    if length != data.len() {
        return Err(DecodeError::LengthMismatch);
    }
    if crc8(&data[..3]) != data[3] {
        return Err(DecodeError::BadHeaderCrc);
    }
    let n = data.len();
    if crc16(&data[..n - 2]) != u16_le(data, n - 2) {
        return Err(DecodeError::BadCrc);
    }
    Ok(Frame {
        target: u16_le(data, 4),
        msg_id: u16_le(data, 6),
        kind: data[8] as u32 | (data[9] as u32) << 8 | (data[10] as u32) << 16,
        payload: data[11..n - 2].to_vec(),
    })
}

pub fn try_decode(data: &[u8]) -> Option<Frame> {
    decode(data).ok()
}

/// Every CRC-valid frame in `raw`, found by sliding one byte at a time.
///
/// Datagrams carry transport headers in front of the frame and a frame can be
/// split across datagrams, so frames are located rather than assumed. Both
/// checksums must pass, which keeps a stray 0x55 from becoming a phantom frame.
pub fn scan(raw: &[u8]) -> Vec<Frame> {
    let mut frames = Vec::new();
    let n = raw.len();
    let mut i = 0;
    while i + MIN_FRAME <= n {
        if raw[i] != SOF {
            i += 1;
            continue;
        }
        let length = (u16_le(raw, i + 1) & 0x3FF) as usize;
        let version = raw[i + 2] >> 2;
        if version != 1 || length < MIN_FRAME || i + length > n || crc8(&raw[i..i + 3]) != raw[i + 3] {
            i += 1;
            continue;
        }
        match try_decode(&raw[i..i + length]) {
            Some(frame) => {
                frames.push(frame);
                i += length;
            }
            None => i += 1,
        }
    }
    frames
}

/// Payload of the first non-empty frame with this command across `datagrams`.
///
/// The camera sends an empty transport ACK before the real answer; skipping
/// empty payloads keeps that ACK from looking like the reply.
pub fn find_reply<'a, I>(datagrams: I, cmd_set: u8, cmd_id: u8) -> Option<Vec<u8>>
where
    I: IntoIterator<Item = &'a [u8]>,
{
    datagrams
        .into_iter()
        .flat_map(scan)
        .find(|f| f.cmd_set() == cmd_set && f.cmd_id() == cmd_id && !f.payload.is_empty())
        .map(|f| f.payload)
}

/// DJI string field: `len:u8` then UTF-8 bytes. Panics past 255 bytes.
pub fn pack_string(value: &str) -> Vec<u8> {
    let data = value.as_bytes();
    assert!(data.len() <= 255, "string too long for a DJI pack string");
    let mut out = Vec::with_capacity(1 + data.len());
    out.push(data.len() as u8);
    out.extend_from_slice(data);
    out
}

/// `[status:u8][len:u8][ascii]` — the shape of the SSID and password replies.
pub fn unpack_status_string(payload: &[u8]) -> Option<String> {
    if payload.len() < 2 {
        return None;
    }
    let size = payload[1] as usize;
    if 2 + size > payload.len() {
        return None;
    }
    // Python decodes ASCII with errors="replace": anything above 0x7F becomes U+FFFD.
    Some(payload[2..2 + size].iter().map(|&b| if b < 0x80 { b as char } else { '\u{FFFD}' }).collect())
}

pub fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

/// Query battery percentage and power state from camera.
pub fn get_battery_request(msg_id: u16) -> Frame {
    Frame::new(address(0x02, 0x01), msg_id, make_type(0x0D, 0x02, REQUEST), vec![])
}

/// Decode battery percentage (0-100) from camera reply.
pub fn parse_battery_percent(payload: &[u8]) -> Option<u8> {
    if payload.is_empty() {
        return None;
    }
    let pct = payload[0];
    if pct <= 100 {
        Some(pct)
    } else if payload.len() > 1 && payload[1] <= 100 {
        Some(payload[1])
    } else {
        None
    }
}

#[cfg(test)]
pub(crate) fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Frames published in the Osmosis protocol notes (MEDIA_PROTOCOL.md);
    // the same vectors as desktop/tests/test_camera_protocol.py.
    const PUBLISHED: [&str; 4] = [
        "55110492020100a040020c01010001b63b",
        "551c041b022800a0400088170008237b41505000000000000002d9e6",
        "551204c7020300a04003da05ffffffff4490",
        "550d0433024800a0800000017e",
    ];

    #[test]
    fn published_frames_round_trip() {
        for h in PUBLISHED {
            let raw = unhex(h);
            assert_eq!(decode(&raw).unwrap().encode(), raw, "{h}");
        }
    }

    #[test]
    fn frame_built_from_parts_matches_capture() {
        let frame = Frame::new(address(0x01, 0), 0xA000, make_type(0x02, 0x0C, REQUEST), unhex("01010001"));
        assert_eq!(hex(&frame.encode()), PUBLISHED[0]);
    }

    #[test]
    fn corrupt_frame_is_rejected() {
        let mut raw = unhex(PUBLISHED[0]);
        raw[12] ^= 0xFF;
        assert_eq!(decode(&raw), Err(DecodeError::BadCrc));
    }

    #[test]
    fn scan_finds_frames_behind_transport_headers_and_skips_stray_sof() {
        let (a, b) = (unhex(PUBLISHED[0]), unhex(PUBLISHED[2]));
        let mut stream = vec![0x55, 0x10, 0x00];
        stream.extend(std::iter::repeat_n(0u8, 17));
        stream.extend(&a);
        stream.extend([0x55, 0x55]);
        stream.extend(&b);
        let found: Vec<_> = scan(&stream).iter().map(|f| (f.cmd_set(), f.cmd_id())).collect();
        assert_eq!(found, vec![(0x02, 0x0C), (0x03, 0xDA)]);
    }

    #[test]
    fn response_swaps_target_and_keeps_id() {
        let req = Frame::new(0x0207, 0x1234, make_type(0x07, 0x46, REQUEST), vec![1]);
        let resp = req.response(None);
        assert_eq!((resp.target, resp.msg_id, resp.flags()), (0x0702, 0x1234, RESPONSE));
    }

    #[test]
    fn find_reply_skips_the_empty_ack() {
        let ack = Frame::new(0x0207, 1, make_type(0x00, 0x26, RESPONSE), vec![]).encode();
        let real = Frame::new(0x0207, 1, make_type(0x00, 0x26, RESPONSE), vec![9, 9]).encode();
        let datagrams = [ack.as_slice(), real.as_slice()];
        assert_eq!(find_reply(datagrams, 0x00, 0x26), Some(vec![9, 9]));
    }

    #[test]
    fn strings() {
        assert_eq!(pack_string("osmo"), b"\x04osmo");
        assert_eq!(unpack_status_string(b"\x00\x08s3cretpw").as_deref(), Some("s3cretpw"));
        assert_eq!(unpack_status_string(b"\x00\x09short"), None);
        assert_eq!(unpack_status_string(b"\x00"), None);
    }

    #[test]
    fn battery_parsing() {
        assert_eq!(parse_battery_percent(&[84, 0]), Some(84));
        assert_eq!(parse_battery_percent(&[255, 18]), Some(18));
        assert_eq!(parse_battery_percent(&[]), None);
    }
}
