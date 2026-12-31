//! Sending one file to a destination. Every destination goes through the same
//! opendal code: only the builder differs, so WebDAV, S3 and a folder share
//! the streaming, progress, stop and size check.

use std::io::Read;
use std::path::Path;

use opendal::layers::RetryLayer;
use opendal::{services, ErrorKind, Operator};

use super::config::{Destination, Kind};

/// Chunk size for streamed uploads: big enough for S3 multipart (≥ 5 MiB),
/// small enough that progress and Stop stay responsive.
pub const CHUNK: usize = 8 * 1024 * 1024;

pub trait CloudTarget: Send + Sync {
    /// Size of what is already at `remote`, or `None` if nothing is there.
    fn remote_size(&self, remote: &str) -> Result<Option<u64>, String>;
    /// Stream `local` to `remote`, calling `sent` with the running byte count.
    /// Returns early with `Err(STOPPED)` when `stop` turns true; a partial
    /// upload is aborted, never left behind as a complete-looking file.
    fn upload(&self, local: &Path, remote: &str, sent: &dyn Fn(u64), stop: &dyn Fn() -> bool) -> Result<u64, String>;
    /// Check the destination answers and accepts writes ("Test connection").
    fn check(&self) -> Result<(), String>;
}

pub const STOPPED: &str = "stopped";

pub struct OpendalTarget {
    op: Operator,
    rt: tokio::runtime::Runtime,
}

/// Build the target for a destination. `secret` is the WebDAV password, S3
/// secret key or Google refresh token from the keychain.
pub fn open(dest: &Destination, secret: Option<&str>) -> Result<Box<dyn CloudTarget>, String> {
    if let Kind::GoogleDrive { root, .. } = &dest.kind {
        let token = secret.filter(|s| !s.is_empty()).ok_or("This Google Drive isn't signed in any more. Remove it and sign in again.")?;
        let client = super::gdrive::OAuthClient::built_in().ok_or(super::gdrive::NOT_IN_BUILD)?;
        return Ok(Box::new(super::gdrive::DriveTarget::new(super::gdrive::Endpoints::google(), client, token, root)));
    }
    Ok(Box::new(open_opendal(dest, secret)?))
}

/// The opendal-backed destinations: WebDAV, S3 and a folder.
pub fn open_opendal(dest: &Destination, secret: Option<&str>) -> Result<OpendalTarget, String> {
    // Checked again here, not only when saving: a destination saved by an
    // older version may point plain http:// at a server on the internet,
    // and its password must not go out unencrypted.
    dest.validate()?;
    let secret = || secret.filter(|s| !s.is_empty()).ok_or_else(|| "No password saved for this destination. Edit it and enter the password again.".to_string());
    let op = match &dest.kind {
        Kind::Webdav { endpoint, username, root } => {
            let b = services::Webdav::default().endpoint(endpoint).username(username).password(secret()?).root(&root_or_default(root));
            Operator::new(b)
        }
        Kind::S3 { endpoint, region, bucket, access_key_id, root } => {
            let mut b = services::S3::default().bucket(bucket).region(region).access_key_id(access_key_id).secret_access_key(secret()?).root(&root_or_default(root));
            if !endpoint.is_empty() {
                b = b.endpoint(endpoint);
            }
            Operator::new(b)
        }
        Kind::Folder { path } => Operator::new(services::Fs::default().root(path)),
        Kind::Sftp { endpoint, user, key, root } => sftp(endpoint, user, key, root),
        Kind::GoogleDrive { .. } => return Err("Google Drive isn't an opendal destination.".into()),
    }
    .map_err(|e| format!("Couldn't set up {}: {e}", dest.label()))?;
    OpendalTarget::new(op)
}

/// SFTP through the system `ssh`, with known_hosts checked strictly: a
/// server Offload has never seen is refused rather than trusted blindly, so
/// the person connects once with `ssh` in Terminal first.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn sftp(endpoint: &str, user: &str, key: &str, root: &str) -> opendal::Result<Operator> {
    let host = endpoint.trim();
    let address = if host.starts_with("ssh://") { host.to_string() } else { format!("ssh://{host}") };
    let mut b = services::Sftp::default().endpoint(&address).user(user.trim()).root(&root_or_default(root)).known_hosts_strategy("strict");
    if !key.trim().is_empty() {
        b = b.key(key.trim());
    }
    Operator::new(b)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn sftp(_: &str, _: &str, _: &str, _: &str) -> opendal::Result<Operator> {
    Err(opendal::Error::new(opendal::ErrorKind::Unsupported, "SFTP backup works on macOS and Linux"))
}

fn root_or_default(root: &str) -> String {
    let r = root.trim().trim_end_matches('/');
    if r.is_empty() { "/".into() } else if r.starts_with('/') { r.into() } else { format!("/{r}") }
}

impl OpendalTarget {
    pub fn new(op: Operator) -> Result<Self, String> {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        Ok(Self { op: op.layer(RetryLayer::new().with_max_times(4).with_jitter()), rt })
    }

    /// A test target backed by memory.
    pub fn memory() -> Self {
        Self::new(Operator::new(services::Memory::default()).unwrap()).unwrap()
    }
}

impl CloudTarget for OpendalTarget {
    /// Writes and removes a small marker file.
    fn check(&self) -> Result<(), String> {
        self.rt.block_on(async {
            let marker = ".offload-check";
            self.op.write(marker, b"ok".to_vec()).await.map_err(|e| plain(&e))?;
            let _ = self.op.delete(marker).await;
            Ok(())
        })
    }

    fn remote_size(&self, remote: &str) -> Result<Option<u64>, String> {
        self.rt.block_on(async {
            match self.op.stat(remote).await {
                Ok(meta) => Ok(Some(meta.content_length())),
                Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
                Err(e) => Err(plain(&e)),
            }
        })
    }

    fn upload(&self, local: &Path, remote: &str, sent: &dyn Fn(u64), stop: &dyn Fn() -> bool) -> Result<u64, String> {
        let mut file = std::fs::File::open(local).map_err(|e| format!("Couldn't read {}: {e}", local.display()))?;
        self.rt.block_on(async {
            let mut writer = self.op.writer_with(remote).chunk(CHUNK).await.map_err(|e| plain(&e))?;
            let mut buf = vec![0u8; CHUNK];
            let mut total = 0u64;
            loop {
                if stop() {
                    let _ = writer.abort().await;
                    return Err(STOPPED.to_string());
                }
                let n = match file.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(e) => {
                        let _ = writer.abort().await;
                        return Err(format!("Couldn't read {}: {e}", local.display()));
                    }
                };
                if let Err(e) = writer.write(buf[..n].to_vec()).await {
                    let _ = writer.abort().await;
                    return Err(plain(&e));
                }
                total += n as u64;
                sent(total);
            }
            writer.close().await.map_err(|e| plain(&e))?;
            Ok(total)
        })
    }
}

/// opendal errors carry a lot of context; keep the part a person can act on.
fn plain(e: &opendal::Error) -> String {
    match e.kind() {
        ErrorKind::PermissionDenied => "The destination refused the sign-in or the write (check the user name, password or key).".into(),
        ErrorKind::NotFound => "The destination's folder or bucket doesn't exist.".into(),
        ErrorKind::RateLimited => "The destination is limiting requests; try again in a minute.".into(),
        _ => e.to_string().lines().next().unwrap_or("upload failed").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn temp_file(name: &str, len: usize) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("offload-cloud-target-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, (0..len).map(|i| (i % 251) as u8).collect::<Vec<_>>()).unwrap();
        path
    }

    #[test]
    fn streams_in_chunks_and_reports_progress() {
        let target = OpendalTarget::memory();
        let local = temp_file("clip.mp4", CHUNK * 2 + 1234);
        let last = Cell::new(0u64);
        let calls = Cell::new(0);
        let sent = target.upload(&local, "2026/clip.mp4", &|n| { last.set(n); calls.set(calls.get() + 1); }, &|| false).unwrap();
        assert_eq!(sent, (CHUNK * 2 + 1234) as u64);
        assert_eq!(last.get(), sent);
        assert_eq!(calls.get(), 3);
        assert_eq!(target.remote_size("2026/clip.mp4").unwrap(), Some(sent));
        assert_eq!(target.remote_size("2026/missing.mp4").unwrap(), None);
    }

    #[test]
    fn stop_aborts_without_leaving_a_whole_looking_file() {
        let target = OpendalTarget::memory();
        let local = temp_file("long.mp4", CHUNK * 3);
        let seen = Cell::new(0u64);
        let err = target.upload(&local, "long.mp4", &|n| seen.set(n), &|| seen.get() >= CHUNK as u64).unwrap_err();
        assert_eq!(err, STOPPED);
        assert_ne!(target.remote_size("long.mp4").unwrap(), Some((CHUNK * 3) as u64));
    }

    #[test]
    fn folder_destination_writes_real_files() {
        let out = std::env::temp_dir().join(format!("offload-cloud-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).unwrap();
        let dest = Destination { id: "f".into(), name: "NAS".into(), kind: Kind::Folder { path: out.to_string_lossy().into() } };
        let target = open(&dest, None).unwrap();
        target.check().unwrap();
        let local = temp_file("photo.jpg", 4096);
        target.upload(&local, "2026-10-12/photo.jpg", &|_| {}, &|| false).unwrap();
        assert_eq!(std::fs::read(out.join("2026-10-12/photo.jpg")).unwrap(), std::fs::read(&local).unwrap());
        assert!(!out.join(".offload-check").exists());
    }

    #[test]
    fn webdav_without_a_saved_password_says_so() {
        let dest = Destination {
            id: "w".into(),
            name: "NAS".into(),
            kind: Kind::Webdav { endpoint: "https://nas.local/dav".into(), username: "mic".into(), root: String::new() },
        };
        assert!(open(&dest, None).err().unwrap().contains("No password saved"));
        let public = Destination { kind: Kind::Webdav { endpoint: "http://dav.example.com/dav".into(), username: "mic".into(), root: String::new() }, ..dest };
        assert!(open(&public, Some("pw")).err().unwrap().contains("https://"));
        assert_eq!(root_or_default(""), "/");
        assert_eq!(root_or_default("Offload/"), "/Offload");
    }
}
