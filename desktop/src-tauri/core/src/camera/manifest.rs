//! Decode the DJI media list ("CompositePack" manifest) into files to download.
//!
//! The camera answers a list query (`0x00/0x26`) with a run of `0x00/0x27`
//! frames. Each carries a 10-byte sub-header (`4A <kind> .. .. <ctr> ..`) and,
//! for data frames (kind `0x01`), a chunk of the manifest. Byte 4 of the
//! sub-header echoes the counter of the query being answered, which is how the
//! SD-card answer and the internal-storage answer are told apart.
//!
//! Inside the reassembled manifest, every record carries length-delimited fields:
//!
//! ```text
//! 1a <total> 00 00 00 01 "DCIM/…"   media path (anchor; one per record)
//! 0d <len> "<name>.<ext>"           filename, read for its extension
//! [03|00] [ff|fe] 19 06             marker 8 bytes after the record head;
//!                                   handle = u32 at head, video size = u32 at head-4
//! ```
//!
//! Port of `desktop/camera/manifest.py` (from Osmosis `CameraSession.kt`, MIT).
//! The output must match the Python decoder field for field; the golden
//! files in `desktop/tests/fixtures/osmosis/` are the authority for both.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use super::duml;

pub const VIDEO_EXTS: [&str; 4] = ["MP4", "MOV", "OSV", "INSV"];
pub const PHOTO_EXTS: [&str; 4] = ["JPG", "JPEG", "DNG", "HEIC"];
pub const PROXY_EXTS: [&str; 3] = ["LRF", "LRV", "XRF"];

pub const SD_STORE: u8 = 0;
pub const INTERNAL_STORE: u8 = 1;
pub const SD_QUERY_CTR: u8 = 1;
pub const INTERNAL_QUERY_CTR: u8 = 2;

/// The video-format byte at head+7, empirically mapped by Osmosis against SD cards.
/// DJI-wide: the same code means the same size on every body seen so far.
pub fn resolution_for(code: u8) -> Option<&'static str> {
    Some(match code {
        10 => "1920x1080",
        12 => "1920x1440",
        16 => "3840x2160",
        45 => "2688x1512",
        66 => "1080x1920",
        67 => "1512x2688",
        95 => "2688x2016",
        103 => "3840x2880",
        105 => "1080x1080",
        106 => "2160x2160",
        107 => "3072x3072",
        108 => "1728x3072",
        125 => "3840x3840",
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaFile {
    /// e.g. `DCIM/DJI_001/DJI_20260714225011_0078_D` (no extension on most bodies)
    pub path: String,
    pub ext: String,
    pub handle: u32,
    pub size: u64,
    /// `/v2?storage=` mount; None until known.
    pub storage: Option<u8>,
    pub proxy_ext: Option<String>,
    /// `"3840x2160"`; videos only.
    pub resolution: Option<String>,
    pub fps: Option<u32>,
    /// When the camera says it was recorded, in seconds since 1970, if the list
    /// carries it (GoPro does; DJI dates come from the file name instead).
    pub created: Option<i64>,
}

fn dims(resolution: &str) -> Option<(u32, u32)> {
    let (w, h) = resolution.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// Landscape, Portrait or Square, from the recorded frame size.
pub fn orientation(resolution: Option<&str>) -> Option<&'static str> {
    let (w, h) = dims(resolution?)?;
    Some(if w > h { "Landscape" } else if h > w { "Portrait" } else { "Square" })
}

/// The name people use: 4K, 2.7K, 1080p … by the longer side.
pub fn resolution_label(resolution: Option<&str>) -> Option<String> {
    let (w, h) = dims(resolution?)?;
    let (long_side, short_side) = (w.max(h), w.min(h));
    Some(
        if long_side >= 3800 {
            "4K".into()
        } else if long_side >= 3000 {
            "3K".into()
        } else if short_side >= 2160 {
            "2160p".into() // square 2160x2160: neither 4K wide nor 1080p
        } else if long_side >= 2600 {
            "2.7K".into()
        } else if short_side >= 1080 {
            "1080p".into()
        } else {
            format!("{short_side}p")
        },
    )
}

impl MediaFile {
    pub fn name(&self) -> String {
        let base = self.path.rsplit('/').next().unwrap_or(&self.path);
        if !self.ext.is_empty() && !base.to_uppercase().ends_with(&format!(".{}", self.ext)) {
            format!("{base}.{}", self.ext)
        } else {
            base.to_string()
        }
    }

    /// The path the HTTP API expects: the manifest path plus its extension.
    pub fn remote_path(&self) -> String {
        if !self.ext.is_empty() && !self.path.to_uppercase().ends_with(&format!(".{}", self.ext)) {
            format!("{}.{}", self.path, self.ext)
        } else {
            self.path.clone()
        }
    }

    pub fn is_video(&self) -> bool {
        VIDEO_EXTS.contains(&self.ext.as_str())
    }

    pub fn is_photo(&self) -> bool {
        PHOTO_EXTS.contains(&self.ext.as_str())
    }

    /// Recorded at 100 fps or more (100/120/200/240): DJI's slow-motion rates.
    /// Only as reliable as the file list: a camera that stores slow motion
    /// already conformed to 30 fps reports 30, and the clip sorts as normal.
    pub fn slow_motion(&self) -> bool {
        self.is_video() && self.fps.is_some_and(|f| f >= 100)
    }

    /// The quality folder this file is sorted into, e.g. "1080p 30fps Portrait".
    pub fn category(&self) -> String {
        if self.is_video() {
            let res = self.resolution.as_deref();
            let mut parts = vec![resolution_label(res).unwrap_or_else(|| "Video".into())];
            if self.slow_motion() {
                parts.insert(0, "Slow motion".into());
            }
            if let Some(fps) = self.fps.filter(|&f| f > 0) {
                parts.push(format!("{fps}fps"));
            }
            if let Some(shape) = orientation(res) {
                parts.push(shape.into());
            }
            return parts.join(" ");
        }
        if self.is_photo() { "Photos".into() } else { "Other".into() }
    }

    /// Shoot date extracted from DJI filenames like `DJI_20260714225011_…`.
    /// Returns `"YYYY-MM-DD"` when the pattern matches, `None` otherwise.
    pub fn shoot_date(&self) -> Option<String> {
        let base = self.path.rsplit('/').next().unwrap_or(&self.path);
        // DJI filenames: DJI_YYYYMMDDHHMMSS_… or GoPro: GOPR_YYYYMMDD_…
        let digits: Option<&str> = base.split('_').find_map(|seg| {
            if seg.len() >= 8 && seg.chars().take(8).all(|c| c.is_ascii_digit()) {
                Some(seg)
            } else {
                None
            }
        });
        // Only the leading YYYYMMDD matters; DJI appends HHMMSS to the same block.
        let Some(digits) = digits else {
            // No date in the name (GoPro's GX010042.MP4): the list's own
            // recording time, as the camera's clock has it.
            return self.created.filter(|t| *t > 0).map(civil_date);
        };
        let seg = &digits[..8];
        let (y, md) = seg.split_at(4);
        let (m, d) = md.split_at(2);
        // Basic validity: month 01-12, day 01-31
        let month: u8 = m.parse().ok()?;
        let day: u8 = d.parse().ok()?;
        if month >= 1 && month <= 12 && day >= 1 && day <= 31 {
            Some(format!("{y}-{m}-{d}"))
        } else {
            None
        }
    }

    /// When the clip was recorded, in seconds since 1970, for the saved
    /// file's modified time. The list's own time when it carries one (GoPro);
    /// otherwise the `YYYYMMDDHHMMSS` in a DJI file name, which is the
    /// camera's clock (set from the phone), read as this computer's local time.
    pub fn shoot_time(&self) -> Option<i64> {
        if let Some(t) = self.created.filter(|t| *t > 0) {
            return Some(t);
        }
        let base = self.path.rsplit('/').next().unwrap_or(&self.path);
        let stamp = base.split('_').find(|seg| seg.len() >= 14 && seg[..14].bytes().all(|b| b.is_ascii_digit()))?;
        let naive = chrono::NaiveDateTime::parse_from_str(&stamp[..14], "%Y%m%d%H%M%S").ok()?;
        use chrono::TimeZone;
        chrono::Local.from_local_datetime(&naive).earliest().map(|t| t.timestamp())
    }

    pub fn url_path(&self, storage: Option<u8>) -> String {
        let mount = storage.or(self.storage).unwrap_or(0);
        format!("/v2?storage={mount}&path={}", self.remote_path())
    }

    /// The same fields, names and values as Python's `MediaFile.to_dict()`.
    pub fn info(&self) -> MediaInfo {
        let res = self.resolution.as_deref();
        MediaInfo {
            name: self.name(),
            path: self.remote_path(),
            ext: self.ext.clone(),
            kind: if self.is_video() { "video" } else if self.is_photo() { "photo" } else { "other" },
            slow_motion: self.slow_motion(),
            size: self.size,
            storage: self.storage,
            handle: self.handle,
            resolution: self.resolution.clone(),
            resolution_label: resolution_label(res),
            orientation: orientation(res),
            category: self.category(),
            fps: self.fps,
            shoot_date: self.shoot_date(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MediaInfo {
    pub name: String,
    pub path: String,
    pub ext: String,
    pub kind: &'static str,
    pub slow_motion: bool,
    pub size: u64,
    pub storage: Option<u8>,
    pub handle: u32,
    pub resolution: Option<String>,
    pub resolution_label: Option<String>,
    pub orientation: Option<&'static str>,
    pub category: String,
    pub fps: Option<u32>,
    /// `"YYYY-MM-DD"` extracted from the filename, or `None` when not parseable.
    pub shoot_date: Option<String>,
}

/// What one store's answer looked like: its files and whether the camera closed it.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    pub files: Vec<MediaFile>,
    pub ended: bool,
}

/// Little-endian u32 at `offset`, tolerating a short tail the way Python's
/// `int.from_bytes(data[o:o+4])` does (missing bytes count as absent, not zero-padded high).
fn u32_at(data: &[u8], offset: usize) -> u32 {
    let end = (offset + 4).min(data.len());
    if offset >= end {
        return 0;
    }
    data[offset..end].iter().rev().fold(0u32, |acc, &b| (acc << 8) | b as u32)
}

fn is_marker(data: &[u8], m: usize) -> bool {
    matches!(data[m], 0x03 | 0x00) && matches!(data[m + 1], 0xFF | 0xFE) && data[m + 2] == 0x19 && data[m + 3] == 0x06
}

fn next_head(data: &[u8], head: usize, hi: usize) -> usize {
    let stop = hi.min(data.len()) as isize - 4;
    let mut m = head + 9;
    while (m as isize) < stop {
        if is_marker(data, m) {
            return m - 8;
        }
        m += 1;
    }
    hi
}

/// Frame rate from the record's rational (num/1000 or num/1001), bounded by the next record.
fn fps_between(data: &[u8], start: usize, end: usize) -> Option<u32> {
    let stop = end.min(data.len()) as isize - 8;
    let mut fps = None;
    let mut i = start as isize;
    while i <= stop {
        let at = i as usize;
        let den = u32_at(data, at + 4);
        if den == 1000 || den == 1001 {
            let num = u32_at(data, at);
            if (20_000..=250_000).contains(&num) {
                // Python's round() rounds halves to even; match it exactly.
                fps = Some((num as f64 / den as f64).round_ties_even() as u32);
            }
        }
        i += 1;
    }
    fps
}

/// Concatenate the manifest chunks out of raw datagrams (sub-headers stripped).
///
/// With `counter` set, only chunks answering that query are kept. Without it,
/// falls back to `raw` itself when it holds more media paths than the
/// reassembly, which is the case when `raw` is already a bare manifest.
pub fn reassemble(raw: &[u8], counter: Option<u8>) -> Vec<u8> {
    let mut out = Vec::new();
    for frame in duml::scan(raw) {
        let p = &frame.payload;
        if frame.cmd_set() != 0x00 || frame.cmd_id() != 0x27 || p.len() <= 10 {
            continue;
        }
        if p[0] != 0x4A || p[1] != 0x01 {
            continue;
        }
        if counter.is_some_and(|c| p[4] != c) {
            continue;
        }
        out.extend_from_slice(&p[10..]);
    }
    if counter.is_some() {
        return out;
    }
    if !out.is_empty() && count_paths(&out) >= count_paths(raw) { out } else { raw.to_vec() }
}

/// `{counter: {kind: frames}}` for every `0x00/0x27` frame (kind 4 start, 1 data, 3 end).
pub fn chunk_tally(raw: &[u8]) -> BTreeMap<u8, BTreeMap<u8, u32>> {
    let mut tally: BTreeMap<u8, BTreeMap<u8, u32>> = BTreeMap::new();
    for frame in duml::scan(raw) {
        let p = &frame.payload;
        if frame.cmd_set() == 0x00 && frame.cmd_id() == 0x27 && p.len() >= 10 && p[0] == 0x4A {
            *tally.entry(p[4]).or_default().entry(p[1]).or_default() += 1;
        }
    }
    tally
}

/// Has the camera closed every answer it opened (and each `required` one)?
///
/// A store closes with an end frame, or by opening and sending no data at all
/// (an empty card). Unless `allow_empty`, at least one store must have
/// carried data; an older page past the end of the card legitimately carries none.
pub fn streams_ended(raw: &[u8], required: &[u8], allow_empty: bool) -> bool {
    let tally = chunk_tally(raw);
    let count = |kinds: &BTreeMap<u8, u32>, kind: u8| kinds.get(&kind).copied().unwrap_or(0);
    if !allow_empty && !tally.values().any(|k| count(k, 0x01) > 0) {
        return false;
    }
    let closed = |counter: u8| match tally.get(&counter) {
        None => false,
        Some(k) => count(k, 0x03) > 0 || (count(k, 0x04) > 0 && count(k, 0x01) == 0),
    };
    required.iter().all(|&c| closed(c)) && tally.keys().all(|&c| closed(c))
}

/// `1a <total> 00 00 00 <sub> <ascii>` at `i` → (value, end offset).
fn path_field(data: &[u8], i: usize, sub: u8, prefix: &str) -> Option<(String, usize)> {
    if i + 6 > data.len() || data[i] != 0x1A || data[i + 2..i + 5] != [0, 0, 0] || data[i + 5] != sub {
        return None;
    }
    let size = data[i + 1] as isize - 6;
    if size < prefix.len() as isize || i + 6 + size as usize > data.len() {
        return None;
    }
    let raw = &data[i + 6..i + 6 + size as usize];
    if !raw.iter().all(|&b| (0x20..=0x7E).contains(&b)) {
        return None;
    }
    let value = String::from_utf8(raw.to_vec()).ok()?;
    value.starts_with(prefix).then_some((value, i + 6 + size as usize))
}

/// (position, end, path) for every media path field.
fn media_fields(data: &[u8]) -> Vec<(usize, usize, String)> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < data.len() {
        match path_field(data, i, 1, "DCIM/") {
            Some((path, end)) => {
                found.push((i, end, path));
                i = end;
            }
            None => i += 1,
        }
    }
    found
}

pub fn count_paths(data: &[u8]) -> usize {
    media_fields(data).into_iter().map(|(_, _, p)| p).collect::<HashSet<_>>().len()
}

fn extension(data: &[u8], base: &str, lo: usize, hi: usize) -> (String, Option<String>) {
    let (mut ext, mut proxy) = (String::new(), None);
    let base = base.as_bytes();
    let stop = lo.max(hi.saturating_sub(2));
    for n in lo..stop {
        if data[n] != 0x0D {
            continue;
        }
        let size = data[n + 1] as usize;
        if size <= base.len() || n + 2 + size > data.len() {
            continue;
        }
        let value = &data[n + 2..n + 2 + size];
        if value.len() > base.len() + 1 && value.starts_with(base) && value[base.len()] == b'.' {
            // latin-1, upper-cased; only ASCII can match the extension lists
            let candidate: String = value[base.len() + 1..].iter().map(|&b| (b as char).to_ascii_uppercase()).collect();
            if VIDEO_EXTS.contains(&candidate.as_str()) || PHOTO_EXTS.contains(&candidate.as_str()) {
                ext = candidate;
            } else if PROXY_EXTS.contains(&candidate.as_str()) {
                proxy = Some(candidate);
            }
        }
    }
    (ext, proxy)
}

/// Offset of the record head: 8 bytes before its `[03|00] [ff|fe] 19 06` marker.
/// The scan stops at the record's own media path, never past it: running into
/// the next record would hand this file a neighbour's handle.
fn record_head(data: &[u8], lo: usize, self_pos: usize) -> Option<usize> {
    let mut m = lo.max(8);
    while (m as isize) < self_pos as isize - 4 {
        if is_marker(data, m) {
            return Some(m - 8);
        }
        m += 1;
    }
    None
}

/// A still's byte size: u32 14 bytes before its `19 06` tag.
fn photo_size(data: &[u8], lo: usize, self_pos: usize, tagged: bool) -> u64 {
    if tagged {
        return u32_at(data, self_pos - 21) as u64;
    }
    let mut q = lo as isize;
    while q < self_pos as isize - 3 {
        let at = q as usize;
        if matches!(data[at], 0xFF | 0xFE) && data[at + 1] == 0x19 && data[at + 2] == 0x06 && at + 1 >= 14 {
            return u32_at(data, at + 1 - 14) as u64;
        }
        q += 1;
    }
    0
}

/// Every media record in a reassembled manifest, de-duplicated by path.
pub fn decode(manifest: &[u8]) -> Vec<MediaFile> {
    let fields = media_fields(manifest);
    let mut seen: HashSet<&str> = HashSet::new();
    let mut files = Vec::new();
    for (k, (pos, _end, path)) in fields.iter().enumerate() {
        if !seen.insert(path.as_str()) {
            continue;
        }
        let pos = *pos;
        let lo = if k > 0 { fields[k - 1].1 } else { 0 };
        let hi = fields.get(k + 1).map_or(manifest.len(), |f| f.0);
        let base = path.rsplit('/').next().unwrap_or(path);
        let (ext, proxy) = extension(manifest, base, lo, hi);
        let head = record_head(manifest, lo, pos);
        // The `19 06` tag sits at a fixed spot 7 bytes before the path field on
        // every body, including stills whose guard byte the head scan rejects.
        let tagged = pos >= 21 && manifest[pos - 7..pos - 5] == [0x19, 0x06];
        let mut handle = head.map_or(0, |h| u32_at(manifest, h));
        if handle == 0 && tagged {
            handle = u32_at(manifest, pos - 17);
        }
        let is_video = VIDEO_EXTS.contains(&ext.as_str());
        let size = if is_video {
            head.filter(|&h| h >= 4).map_or(0, |h| u32_at(manifest, h - 4) as u64)
        } else {
            photo_size(manifest, lo, pos, tagged)
        };
        let (mut resolution, mut fps) = (None, None);
        if let (true, Some(h)) = (is_video, head) {
            if h + 7 < manifest.len() {
                resolution = resolution_for(manifest[h + 7]).map(str::to_string);
            }
            fps = fps_between(manifest, h, next_head(manifest, h, hi));
        }
        files.push(MediaFile { path: path.clone(), ext, handle, size, storage: None, proxy_ext: proxy, resolution, fps, created: None });
    }
    files
}

/// Split one collected blob into per-store answers and decode each.
///
/// Files from the SD query get `storage=0` and from the internal query
/// `storage=1`, the mount the HTTP API wants. When the camera does not echo
/// the counter (or answers both queries with one list), the stores cannot be
/// told apart, so the merged list comes back with `storage=None` for the
/// caller to probe.
pub fn collect(raw: &[u8]) -> (Vec<MediaFile>, HashMap<u8, Slice>) {
    let tally = chunk_tally(raw);
    let mut slices = HashMap::new();
    for (counter, store) in [(SD_QUERY_CTR, SD_STORE), (INTERNAL_QUERY_CTR, INTERNAL_STORE)] {
        let data = reassemble(raw, Some(counter));
        let mut files = if data.is_empty() { Vec::new() } else { decode(&data) };
        for f in &mut files {
            f.storage = Some(store);
        }
        let ended = tally.get(&counter).and_then(|k| k.get(&0x03)).copied().unwrap_or(0) > 0;
        slices.insert(store, Slice { files, ended });
    }
    let (sd, internal) = (&slices[&SD_STORE].files, &slices[&INTERNAL_STORE].files);
    let paths = |v: &Vec<MediaFile>| v.iter().map(|f| f.path.clone()).collect::<HashSet<_>>();
    let same = !sd.is_empty() && !internal.is_empty() && paths(sd) == paths(internal);
    if (sd.is_empty() && internal.is_empty()) || same {
        return (decode(&reassemble(raw, None)), slices);
    }
    // internal first; it is the larger store on every body seen
    let mut merged: Vec<MediaFile> = Vec::new();
    let mut seen = HashSet::new();
    for f in internal.iter().chain(sd.iter()) {
        if seen.insert(f.path.clone()) {
            merged.push(f.clone());
        }
    }
    (merged, slices)
}

/// The cursor for the next older page of one store: its smallest handle under `below`.
pub fn oldest_handle(files: &[MediaFile], store: u8, below: u32) -> Option<u32> {
    files.iter().filter(|f| f.storage == Some(store) && f.handle > 0 && f.handle < below).map(|f| f.handle).min()
}


/// A listing in the golden-file layout `tests/golden.rs` reads
/// (`name|ext|handle|handle|size|resolution|fps`), for a newly recorded
/// capture. It is only what this decoder read: a person checks it against the
/// copied files before it becomes a `.golden.txt`.
pub fn draft_listing(files: &[MediaFile]) -> String {
    files
        .iter()
        .map(|f| {
            let fps = f.fps.map(|v| format!("{v}fps")).unwrap_or_default();
            format!("{}|{}|{:x}|{:x}|{}|{}|{}\n", f.name(), f.ext, f.handle, f.handle, f.size, f.resolution.clone().unwrap_or_default(), fps)
        })
        .collect()
}


/// `YYYY-MM-DD` for seconds since 1970 (UTC; a GoPro writes its local clock
/// into this field, so that is the day shown on the camera). Howard Hinnant's
/// days-to-civil algorithm, so no date library is needed.
fn civil_date(secs: i64) -> String {
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_without_a_date_in_its_name_uses_the_recorded_time() {
        let mut gopro = MediaFile { path: "100GOPRO/GX010042.MP4".into(), ext: "MP4".into(), ..Default::default() };
        assert_eq!(gopro.shoot_date(), None);
        gopro.created = Some(1_700_000_000); // 2023-11-14 22:13:20 UTC
        assert_eq!(gopro.shoot_date().as_deref(), Some("2023-11-14"));
        assert_eq!(civil_date(0), "1970-01-01");
        assert_eq!(civil_date(951_782_400), "2000-02-29", "a leap day");
        // A date in the name still wins.
        let dji = MediaFile { path: "DCIM/DJI_001/DJI_20260714225011_0078_D".into(), ext: "MP4".into(), created: Some(1_700_000_000), ..Default::default() };
        assert_eq!(dji.shoot_date().as_deref(), Some("2026-07-14"));
    }

    fn file(resolution: Option<&str>, fps: Option<u32>, ext: &str) -> MediaFile {
        MediaFile { path: "DCIM/DJI_001/DJI_X".into(), ext: ext.into(), resolution: resolution.map(Into::into), fps, ..Default::default() }
    }

    #[test]
    fn resolution_labels() {
        for (res, label) in [
            (Some("3840x2160"), Some("4K")), (Some("3840x2880"), Some("4K")), (Some("2688x1512"), Some("2.7K")),
            (Some("1920x1080"), Some("1080p")), (Some("1080x1920"), Some("1080p")), (Some("3072x3072"), Some("3K")),
            (None, None),
        ] {
            assert_eq!(resolution_label(res).as_deref(), label, "{res:?}");
        }
    }

    #[test]
    fn quality_category() {
        for (res, fps, ext, expected) in [
            (Some("3840x2160"), Some(60), "MP4", "4K 60fps Landscape"),
            (Some("1080x1920"), Some(30), "MP4", "1080p 30fps Portrait"),
            (Some("1920x1080"), Some(30), "MP4", "1080p 30fps Landscape"),
            (Some("2160x2160"), Some(30), "MP4", "2160p 30fps Square"),
            (Some("1920x1080"), Some(120), "MP4", "Slow motion 1080p 120fps Landscape"),
            (Some("3840x2160"), Some(120), "MP4", "Slow motion 4K 120fps Landscape"),
            (Some("1080x1920"), Some(240), "MP4", "Slow motion 1080p 240fps Portrait"),
            (Some("3840x2160"), Some(100), "MP4", "Slow motion 4K 100fps Landscape"),
            (Some("3840x2160"), Some(60), "MOV", "4K 60fps Landscape"),
            (None, None, "MP4", "Video"),
            (None, None, "JPG", "Photos"),
            (None, None, "", "Other"),
        ] {
            assert_eq!(file(res, fps, ext).category(), expected);
        }
    }

    #[test]
    fn shoot_time_from_the_list_or_the_dji_file_name() {
        let gopro = MediaFile { path: "100GOPRO/GX010042".into(), ext: "MP4".into(), created: Some(1_700_000_000), ..Default::default() };
        assert_eq!(gopro.shoot_time(), Some(1_700_000_000));
        let dji = MediaFile { path: "DCIM/DJI_001/DJI_20260714225011_0078_D".into(), ext: "MP4".into(), ..Default::default() };
        let back = chrono::DateTime::from_timestamp(dji.shoot_time().unwrap(), 0).unwrap().with_timezone(&chrono::Local);
        assert_eq!(back.format("%Y-%m-%d %H:%M:%S").to_string(), "2026-07-14 22:50:11");
        let undated = MediaFile { path: "DCIM/100MEDIA/IMG_0042".into(), ext: "JPG".into(), ..Default::default() };
        assert_eq!(undated.shoot_time(), None);
        let not_a_date = MediaFile { path: "DCIM/DJI_001/DJI_20261399999999_0001".into(), ext: "MP4".into(), ..Default::default() };
        assert_eq!(not_a_date.shoot_time(), None);
    }

    #[test]
    fn shoot_date_from_the_filename() {
        let dji = MediaFile { path: "DCIM/DJI_001/DJI_20260714225011_0078_D".into(), ext: "MP4".into(), ..Default::default() };
        assert_eq!(dji.shoot_date().as_deref(), Some("2026-07-14"));
        // A name with no date block sorts without one rather than guessing.
        let plain = MediaFile { path: "DCIM/100MEDIA/CLIP0001".into(), ext: "MP4".into(), ..Default::default() };
        assert_eq!(plain.shoot_date(), None);
        // Digits that are not a real date are refused (month 99).
        let bogus = MediaFile { path: "DCIM/X/CAM_20269901000000_1".into(), ext: "MP4".into(), ..Default::default() };
        assert_eq!(bogus.shoot_date(), None);
    }

    #[test]
    fn url_path_uses_extension_and_storage() {
        let f = MediaFile { path: "DCIM/DJI_001/DJI_20260714225011_0078_D".into(), ext: "MP4".into(), storage: Some(1), ..Default::default() };
        assert_eq!(f.name(), "DJI_20260714225011_0078_D.MP4");
        assert_eq!(f.url_path(None), "/v2?storage=1&path=DCIM/DJI_001/DJI_20260714225011_0078_D.MP4");
    }

    #[test]
    fn short_tail_reads_like_python() {
        assert_eq!(u32_at(&[0x01, 0x02], 0), 0x0201);
        assert_eq!(u32_at(&[0x01], 5), 0);
    }
}
