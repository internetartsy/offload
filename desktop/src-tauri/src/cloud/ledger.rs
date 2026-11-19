//! What has already gone to the cloud, so each file is saved to a destination
//! once only. Files are identified by content (SHA-256), not by name, so the
//! same clip under another name or folder is not sent again either.
//!
//! `<data>/cloud-ledger.json`, kept in memory after the first read:
//!   hashes:  local path -> {size, modified, sha256}   (each file hashed once)
//!   uploads: destination id -> sha256 -> {remote, size, at}

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::config::write_atomically;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Hash {
    size: u64,
    modified: u64,
    sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Upload {
    pub remote: String,
    pub size: u64,
    pub at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Data {
    #[serde(default)]
    hashes: HashMap<String, Hash>,
    #[serde(default)]
    uploads: HashMap<String, HashMap<String, Upload>>,
}

/// One ledger file, read from disk once and then kept in memory.
pub struct Ledger {
    file: PathBuf,
}

static MEMORY: LazyLock<Mutex<HashMap<PathBuf, Data>>> = LazyLock::new(Default::default);

impl Ledger {
    pub fn open(data_dir: &Path) -> Self {
        Self { file: data_dir.join("cloud-ledger.json") }
    }

    fn with<T>(&self, f: impl FnOnce(&mut Data) -> T) -> T {
        let mut memory = MEMORY.lock().unwrap_or_else(|e| e.into_inner());
        let data = memory
            .entry(self.file.clone())
            .or_insert_with(|| std::fs::read(&self.file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
        f(data)
    }

    fn persist(&self) {
        let bytes = self.with(|d| serde_json::to_vec_pretty(d).unwrap_or_default());
        let _ = write_atomically(&self.file, &bytes);
    }

    /// The file's SHA-256: `known` (from the copy's own verification) when
    /// given, else the cached one while size and time are unchanged, else
    /// read the file once and remember it.
    pub fn fingerprint(&self, local: &Path, known: Option<&str>) -> Result<String, String> {
        let meta = std::fs::metadata(local).map_err(|e| format!("Couldn't read {}: {e}", local.display()))?;
        let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        let key = local.to_string_lossy().into_owned();
        let stamp = |sha256: String| Hash { size: meta.len(), modified, sha256 };
        if let Some(sum) = known.filter(|s| s.len() == 64) {
            self.with(|d| d.hashes.insert(key, stamp(sum.to_string())));
            self.persist();
            return Ok(sum.to_string());
        }
        if let Some(hit) = self.with(|d| d.hashes.get(&key).filter(|h| h.size == meta.len() && h.modified == modified).map(|h| h.sha256.clone())) {
            return Ok(hit);
        }
        let sum = sha256_file(local)?;
        self.with(|d| d.hashes.insert(key, stamp(sum.clone())));
        self.persist();
        Ok(sum)
    }

    /// Where this content already is at this destination, if anywhere.
    pub fn uploaded(&self, destination: &str, sha256: &str) -> Option<Upload> {
        self.with(|d| d.uploads.get(destination).and_then(|u| u.get(sha256)).cloned())
    }

    /// Fast check if content hash is already verified in the cloud destination.
    pub fn is_uploaded(&self, destination: &str, sha256: &str) -> bool {
        self.uploaded(destination, sha256).is_some()
    }

    /// Return count of (already_uploaded, pending) for a slice of content hashes.
    pub fn batch_status(&self, destination: &str, hashes: &[String]) -> (usize, usize) {
        let mut uploaded = 0;
        let mut pending = 0;
        for h in hashes {
            if self.is_uploaded(destination, h) {
                uploaded += 1;
            } else {
                pending += 1;
            }
        }
        (uploaded, pending)
    }

    /// Record a verified upload (the cloud reported the same size back).
    pub fn record(&self, destination: &str, sha256: &str, remote: &str, size: u64) {
        let at = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        self.with(|d| d.uploads.entry(destination.into()).or_default().insert(sha256.into(), Upload { remote: remote.into(), size, at }));
        self.persist();
    }

    /// Forget a destination's uploads (when the destination is removed).
    pub fn forget(&self, destination: &str) {
        self.with(|d| d.uploads.remove(destination));
        self.persist();
    }
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("offload-cloud-ledger-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn content_is_hashed_once_and_recorded_per_destination() {
        let dir = workspace("once");
        let clip = dir.join("a.mp4");
        std::fs::write(&clip, b"same bytes").unwrap();
        let ledger = Ledger::open(&dir);
        let sum = ledger.fingerprint(&clip, None).unwrap();
        assert_eq!(sum, "58100dc8fc06562ce3e578231dc948e083520ee49c4b4ee5a5a28bb4b4003feb");
        assert!(ledger.uploaded("nas", &sum).is_none());
        ledger.record("nas", &sum, "2026-10-12/a.mp4", 10);
        assert_eq!(ledger.uploaded("nas", &sum).unwrap().remote, "2026-10-12/a.mp4");
        assert!(ledger.uploaded("r2", &sum).is_none(), "another destination still needs its copy");

        // The same content under another name is already there.
        let copy = dir.join("renamed.mp4");
        std::fs::write(&copy, b"same bytes").unwrap();
        assert_eq!(ledger.fingerprint(&copy, None).unwrap(), sum);

        // It survives a restart (read back from disk).
        MEMORY.lock().unwrap().clear();
        assert!(Ledger::open(&dir).uploaded("nas", &sum).is_some());
    }

    #[test]
    fn a_known_digest_is_used_and_a_changed_file_is_hashed_again() {
        let dir = workspace("known");
        let clip = dir.join("b.mp4");
        std::fs::write(&clip, b"first").unwrap();
        let ledger = Ledger::open(&dir);
        let given = "ab".repeat(32);
        assert_eq!(ledger.fingerprint(&clip, Some(&given)).unwrap(), given);
        std::fs::write(&clip, b"second, longer").unwrap(); // size changes
        assert_eq!(ledger.fingerprint(&clip, None).unwrap(), sha256_file(&clip).unwrap());
        ledger.record("nas", &given, "b.mp4", 5);
        assert!(ledger.is_uploaded("nas", &given));
        let (uploaded, pending) = ledger.batch_status("nas", &[given.clone(), "unknown".into()]);
        assert_eq!((uploaded, pending), (1, 1));
        ledger.forget("nas");
        assert!(ledger.uploaded("nas", &given).is_none());
        assert!(!ledger.is_uploaded("nas", &given));
    }
}
