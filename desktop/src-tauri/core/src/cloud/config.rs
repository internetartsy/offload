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
    /// A NAS or server over SSH (SFTP), signed in with an SSH key rather than
    /// a password: `key` is the private key's path, empty for the keys and
    /// agent `ssh` already uses. The server must already be in known_hosts.
    /// macOS and Linux only (it drives the system `ssh`).
    Sftp {
        endpoint: String,
        user: String,
        #[serde(default)]
        key: String,
        #[serde(default)]
        root: String,
    },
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
        !matches!(self.kind, Kind::Folder { .. } | Kind::Sftp { .. })
    }

    /// One line for the window: "WebDAV · cloud.example.com".
    pub fn label(&self) -> String {
        match &self.kind {
            Kind::Webdav { endpoint, .. } => format!("WebDAV · {}", host(endpoint)),
            Kind::S3 { endpoint, bucket, .. } if endpoint.is_empty() => format!("S3 · {bucket}"),
            Kind::S3 { endpoint, bucket, .. } => format!("S3 · {bucket} on {}", host(endpoint)),
            Kind::Folder { path } => format!("Folder · {path}"),
            Kind::Sftp { endpoint, user, .. } => format!("SFTP · {user}@{}", host(endpoint)),
            Kind::GoogleDrive { account, .. } => format!("Google Drive · {account}"),
        }
    }

    /// Reasons this destination can't be used, in plain words.
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("Give the destination a name.".into());
        }
        match &self.kind {
            Kind::Webdav { endpoint, username, .. } => {
                endpoint_ok(endpoint, "The WebDAV address must start with https:// (or http:// on your own network).")?;
                if username.trim().is_empty() {
                    return Err("Enter the WebDAV user name.".into());
                }
            }
            Kind::S3 { endpoint, region, bucket, access_key_id, .. } => {
                if !endpoint.is_empty() {
                    endpoint_ok(endpoint, "The S3 endpoint must start with https:// (leave it empty for AWS).")?;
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
            Kind::Sftp { endpoint, user, key, .. } => {
                let host = endpoint.trim().strip_prefix("ssh://").unwrap_or(endpoint.trim());
                if host.is_empty() || user.trim().is_empty() {
                    return Err("Enter the server and the user name.".into());
                }
                if host.contains('@') || host.contains('/') {
                    return Err("Enter only the server's name or address (and :port); the user name has its own box.".into());
                }
                if !key.trim().is_empty() && !Path::new(key.trim()).is_absolute() {
                    return Err("Choose the SSH key file, or leave it empty to use your usual SSH keys.".into());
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
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    // Never show (or log) a "user:password@" someone typed into the address.
    authority.rsplit('@').next().unwrap_or(authority)
}

/// A destination address is https://, or http:// to a machine on this
/// network. Over plain http:// the WebDAV password (sent with every request)
/// and the footage itself cross every network in between unencrypted, so a
/// server out on the internet must be https://. An address may not carry a
/// "user:password@" either: the destinations file is plain JSON, and the
/// password belongs in the keychain.
fn endpoint_ok(url: &str, wrong_scheme: &str) -> Result<(), String> {
    let url = url.trim();
    let rest = if let Some(rest) = url.strip_prefix("https://") {
        rest
    } else if let Some(rest) = url.strip_prefix("http://") {
        rest
    } else {
        return Err(wrong_scheme.into());
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    if authority.contains('@') {
        return Err("Leave the user name and password out of the address: enter them in their own boxes, so the password is kept in your keychain.".into());
    }
    if url.starts_with("http://") && !on_this_network(authority) {
        return Err(format!(
            "{} is out on the internet, so use https://. Over http:// the password and your footage would travel unencrypted.",
            authority
        ));
    }
    Ok(())
}

/// True for a host on this computer or its local network: localhost, a
/// `.local` / `.lan` / `.home.arpa` / `.internal` name, a name with no dots
/// (a NAS by its network name), or a private, loopback or link-local address.
pub(crate) fn on_this_network(authority: &str) -> bool {
    use std::net::{IpAddr, Ipv6Addr};
    // Drop the port: "[fe80::1]:5006" → "fe80::1", "nas.local:5006" → "nas.local".
    let host = if let Some(inner) = authority.strip_prefix('[') {
        inner.split(']').next().unwrap_or(inner)
    } else {
        authority.rsplit_once(':').map_or(authority, |(h, port)| if port.chars().all(|c| c.is_ascii_digit()) { h } else { authority })
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return false;
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        Ok(IpAddr::V6(ip)) => {
            let seg = ip.segments()[0];
            ip == Ipv6Addr::LOCALHOST || (seg & 0xfe00) == 0xfc00 || (seg & 0xffc0) == 0xfe80
        }
        Err(_) => {
            host == "localhost"
                || !host.contains('.')
                || [".local", ".lan", ".home.arpa", ".internal", ".localhost"].iter().any(|s| host.ends_with(s))
        }
    }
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

    fn webdav_at(endpoint: &str) -> Destination {
        Destination { kind: Kind::Webdav { endpoint: endpoint.into(), username: "mic".into(), root: String::new() }, ..webdav() }
    }

    #[test]
    fn plain_http_only_on_this_network() {
        for ok in [
            "https://dav.example.com/remote.php/dav",
            "http://nas.local:5006/dav",
            "http://192.168.1.20/dav",
            "http://10.0.0.4:8080",
            "http://172.16.3.9",
            "http://localhost:8080",
            "http://127.0.0.1:5005",
            "http://diskstation:5005",
            "http://[fe80::1]:5005/dav",
            "http://nas.home.arpa",
        ] {
            assert!(webdav_at(ok).validate().is_ok(), "{ok} refused");
        }
        for bad in ["http://dav.example.com/dav", "http://203.0.113.7/dav", "http://[2001:db8::1]/dav", "http://8.8.8.8:80"] {
            let err = webdav_at(bad).validate().unwrap_err();
            assert!(err.contains("https://"), "{bad}: {err}");
        }
        let s3 = Destination {
            id: "s".into(),
            name: "MinIO".into(),
            kind: Kind::S3 { endpoint: "http://s3.example.com".into(), region: "auto".into(), bucket: "b".into(), access_key_id: "k".into(), root: String::new() },
        };
        assert!(s3.validate().unwrap_err().contains("https://"));
    }

    #[test]
    fn a_password_in_the_address_is_refused_and_never_shown() {
        let err = webdav_at("https://mic:hunter22@dav.example.com/dav").validate().unwrap_err();
        assert!(err.contains("keychain") && !err.contains("hunter22"), "{err}");
        assert_eq!(webdav_at("https://mic:hunter22@dav.example.com/dav").label(), "WebDAV · dav.example.com");
    }

    #[test]
    fn sftp_needs_a_server_and_user_and_no_password() {
        let sftp = |endpoint: &str, user: &str, key: &str| Destination {
            id: "s1".into(),
            name: "Home NAS".into(),
            kind: Kind::Sftp { endpoint: endpoint.into(), user: user.into(), key: key.into(), root: "/Footage".into() },
        };
        let ok = sftp("nas.local:2222", "mic", "");
        ok.validate().unwrap();
        assert!(!ok.needs_secret(), "SFTP signs in with an SSH key, not a saved password");
        assert_eq!(ok.label(), "SFTP · mic@nas.local:2222");
        sftp("ssh://nas.local", "mic", "/Users/mic/.ssh/id_ed25519").validate().unwrap();
        assert!(sftp("", "mic", "").validate().unwrap_err().contains("server"));
        assert!(sftp("mic@nas.local", "mic", "").validate().unwrap_err().contains("own box"));
        assert!(sftp("nas.local", "mic", "id_ed25519").validate().unwrap_err().contains("key file"));

        // Saved and read back like the others, with nothing secret in the file.
        let json = serde_json::to_value(&ok).unwrap();
        assert_eq!(json["kind"], "sftp");
        assert_eq!(serde_json::from_value::<Destination>(json).unwrap(), ok);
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
