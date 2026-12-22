//! Stage 3, the fast path: fetch one big file as a few byte ranges at once.
//!
//! Only for a fresh file (nothing saved yet) of a known size, and only while
//! the camera honours ranges. The first piece is written straight into the
//! `.part` file from byte 0; the others go to their own `.part.N` files and are
//! appended in order once all of them arrive. So whatever happens, the `.part`
//! file is always a clean prefix of the clip, and the one-stream path resumes
//! it exactly as before. With copy checks on, each piece is hashed as it
//! arrives and compared with the same bytes read back from disk, and the
//! whole-file digests come from that read-back.

use std::io::Read;
use std::sync::atomic::AtomicU64;

use super::store::Digests;
use super::*;

/// How a file may be split. `pieces: 1` turns the fast path off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parallel {
    pub pieces: u8,
    /// Smaller files go as one stream: the extra connections cost more than
    /// they could save.
    pub min_size: u64,
}

impl Parallel {
    pub const OFF: Self = Self { pieces: 1, min_size: u64::MAX };
}

impl Default for Parallel {
    fn default() -> Self {
        Self { pieces: 3, min_size: 64 << 20 }
    }
}

/// What a try in pieces came to.
pub(super) enum Outcome {
    Done(u64, Option<Digests>),
    /// Carry on with one stream; the `.part` file holds whatever came in order.
    OneStream,
    Stopped,
    Cancelled,
}

enum PieceError {
    /// The camera answered with the whole file, or the wrong length.
    NoRanges,
    Failed(String),
    Halted,
}

/// The byte ranges, inclusive at both ends, for `pieces` near-equal pieces.
pub(super) fn bounds(size: u64, pieces: u64) -> Vec<(u64, u64)> {
    (0..pieces).map(|k| (size * k / pieces, size * (k + 1) / pieces - 1)).collect()
}

pub(super) fn piece_path(part: &Path, k: usize) -> PathBuf {
    let mut name = part.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{k}"));
    part.with_file_name(name)
}

/// Fetch one range into `into`, counting bytes into `got`.
#[allow(clippy::too_many_arguments)]
fn fetch(host: &str, port: u16, path: &str, (first, last): (u64, u64), into: &Path, got: &AtomicU64, halt: &AtomicBool, hold: &AtomicBool, verify: bool) -> Result<Option<blake3::Hash>, PieceError> {
    let want = last - first + 1;
    let mut resp = http::get_piece(host, port, path, first, last).map_err(|e| PieceError::Failed(e.to_string()))?;
    if resp.status == 200 || (resp.status == 206 && resp.content_length.is_some_and(|n| n != want)) {
        return Err(PieceError::NoRanges);
    }
    if resp.status != 206 {
        return Err(PieceError::Failed(format!("HTTP {}", resp.status)));
    }
    let mut out = OpenOptions::new().create(true).write(true).truncate(true).open(into).map_err(|e| PieceError::Failed(e.to_string()))?;
    let mut hasher = verify.then(blake3::Hasher::new);
    let mut buf = vec![0u8; 256 * 1024];
    let mut received = 0u64;
    while received < want {
        while hold.load(Ordering::Relaxed) && !halt.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(100));
        }
        if halt.load(Ordering::Relaxed) {
            return Err(PieceError::Halted);
        }
        let room = (want - received).min(buf.len() as u64) as usize;
        let n = resp.read_chunk(&mut buf[..room]).map_err(|e| PieceError::Failed(e.to_string()))?;
        if n == 0 {
            return Err(PieceError::Failed(format!("connection ended at {received} of {want} bytes")));
        }
        out.write_all(&buf[..n]).map_err(|e| PieceError::Failed(e.to_string()))?;
        if let Some(h) = hasher.as_mut() {
            h.update(&buf[..n]);
        }
        received += n as u64;
        got.store(received, Ordering::Relaxed);
    }
    out.flush().map_err(|e| PieceError::Failed(e.to_string()))?;
    Ok(hasher.map(|h| h.finalize()))
}

/// Read the assembled file once: each range's BLAKE3 (to compare with what
/// arrived), and the whole file's BLAKE3 and SHA-256 (for the ledger and the
/// cloud backup).
fn read_back(part: &Path, ranges: &[(u64, u64)]) -> Option<(Vec<blake3::Hash>, Digests)> {
    use sha2::Digest;
    let mut file = fs::File::open(part).ok()?;
    let (mut whole, mut sha) = (blake3::Hasher::new(), sha2::Sha256::new());
    let mut per_range = Vec::with_capacity(ranges.len());
    let mut buf = vec![0u8; 1 << 20];
    for &(first, last) in ranges {
        let mut left = last - first + 1;
        let mut piece = blake3::Hasher::new();
        while left > 0 {
            let n = file.read(&mut buf[..left.min(1 << 20) as usize]).ok()?;
            if n == 0 {
                return None;
            }
            piece.update(&buf[..n]);
            whole.update(&buf[..n]);
            sha.update(&buf[..n]);
            left -= n as u64;
        }
        per_range.push(piece.finalize());
    }
    Some((per_range, Digests { sha256: format!("{:x}", sha.finalize()), blake3: whole.finalize().to_hex().to_string() }))
}

impl Offload {
    /// How many pieces to fetch `media` in, or None for one stream.
    pub(super) fn pieces_for(&self, media: &MediaFile, part: &Path) -> Option<u64> {
        let parallel = self.inner.env.parallel;
        let fresh = !part.exists();
        (parallel.pieces > 1 && fresh && media.size > 0 && media.size >= parallel.min_size && !self.inner.no_ranges.load(Ordering::Relaxed)).then_some(u64::from(parallel.pieces))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn copy_in_pieces(&self, index: usize, media: &MediaFile, host: &str, port: u16, path: &str, part: &Path, pieces: u64) -> Outcome {
        // The server's own size, not the listing's: the pieces must add up to
        // exactly what it will send. Anything unclear goes as one stream, which
        // also handles a file that lives on the other card.
        let size = match http::head_size(host, port, path) {
            Ok((200, Some(n))) if n > 0 && n >= self.inner.env.parallel.min_size => n,
            _ => return Outcome::OneStream,
        };
        self.state().files[index].media.size = size;
        let ranges = bounds(size, pieces);
        let files: Vec<PathBuf> = (0..ranges.len()).map(|k| if k == 0 { part.to_path_buf() } else { piece_path(part, k) }).collect();
        let tidy = || {
            for f in &files[1..] {
                let _ = fs::remove_file(f);
            }
        };
        tidy(); // anything left by a crash
        let verify = self.inner.env.verify_checksum;
        let got: Vec<AtomicU64> = ranges.iter().map(|_| AtomicU64::new(0)).collect();
        let (halt, hold) = (AtomicBool::new(false), AtomicBool::new(false));
        self.log(&format!("{}: fetching in {pieces} pieces at once", media.name()));
        let results: Vec<Result<Option<blake3::Hash>, PieceError>> = std::thread::scope(|s| {
            let handles: Vec<_> = ranges
                .iter()
                .zip(&files)
                .zip(&got)
                .map(|((&range, file), got)| {
                    let (halt, hold) = (&halt, &hold);
                    s.spawn(move || fetch(host, port, path, range, file, got, halt, hold, verify))
                })
                .collect();
            while !handles.iter().all(|h| h.is_finished()) {
                if self.check().is_err() || self.file_stopped(index) {
                    halt.store(true, Ordering::Relaxed);
                }
                hold.store(self.state().paused, Ordering::Relaxed);
                let received: u64 = got.iter().map(|g| g.load(Ordering::Relaxed)).sum();
                self.state().files[index].received = received;
                self.tick_rate();
                std::thread::sleep(Duration::from_millis(100));
            }
            handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(PieceError::Failed("a piece stopped unexpectedly".into())))).collect()
        });
        if self.check().is_err() {
            tidy();
            return Outcome::Cancelled;
        }
        if self.file_stopped(index) {
            tidy();
            return Outcome::Stopped;
        }
        if results.iter().any(|r| matches!(r, Err(PieceError::NoRanges))) {
            self.inner.no_ranges.store(true, Ordering::Relaxed);
            self.log("this camera does not send parts of a file, so every file goes as one stream from now on");
            tidy();
            return Outcome::OneStream;
        }
        let failed = results.iter().find_map(|r| match r {
            Err(PieceError::Failed(m)) => Some(m.clone()),
            Err(PieceError::Halted) => Some("stopped".into()),
            _ => None,
        });
        if let Some(e) = failed {
            self.log(&format!("{}: a piece failed ({e}); carrying on as one stream", media.name()));
            tidy();
            return Outcome::OneStream;
        }
        // Every piece arrived: append the rest to the first, in order.
        let assembled = (|| -> std::io::Result<()> {
            let mut out = OpenOptions::new().append(true).open(part)?;
            for f in &files[1..] {
                std::io::copy(&mut fs::File::open(f)?, &mut out)?;
            }
            out.flush()
        })();
        tidy();
        if let Err(e) = assembled {
            let _ = fs::remove_file(part);
            self.log(&format!("{}: could not join the pieces ({e}); fetching it as one stream", media.name()));
            return Outcome::OneStream;
        }
        if fs::metadata(part).map(|m| m.len()).unwrap_or(0) != size {
            let _ = fs::remove_file(part);
            self.log(&format!("{}: the joined pieces are the wrong size; fetching it as one stream", media.name()));
            return Outcome::OneStream;
        }
        if !verify {
            return Outcome::Done(size, None);
        }
        let arrived: Vec<blake3::Hash> = results.into_iter().filter_map(|r| r.ok().flatten()).collect();
        match read_back(part, &ranges) {
            Some((on_disk, digests)) if on_disk == arrived => Outcome::Done(size, Some(digests)),
            Some(_) => {
                // The saved bytes are not the bytes that arrived: start clean.
                let _ = fs::remove_file(part);
                self.log(&format!("{}: what was saved does not match what the camera sent; fetching it again as one stream", media.name()));
                Outcome::OneStream
            }
            // Unreadable right after writing it: record nothing, claim nothing.
            None => Outcome::Done(size, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_cover_every_byte_once() {
        for (size, n) in [(10, 3), (64 << 20, 3), (7, 7), (1_000_003, 4)] {
            let b = bounds(size, n);
            assert_eq!(b.len() as u64, n);
            assert_eq!(b[0].0, 0);
            assert_eq!(b.last().unwrap().1, size - 1);
            for w in b.windows(2) {
                assert_eq!(w[0].1 + 1, w[1].0, "{size}/{n}: no gap, no overlap");
            }
        }
    }

    #[test]
    fn piece_files_sit_beside_the_part_file() {
        assert_eq!(piece_path(Path::new("/f/DJI_0001.MP4.part"), 2), Path::new("/f/DJI_0001.MP4.part.2"));
    }
}
