//! Where a copied file lands and what is remembered about it: safe names,
//! never-overwrite paths, the `.osmorelay-copied.json` ledger, quality/date
//! folders, the second copy, and the card-cleanup rule.

use super::*;

/// Hashes of a copy that was checked end to end: the stream from the camera
/// and the file on disk matched under BLAKE3, and `sha256` is the stream's
/// SHA-256 for cloud backup.
pub(super) struct Digests {
    pub sha256: String,
    pub blake3: String,
}

/// Whether a finished file may be deleted from the camera card. Only when the
/// person turned cleanup on **and** the saved file was proved identical to
/// what the camera sent (a whole-file BLAKE3, read back from disk). With
/// verification off, or a resumed copy that could not be hashed whole, the
/// card keeps the file: an unverified copy is never the only copy.
pub fn may_remove_from_card(cleanup_on: bool, whole_file_digest: Option<&str>) -> bool {
    cleanup_on && whole_file_digest.is_some()
}

pub fn safe_name(name: &str) -> String {
    let base = name.rsplit('/').next().unwrap_or(name);
    let base = base.rsplit('\\').next().unwrap_or(base);
    let mut cleaned: String = base
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' })
        .take(200)
        .collect();
    if cleaned.trim_matches('.').is_empty() {
        let digest = sha1_smol::Sha1::from(name.as_bytes()).digest().to_string();
        cleaned = format!("camera-file-{}", &digest[..10]);
    }
    let stripped = cleaned.trim_start_matches('.');
    if stripped.is_empty() { cleaned } else { stripped.to_string() }
}

pub(super) fn unique(path: &Path) -> Result<PathBuf, String> {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let suffix = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (1..10_000)
        .map(|n| path.with_file_name(format!("{stem}-{n}{suffix}")))
        .find(|p| !p.exists())
        .ok_or_else(|| format!("Could not find a free name for {} after 9 999 attempts — clear old files and try again", path.display()))
}

pub(super) fn part_path(final_path: &Path) -> PathBuf {
    let mut name = final_path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    final_path.with_file_name(name)
}

impl Offload {
    pub(super) fn ledger_key(&self, media: &MediaFile) -> String {
        format!("{}|{}", self.inner.model.name, media.remote_path())
    }

    /// One line for the connection log saying where the copy's time went.
    /// Logged whether the copy finished, failed or was cancelled.
    pub(super) fn log_timing(&self) {
        let t = self.inner.timing.lock().unwrap();
        let Some(started) = t.copy_started else { return };
        let wall = started.elapsed().as_secs_f64();
        let between = (wall - t.file_secs - t.ledger_secs).max(0.0);
        let line = format!(
            "timing: {} files, {} in {} · copying {} ({:.1} MB/s) · ledger {} in {} writes · between files {}",
            t.files,
            size(t.bytes),
            took(wall),
            took(t.file_secs),
            if t.file_secs > 0.0 { mb(t.bytes) / t.file_secs } else { 0.0 },
            took(t.ledger_secs),
            t.ledger_writes,
            took(between),
        );
        drop(t);
        self.log(&line);
    }

    fn load_ledger(&self) -> serde_json::Map<String, Value> {
        fs::read_to_string(self.inner.env.destination.join(LEDGER))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| match v {
                Value::Object(map) => Some(map),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// The ledger as this job knows it: read from disk the first time, then
    /// kept in memory with this job's own entries added.
    pub(super) fn read_ledger(&self) -> serde_json::Map<String, Value> {
        let mut cache = self.inner.ledger.lock().unwrap();
        cache.map.get_or_insert_with(|| self.load_ledger()).clone()
    }

    /// Write the in-memory ledger to disk, replacing the file atomically.
    fn save_ledger(&self, cache: &mut LedgerCache) {
        let Some(map) = cache.map.as_ref() else { return };
        let started = Instant::now();
        let path = self.inner.env.destination.join(LEDGER);
        let tmp = path.with_extension("tmp");
        // Compact: the ledger is read by programs, and pretty-printing a big
        // one roughly doubles its size for no reader's benefit.
        if fs::write(&tmp, serde_json::to_string(map).unwrap_or_default()).is_ok() && fs::rename(&tmp, &path).is_ok() {
            cache.unsaved = 0;
        }
        cache.saved_at = Some(Instant::now());
        let mut t = self.inner.timing.lock().unwrap();
        t.ledger_writes += 1;
        t.ledger_secs += started.elapsed().as_secs_f64();
    }

    /// Write anything not yet on disk. Called once when the job ends, on
    /// every path: finished, cancelled or failed.
    pub(super) fn flush_ledger(&self) {
        let mut cache = self.inner.ledger.lock().unwrap();
        if cache.unsaved > 0 {
            self.save_ledger(&mut cache);
        }
    }

    /// BLAKE3 of a file on disk, streamed so a 4 GB clip costs one buffer.
    /// Returns None if the file cannot be read; the copy still counts as done
    /// (the size check already passed), it is just not marked verified.
    pub(super) fn blake3_of(path: &Path) -> Option<String> {
        let mut file = fs::File::open(path).ok()?;
        let mut hasher = blake3::Hasher::new();
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = std::io::Read::read(&mut file, &mut buf).ok()?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Some(hasher.finalize().to_hex().to_string())
    }

    /// Delete one file from the camera card. Only ever called from the
    /// success path, behind `env.cleanup_after_copy`, after the copy is
    /// complete (and verified when verification is on). A failure here is
    /// logged and ignored: the copy on disk is what matters.
    pub(super) fn cleanup_on_camera(&self, media: &MediaFile) {
        let ok = self.with_source(|s| s.delete(media)).unwrap_or(false);
        if ok {
            self.log(&format!("removed {} from the camera card", media.name()));
        } else {
            self.log(&format!("could not remove {} from the camera card (kept)", media.name()));
        }
    }

    /// Ledger entries: `{"local", "bytes", "sha256"?, "blake3"?}`. Entries
    /// written before BLAKE3 have only `sha256`; both are read the same way.
    /// `blake3` marks an entry whose copy was checked with BLAKE3, and
    /// `sha256` stays because cloud backup keys its uploads on it.
    pub(super) fn remember(&self, media: &MediaFile, local: &Path, size: u64, checksum: Option<&Digests>) {
        let mut entry = json!({"local": local.to_string_lossy(), "bytes": size});
        if let Some(d) = checksum {
            entry["sha256"] = json!(d.sha256);
            entry["blake3"] = json!(d.blake3);
        }
        let key = self.ledger_key(media);
        let mut cache = self.inner.ledger.lock().unwrap();
        cache.map.get_or_insert_with(|| self.load_ledger()).insert(key, entry);
        cache.unsaved += 1;
        let due = cache.unsaved >= LEDGER_EVERY_FILES || cache.saved_at.is_none_or(|t| t.elapsed() >= LEDGER_EVERY);
        if due {
            self.save_ledger(&mut cache);
        }
    }

    pub(super) fn folder_for(&self, media: &MediaFile) -> PathBuf {
        let dest = &self.inner.env.destination;
        // Built from fixed labels, not camera text, so spaces stay readable.
        let clean = |s: String| -> String {
            let swapped: String = s.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '\0') { '-' } else { c }).collect();
            swapped.trim_matches(|c| c == ' ' || c == '.').to_string()
        };
        // A file whose name carries no date falls back to the quality folder
        // (or the destination root) rather than inventing a date.
        match self.inner.env.sort_mode {
            SortMode::Flat => dest.clone(),
            SortMode::ByQuality => dest.join(clean(media.category())),
            SortMode::ByDate => match media.shoot_date() {
                Some(date) => dest.join(clean(date)),
                None => dest.clone(),
            },
            SortMode::ByDateAndQuality => match media.shoot_date() {
                Some(date) => dest.join(clean(date)).join(clean(media.category())),
                None => dest.join(clean(media.category())),
            },
        }
    }

    /// Save a second copy of a finished file in the mirror folder, at the same
    /// place relative to the destination. Written to `.part` first and renamed,
    /// so a pulled drive never leaves a file that looks whole.
    pub(super) fn mirror_one(&self, saved: &Path) -> Option<PathBuf> {
        let Some(root) = &self.inner.env.mirror else { return None };
        // An unplugged drive leaves its mount point behind (or nothing); never
        // create the root, or the "backup" would land on the internal disk.
        if !root.is_dir() {
            self.log(&format!("second copy skipped: {} isn't connected", root.display()));
            return None;
        }
        let relative = saved.strip_prefix(&self.inner.env.destination).unwrap_or_else(|_| Path::new(saved.file_name().unwrap_or_default()));
        let mut target = root.join(relative);
        let result = (|| -> std::io::Result<PathBuf> {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            if target.exists() {
                target = unique(&target).map_err(std::io::Error::other)?; // never overwrite what is already on the drive
            }
            let part = part_path(&target);
            // On one APFS, Btrfs or ReFS drive this shares the saved file's
            // blocks (near instant, no extra space until either changes);
            // anywhere else it is a normal copy.
            reflink_copy::reflink_or_copy(saved, &part)?;
            // Same shoot time as the saved file (a plain copy gets "now").
            if let Ok(meta) = fs::metadata(saved) {
                let _ = filetime::set_file_mtime(&part, filetime::FileTime::from_last_modification_time(&meta));
            }
            fs::rename(&part, &target)?;
            Ok(target.clone())
        })();
        match result {
            Ok(path) => {
                self.log(&format!("second copy saved to {}", path.display()));
                Some(path)
            }
            Err(e) => {
                let _ = fs::remove_file(part_path(&target));
                self.log(&format!("second copy of {} failed: {e}", saved.display()));
                None
            }
        }
    }

    /// With "check copies" on, read back every second copy made in this job
    /// and compare it with the saved file, several clips at once (rayon), so
    /// a drive that wrote bad blocks is caught while the card still has the
    /// clip. A copy that doesn't match is kept on the drive (never deleted)
    /// and counted as not copied, so the next connect can try again.
    pub(super) fn check_mirrors(&self, handled: &[usize]) {
        if !self.inner.env.verify_checksum {
            return;
        }
        let pairs: Vec<(usize, PathBuf, PathBuf)> = {
            let st = self.state();
            handled
                .iter()
                .filter_map(|&i| {
                    let f = &st.files[i];
                    match (f.status == Status::Done, f.mirrored, &f.local, &f.mirror_local) {
                        (true, Some(true), Some(local), Some(copy)) => Some((i, PathBuf::from(local), copy.clone())),
                        _ => None,
                    }
                })
                .collect()
        };
        if pairs.is_empty() {
            return;
        }
        let started = Instant::now();
        let results: Vec<(usize, PathBuf, bool)> = {
            use rayon::prelude::*;
            pairs.into_par_iter().map(|(i, saved, copy)| {
                let same = same_bytes(&saved, &copy);
                (i, copy, same)
            }).collect()
        };
        let bad: Vec<&(usize, PathBuf, bool)> = results.iter().filter(|r| !r.2).collect();
        for (i, copy, _) in &bad {
            self.state().files[*i].mirrored = Some(false);
            self.log(&format!("second copy {} doesn't match the saved file; kept it, connect again to copy it once more", copy.display()));
        }
        self.log(&format!(
            "second copies checked: {} of {} match ({:.2}s)",
            results.len() - bad.len(),
            results.len(),
            started.elapsed().as_secs_f64()
        ));
    }
}

/// Whether two files hold the same bytes (BLAKE3 of each, streamed). A file
/// that can't be read counts as different.
pub(super) fn same_bytes(a: &Path, b: &Path) -> bool {
    match (Offload::blake3_of(a), Offload::blake3_of(b)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_bytes_tells_a_good_second_copy_from_a_bad_one() {
        let dir = std::env::temp_dir().join(format!("offload-same-bytes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b, c) = (dir.join("a.mp4"), dir.join("b.mp4"), dir.join("c.mp4"));
        std::fs::write(&a, vec![7u8; 300_000]).unwrap();
        std::fs::write(&b, vec![7u8; 300_000]).unwrap();
        let mut flipped = vec![7u8; 300_000];
        flipped[150_000] = 8;
        std::fs::write(&c, flipped).unwrap();
        assert!(same_bytes(&a, &b));
        assert!(!same_bytes(&a, &c));
        assert!(!same_bytes(&a, &dir.join("missing.mp4")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
