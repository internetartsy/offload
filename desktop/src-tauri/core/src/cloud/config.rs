//! Where cloud backups go. A destination's settings live in
//! `<data>/cloud-destinations.json`; its secret (WebDAV password, S3 secret
//! key) never does: it goes to the OS keychain through [`Secrets`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Kind {
    /// Nextcloud, ownCloud, a NAS, or any server of your own that speaks WebDAV.
    Webdav { endpoint: String, username: String, #[serde(default)] root: String },
    /// AWS S3 or anything S3-compatible: Cloudflare R2, Backblaze B2, MinIO.
    S3 {
        endpoint: String,
        region: String,
        bucket: String,
        access_key_id: String,
        #[serde(default)]
        root: String,
    },
    /// A folder: a mounted NAS share, an external drive, a synced cloud folder.
    Folder { path: String },
    /// A Google Drive, signed in through the browser. `account` is the
    /// address shown in the window; the refresh token is the keychain secret.
    /// `root` is the folder in My Drive (Offload unless they name another).
    GoogleDrive {
        account: String,
        #[serde(default)]
        root: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Destination {
    pub id: String,
    pub name: String,
    #[serde(flatten)]
    pub kind: Kind,
}

impl Destination {
    pub fn needs_secret(&self) -> bool {
        !matches!(self.kind, Kind::Folder { .. })
    }

    /// One line for the window: "WebDAV · cloud.example.com".
    pub fn label(&self) -> String {
        match &self.kind {
            Kind::Webdav { endpoint, .. } => format!("WebDAV · {}", host(endpoint)),
            Kind::S3 { endpoint, bucket, .. } if endpoint.is_empty() => format!("S3 · {bucket}"),
            Kind::S3 { endpoint, bucket, .. } => format!("S3 · {bucket} on {}", host(endpoint)),
            Kind::Folder { path } => format!("Folder · {path}"),
            Kind::GoogleDrive { account, .. } => format!("Google Drive · {account}"),
        }
    }

    /// Reasons this destination can't be used, in plain words.
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("Give the destination a name.".into());
        }
        let url_ok = |u: &str| u.starts_with("https://") || u.starts_with("http://");
        match &self.kind {
            Kind::Webdav { endpoint, username, .. } => {
                if !url_ok(endpoint) {
                    return Err("The WebDAV address must start with https:// (or http:// on your own network).".into());
                }
                if username.trim().is_empty() {
                    return Err("Enter the WebDAV user name.".into());
                }
            }
            Kind::S3 { endpoint, region, bucket, access_key_id, .. } => {
                if !endpoint.is_empty() && !url_ok(endpoint) {
                    return Err("The S3 endpoint must start with https:// (leave it empty for AWS).".into());
                }
                if bucket.trim().is_empty() || access_key_id.trim().is_empty() || region.trim().is_empty() {
                    return Err("Enter the bucket, region and access key ID.".into());
                }
            }
            Kind::Folder { path } => {
                if !Path::new(path).is_absolute() {
                    return Err("Choose a folder.".into());
                }
            }
            Kind::GoogleDrive { account, .. } => {
                if account.trim().is_empty() {
                    return Err("Sign in to Google first.".into());
                }
            }
        }
        Ok(())
    }
}

fn host(url: &str) -> &str {
    let rest = url.split("://").nth(1).unwrap_or(url);
    rest.split(['/', '?']).next().unwrap_or(rest)
}

/// The saved destinations, as a small JSON file.
pub struct Destinations {
    file: PathBuf,
}

impl Destinations {
    pub fn new(data_dir: &Path) -> Self {
        Self { file: data_dir.join("cloud-destinations.json") }
    }

    pub fn list(&self) -> Vec<Destination> {
        std::fs::read(&self.file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn get(&self, id: &str) -> Option<Destination> {
        self.list().into_iter().find(|d| d.id == id)
    }

    /// Adds or replaces (by id).
    pub fn save(&self, dest: Destination) -> Result<(), String> {
        dest.validate()?;
        let mut all = self.list();
        match all.iter_mut().find(|d| d.id == dest.id) {
            Some(slot) => *slot = dest,
            None => all.push(dest),
        }
        self.write(&all)
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        let all: Vec<Destination> = self.list().into_iter().filter(|d| d.id != id).collect();
        self.write(&all)
    }

    fn write(&self, all: &[Destination]) -> Result<(), String> {
        write_atomically(&self.file, &serde_json::to_vec_pretty(all).map_err(|e| e.to_string())?)
    }
}

/// Write to a temporary file beside `path`, then rename over it, so a crash
/// never leaves half a file.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Where destination secrets are kept.
pub trait Secrets: Send + Sync {
    fn get(&self, id: &str) -> Result<Option<String>, String>;
    fn set(&self, id: &str, secret: &str) -> Result<(), String>;
    fn delete(&self, id: &str) -> Result<(), String>;
}

/// The macOS Keychain, Windows Credential Manager, or the Linux secret service.
pub struct Keychain;

const KEYCHAIN_SERVICE: &str = "app.offload.desktop.cloud";

impl Secrets for Keychain {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        let entry = keyring::Entry::new(KEYCHAIN_SERVICE, id).map_err(|e| e.to_string())?;
        match entry.get_password() {
            Ok(s) => Ok(Some(s)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(format!("Couldn't read the saved password from the keychain: {e}")),
        }
    }

    fn set(&self, id: &str, secret: &str) -> Result<(), String> {
        keyring::Entry::new(KEYCHAIN_SERVICE, id)
            .and_then(|e| e.set_password(secret))
            .map_err(|e| format!("Couldn't save the password in the keychain: {e}"))
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        match keyring::Entry::new(KEYCHAIN_SERVICE, id).and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// For tests: never touches the real keychain.
#[derive(Default)]
pub struct MemorySecrets(Mutex<HashMap<String, String>>);

impl Secrets for MemorySecrets {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(id).cloned())
    }
    fn set(&self, id: &str, secret: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(id.into(), secret.into());
        Ok(())
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn webdav() -> Destination {
        Destination {
            id: "d1".into(),
            name: "Studio NAS".into(),
            kind: Kind::Webdav { endpoint: "https://nas.local:5006/dav".into(), username: "mic".into(), root: "/Offload".into() },
        }
    }

    #[test]
    fn destinations_round_trip_without_secrets() {
        let dir = std::env::temp_dir().join(format!("offload-cloud-dest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Destinations::new(&dir);
        store.save(webdav()).unwrap();
        assert_eq!(store.list(), vec![webdav()]);
        let text = std::fs::read_to_string(dir.join("cloud-destinations.json")).unwrap();
        assert!(!text.contains("password") && text.contains("\"kind\": \"webdav\""));
        store.remove("d1").unwrap();
        assert!(store.list().is_empty());
    }

    #[test]
    fn validation_explains_what_is_missing() {
        let mut d = webdav();
        d.kind = Kind::Webdav { endpoint: "nas.local".into(), username: "mic".into(), root: String::new() };
        assert!(d.validate().unwrap_err().contains("https://"));
        let s3 = Destination {
            id: "s".into(),
            name: "R2".into(),
            kind: Kind::S3 { endpoint: String::new(), region: "auto".into(), bucket: String::new(), access_key_id: "k".into(), root: String::new() },
        };
        assert!(s3.validate().unwrap_err().contains("bucket"));
        assert_eq!(webdav().label(), "WebDAV · nas.local:5006");
    }

    #[test]
    fn memory_secrets_never_touch_the_keychain() {
        let s = MemorySecrets::default();
        assert_eq!(s.get("d1").unwrap(), None);
        s.set("d1", "pw").unwrap();
        assert_eq!(s.get("d1").unwrap().as_deref(), Some("pw"));
        s.delete("d1").unwrap();
        assert_eq!(s.get("d1").unwrap(), None);
    }
}
