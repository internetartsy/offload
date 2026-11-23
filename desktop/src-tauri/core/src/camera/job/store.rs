//! Where a copied file lands and what is remembered about it: safe names,
//! never-overwrite paths, the `.osmorelay-copied.json` ledger, quality/date
//! folders, the second copy, and the card-cleanup rule.

use super::*;

/// Whether a finished file may be deleted from the camera card. Only when the
/// person turned cleanup on **and** the saved file was proved identical to
/// what the camera sent (a whole-file SHA-256, read back from disk). With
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

pub(super) fn unique(path: &Path) -> PathBuf {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let suffix = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (1..10_000).map(|n| path.with_file_name(format!("{stem}-{n}{suffix}"))).find(|p| !p.exists()).unwrap_or_else(|| path.to_path_buf())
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

    pub(super) fn read_ledger(&self) -> serde_json::Map<String, Value> {
        fs::read_to_string(self.inner.env.destination.join(LEDGER))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
    }

    /// SHA-256 of a file on disk, streamed so a 4 GB clip costs one buffer.
    /// Returns None if the file cannot be read; the copy still counts as done
    /// (the size check already passed), it is just not marked verified.
    pub(super) fn sha256_of(path: &Path) -> Option<String> {
        use sha2::{Digest, Sha256};
        let mut file = fs::File::open(path).ok()?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = std::io::Read::read(&mut file, &mut buf).ok()?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Some(format!("{:x}", hasher.finalize()))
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

    pub(super) fn remember(&self, media: &MediaFile, local: &Path, size: u64, checksum: Option<&str>) {
        let mut ledger = self.read_ledger();
        let mut entry = json!({"local": local.to_string_lossy(), "bytes": size});
        if let Some(sum) = checksum {
            entry["sha256"] = json!(sum);
        }
        ledger.insert(self.ledger_key(media), entry);
        let path = self.inner.env.destination.join(LEDGER);
        let tmp = path.with_extension("tmp");
        if fs::write(&tmp, serde_json::to_string_pretty(&Value::Object(ledger)).unwrap_or_default()).is_ok() {
            let _ = fs::rename(&tmp, &path);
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
    pub(super) fn mirror_one(&self, saved: &Path) -> bool {
        let Some(root) = &self.inner.env.mirror else { return false };
        // An unplugged drive leaves its mount point behind (or nothing); never
        // create the root, or the "backup" would land on the internal disk.
        if !root.is_dir() {
            self.log(&format!("second copy skipped: {} isn't connected", root.display()));
            return false;
        }
        let relative = saved.strip_prefix(&self.inner.env.destination).unwrap_or_else(|_| Path::new(saved.file_name().unwrap_or_default()));
        let mut target = root.join(relative);
        let result = (|| -> std::io::Result<PathBuf> {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            if target.exists() {
                target = unique(&target); // never overwrite what is already on the drive
            }
            let part = part_path(&target);
            fs::copy(saved, &part)?;
            fs::rename(&part, &target)?;
            Ok(target.clone())
        })();
        match result {
            Ok(path) => {
                self.log(&format!("second copy saved to {}", path.display()));
                true
            }
            Err(e) => {
                let _ = fs::remove_file(part_path(&target));
                self.log(&format!("second copy of {} failed: {e}", saved.display()));
                false
            }
        }
    }
}
