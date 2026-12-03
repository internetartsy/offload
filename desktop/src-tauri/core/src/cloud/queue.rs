//! The background upload: one batch of files to one destination, run on its
//! own thread, saved to `<data>/cloud-queue.json` after every change so a
//! batch interrupted by quitting can be resumed.
//!
//! Rules: the local file is only ever read; a file already in the cloud at the
//! same size is skipped; an upload counts as done only when the cloud reports
//! the same size back.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::config::write_atomically;
use super::ledger::Ledger;
use super::target::{CloudTarget, STOPPED};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub local: String,
    pub remote: String,
    pub name: String,
    #[serde(default)]
    pub category: String,
    pub size: u64,
    #[serde(default)]
    pub sent: u64,
    /// queued, uploading, done, skipped (already in the cloud), error
    pub status: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub error: Option<String>,
    /// Content fingerprint: what "already in the cloud" is decided by.
    #[serde(default)]
    pub sha256: Option<String>,
}

impl Item {
    pub fn new(local: &Path, remote: &str, name: &str, category: &str, size: u64) -> Self {
        Self {
            local: local.to_string_lossy().into(),
            remote: remote.into(),
            name: name.into(),
            category: category.into(),
            size,
            sent: 0,
            status: "queued".into(),
            verified: false,
            error: None,
            sha256: None,
        }
    }

    fn pending(&self) -> bool {
        matches!(self.status.as_str(), "queued" | "uploading")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Batch {
    pub destination_id: String,
    pub destination: String,
    pub items: Vec<Item>,
    /// queued, uploading, done, cancelled
    pub phase: String,
    pub created_at: u64,
    #[serde(default)]
    pub finished_at: Option<u64>,
}

impl Batch {
    pub fn new(destination_id: &str, destination: &str, items: Vec<Item>) -> Self {
        Self { destination_id: destination_id.into(), destination: destination.into(), items, phase: "queued".into(), created_at: now(), finished_at: None }
    }

    /// A batch left unfinished on disk (the app quit mid-upload).
    pub fn load_unfinished(file: &Path) -> Option<Batch> {
        let batch: Batch = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        (batch.phase != "done" && batch.phase != "cancelled" && batch.items.iter().any(Item::pending)).then_some(batch)
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

struct Inner {
    batch: Mutex<Batch>,
    file: PathBuf,
    stop: AtomicBool,
    paused: AtomicBool,
    /// Smoothed bytes per second and the last (time, bytes) sample.
    rate: Mutex<(f64, Option<(Instant, u64)>)>,
    thread: Mutex<Option<JoinHandle<()>>>,
    /// Content already saved per destination (each file saved once only).
    ledger: Option<Ledger>,
}

#[derive(Clone)]
pub struct Uploader {
    inner: Arc<Inner>,
}

impl Uploader {
    /// Start uploading `batch` in the background. Items still `queued` or
    /// `uploading` are sent; finished ones are left as they are.
    pub fn start(mut batch: Batch, target: Box<dyn CloudTarget>, file: PathBuf, ledger: Option<Ledger>) -> Self {
        for item in batch.items.iter_mut().filter(|i| i.status == "uploading") {
            item.status = "queued".into(); // interrupted mid-file: send it again from the start
            item.sent = 0;
        }
        batch.phase = "uploading".into();
        batch.finished_at = None;
        let up = Self {
            inner: Arc::new(Inner {
                batch: Mutex::new(batch),
                file,
                stop: AtomicBool::new(false),
                paused: AtomicBool::new(false),
                rate: Mutex::new((0.0, None)),
                thread: Mutex::new(None),
                ledger,
            }),
        };
        up.save();
        let worker = up.clone();
        *up.inner.thread.lock().unwrap() = Some(std::thread::spawn(move || worker.run(target)));
        up
    }

    pub fn pause(&self) {
        self.inner.paused.store(true, Ordering::SeqCst);
    }

    pub fn resume(&self) {
        self.inner.paused.store(false, Ordering::SeqCst);
    }

    pub fn cancel(&self) {
        self.inner.stop.store(true, Ordering::SeqCst);
    }

    /// Wait for the background thread (tests, and app shutdown).
    pub fn join(&self) {
        if let Some(t) = self.inner.thread.lock().unwrap().take() {
            let _ = t.join();
        }
    }

    pub fn is_running(&self) -> bool {
        self.inner.batch.lock().unwrap().phase == "uploading"
    }

    pub fn snapshot(&self) -> Value {
        let b = self.inner.batch.lock().unwrap().clone();
        let rate = self.inner.rate.lock().unwrap().0;
        snapshot_of(&b, self.inner.paused.load(Ordering::SeqCst), rate)
    }

    fn save(&self) {
        let bytes = serde_json::to_vec_pretty(&*self.inner.batch.lock().unwrap()).unwrap_or_default();
        let _ = write_atomically(&self.inner.file, &bytes);
    }

    fn set(&self, index: usize, f: impl FnOnce(&mut Item)) {
        f(&mut self.inner.batch.lock().unwrap().items[index]);
        self.save();
    }

    fn note_progress(&self, index: usize, sent: u64) {
        self.inner.batch.lock().unwrap().items[index].sent = sent;
        let mut rate = self.inner.rate.lock().unwrap();
        let now = Instant::now();
        match rate.1 {
            Some((t, b)) if now.duration_since(t) >= Duration::from_millis(500) => {
                let instant = sent.saturating_sub(b) as f64 / now.duration_since(t).as_secs_f64();
                rate.0 = if rate.0 == 0.0 { instant } else { rate.0 * 0.7 + instant * 0.3 };
                rate.1 = Some((now, sent));
            }
            Some(_) => {}
            None => rate.1 = Some((now, sent)),
        }
    }

    fn run(&self, target: Box<dyn CloudTarget>) {
        let stop = &self.inner.stop;
        let paused = &self.inner.paused;
        let count = self.inner.batch.lock().unwrap().items.len();
        let mut index = 0;
        while index < count && !stop.load(Ordering::SeqCst) {
            if paused.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            let item = self.inner.batch.lock().unwrap().items[index].clone();
            if !item.pending() {
                index += 1;
                continue;
            }
            // The local copy must still be there, unchanged in size.
            let local = PathBuf::from(&item.local);
            match std::fs::metadata(&local) {
                Ok(m) if m.len() == item.size => {}
                _ => {
                    self.set(index, |i| {
                        i.status = "error".into();
                        i.error = Some("The copy on this computer is missing or has changed, so it wasn't uploaded.".into());
                    });
                    index += 1;
                    continue;
                }
            }
            // Saved once only: content this destination already has (by
            // fingerprint, whatever its name) is not sent again, and the
            // ledger answers without asking the server.
            let destination = self.inner.batch.lock().unwrap().destination_id.clone();
            let sha = match &self.inner.ledger {
                Some(ledger) => match ledger.fingerprint(&local, item.sha256.as_deref()) {
                    Ok(sum) => Some(sum),
                    Err(e) => {
                        self.set(index, |i| {
                            i.status = "error".into();
                            i.error = Some(e);
                        });
                        index += 1;
                        continue;
                    }
                },
                None => item.sha256.clone(),
            };
            if let (Some(ledger), Some(sum)) = (&self.inner.ledger, &sha) {
                if ledger.uploaded(&destination, sum).is_some_and(|u| u.size == item.size) {
                    self.set(index, |i| {
                        i.status = "skipped".into();
                        i.sent = i.size;
                        i.verified = true;
                        i.sha256 = Some(sum.clone());
                    });
                    index += 1;
                    continue;
                }
            }
            let remember = |remote: &str| {
                if let (Some(ledger), Some(sum)) = (&self.inner.ledger, &sha) {
                    ledger.record(&destination, sum, remote, item.size);
                }
            };
            match target.remote_size(&item.remote) {
                Ok(Some(n)) if n == item.size => {
                    remember(&item.remote);
                    self.set(index, |i| {
                        i.status = "skipped".into();
                        i.sent = i.size;
                        i.verified = true;
                        i.sha256 = sha.clone();
                    });
                    index += 1;
                    continue;
                }
                Ok(_) => {}
                Err(e) => {
                    self.set(index, |i| {
                        i.status = "error".into();
                        i.error = Some(e);
                    });
                    index += 1;
                    continue;
                }
            }
            self.set(index, |i| {
                i.status = "uploading".into();
                i.sent = 0;
                i.error = None;
            });
            self.inner.rate.lock().unwrap().1 = None;
            let halt = || stop.load(Ordering::SeqCst) || paused.load(Ordering::SeqCst);
            match target.upload(&local, &item.remote, &|n| self.note_progress(index, n), &halt) {
                Ok(_) => {
                    let verified = matches!(target.remote_size(&item.remote), Ok(Some(n)) if n == item.size);
                    if verified {
                        remember(&item.remote);
                    }
                    self.set(index, |i| {
                        i.sha256 = sha.clone();
                        i.sent = i.size;
                        i.verified = verified;
                        if verified {
                            i.status = "done".into();
                        } else {
                            i.status = "error".into();
                            i.error = Some("The cloud copy's size doesn't match after uploading; it will be sent again next time.".into());
                        }
                    });
                    index += 1;
                }
                // Paused or cancelled mid-file: the partial upload was aborted;
                // the file goes back in the queue and starts over.
                Err(e) if e == STOPPED => self.set(index, |i| {
                    i.status = "queued".into();
                    i.sent = 0;
                }),
                Err(e) => {
                    self.set(index, |i| {
                        i.status = "error".into();
                        i.error = Some(e);
                    });
                    index += 1;
                }
            }
        }
        {
            let mut b = self.inner.batch.lock().unwrap();
            b.phase = if stop.load(Ordering::SeqCst) { "cancelled".into() } else { "done".into() };
            b.finished_at = Some(now());
        }
        self.inner.rate.lock().unwrap().0 = 0.0;
        self.save();
    }
}

/// The window's view of a batch.
pub fn snapshot_of(b: &Batch, paused: bool, rate: f64) -> Value {
    let count = |s: &str| b.items.iter().filter(|i| i.status == s).count();
    let bytes: u64 = b.items.iter().filter(|i| i.status != "error").map(|i| i.size).sum();
    let sent: u64 = b.items.iter().filter(|i| i.status != "error").map(|i| i.sent.min(i.size)).sum();
    let eta = (b.phase == "uploading" && !paused && rate > 1.0).then(|| (bytes.saturating_sub(sent) as f64 / rate).round() as u64);
    json!({
        "phase": b.phase,
        "paused": paused,
        "destination_id": b.destination_id,
        "destination": b.destination,
        "totals": {
            "files": b.items.len(),
            "uploaded": count("done"),
            "skipped": count("skipped"),
            "failed": count("error"),
            "waiting": count("queued") + count("uploading"),
            "bytes": bytes,
            "sent": sent,
            "rate": rate.round(),
            "eta_seconds": eta,
        },
        "items": b.items,
        "created_at": b.created_at,
        "finished_at": b.finished_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::target::OpendalTarget;

    fn workspace(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("offload-cloud-queue-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn clip(dir: &Path, name: &str, len: usize) -> Item {
        let path = dir.join(name);
        std::fs::write(&path, vec![7u8; len]).unwrap();
        Item::new(&path, &format!("2026-10-12/{name}"), name, "4K", len as u64)
    }

    #[test]
    fn uploads_verifies_and_saves_progress() {
        let dir = workspace("all");
        let items = vec![clip(&dir, "a.mp4", 300_000), clip(&dir, "b.mp4", 10)];
        let queue = dir.join("cloud-queue.json");
        let up = Uploader::start(Batch::new("d", "Memory", items), Box::new(OpendalTarget::memory()), queue.clone(), None);
        up.join();
        let snap = up.snapshot();
        assert_eq!(snap["phase"], "done");
        assert_eq!(snap["totals"]["uploaded"], 2);
        assert!(snap["items"].as_array().unwrap().iter().all(|i| i["verified"] == true));
        // Nothing left to resume, and the local files are untouched.
        assert!(Batch::load_unfinished(&queue).is_none());
        assert_eq!(std::fs::read(dir.join("a.mp4")).unwrap().len(), 300_000);
    }

    #[test]
    fn files_already_in_the_cloud_are_skipped() {
        let dir = workspace("skip");
        let item = clip(&dir, "a.mp4", 1000);
        let target = OpendalTarget::memory();
        target.upload(Path::new(&item.local), &item.remote, &|_| {}, &|| false).unwrap();
        let up = Uploader::start(Batch::new("d", "Memory", vec![item]), Box::new(target), dir.join("q.json"), None);
        up.join();
        assert_eq!(up.snapshot()["totals"]["skipped"], 1);
    }

    #[test]
    fn a_missing_local_copy_is_an_error_not_an_upload() {
        let dir = workspace("missing");
        let mut item = clip(&dir, "gone.mp4", 10);
        std::fs::remove_file(&item.local).unwrap();
        item.size = 10;
        let up = Uploader::start(Batch::new("d", "Memory", vec![item]), Box::new(OpendalTarget::memory()), dir.join("q.json"), None);
        up.join();
        let snap = up.snapshot();
        assert_eq!(snap["totals"]["failed"], 1);
        assert!(snap["items"][0]["error"].as_str().unwrap().contains("missing"));
    }

    #[test]
    fn an_interrupted_batch_resumes_where_it_stopped() {
        let dir = workspace("resume");
        let queue = dir.join("cloud-queue.json");
        let mut done = clip(&dir, "a.mp4", 10);
        done.status = "done".into();
        done.verified = true;
        let mut half = clip(&dir, "b.mp4", 20);
        half.status = "uploading".into();
        half.sent = 5;
        let mut batch = Batch::new("d", "Memory", vec![done, half]);
        batch.phase = "uploading".into();
        std::fs::write(&queue, serde_json::to_vec(&batch).unwrap()).unwrap();

        let unfinished = Batch::load_unfinished(&queue).expect("app quit mid-upload");
        let up = Uploader::start(unfinished, Box::new(OpendalTarget::memory()), queue.clone(), None);
        up.join();
        let snap = up.snapshot();
        assert_eq!(snap["phase"], "done");
        assert_eq!(snap["items"][0]["status"], "done");
        assert_eq!(snap["items"][1]["status"], "done");
    }

    #[test]
    fn content_saved_once_is_never_sent_again_even_under_another_name() {
        use crate::cloud::ledger::Ledger;
        let dir = workspace("ledger");
        let first = clip(&dir, "a.mp4", 4000);
        let target = std::sync::Arc::new(OpendalTarget::memory());
        struct Shared(std::sync::Arc<OpendalTarget>);
        impl CloudTarget for Shared {
            fn remote_size(&self, r: &str) -> Result<Option<u64>, String> { self.0.remote_size(r) }
            fn check(&self) -> Result<(), String> { self.0.check() }
            fn upload(&self, l: &Path, r: &str, s: &dyn Fn(u64), h: &dyn Fn() -> bool) -> Result<u64, String> { self.0.upload(l, r, s, h) }
        }
        let up = Uploader::start(Batch::new("nas", "NAS", vec![first]), Box::new(Shared(target.clone())), dir.join("q.json"), Some(Ledger::open(&dir)));
        up.join();
        assert_eq!(up.snapshot()["totals"]["uploaded"], 1);

        // The same bytes copied again under another name and folder.
        let again_path = dir.join("again.mp4");
        std::fs::copy(dir.join("a.mp4"), &again_path).unwrap();
        let again = Item::new(&again_path, "2026-10-13/again.mp4", "again.mp4", "4K", 4000);
        let up = Uploader::start(Batch::new("nas", "NAS", vec![again]), Box::new(Shared(target.clone())), dir.join("q.json"), Some(Ledger::open(&dir)));
        up.join();
        let snap = up.snapshot();
        assert_eq!(snap["totals"]["skipped"], 1);
        assert_eq!(target.remote_size("2026-10-13/again.mp4").unwrap(), None, "nothing was sent");
        // A different destination still gets its own copy.
        let other = Item::new(&again_path, "again.mp4", "again.mp4", "4K", 4000);
        let up = Uploader::start(Batch::new("r2", "R2", vec![other]), Box::new(OpendalTarget::memory()), dir.join("q.json"), Some(Ledger::open(&dir)));
        up.join();
        assert_eq!(up.snapshot()["totals"]["uploaded"], 1);
    }

    #[test]
    fn cancel_stops_and_records_cancelled() {
        let dir = workspace("cancel");
        let items: Vec<Item> = (0..5).map(|n| clip(&dir, &format!("{n}.mp4"), 2_000_000)).collect();
        let up = Uploader::start(Batch::new("d", "Memory", items), Box::new(OpendalTarget::memory()), dir.join("q.json"), None);
        up.cancel();
        up.join();
        assert_eq!(up.snapshot()["phase"], "cancelled");
    }
}
