//! One offload job: pair → join the camera's Wi-Fi → list → choose → copy.
//!
//! The job runs on its own thread and publishes one snapshot the interface
//! polls. Nothing on the camera is modified; files are only read.
//!
//! Every outside dependency (Bluetooth pairing, Wi-Fi join, media source, HTTP
//! base, free space) comes in through [`Environment`], which is how the tests
//! drive a full run against a stand-in camera. Brands differ only
//! in how they pair and in their media source; everything else here (choosing,
//! stop/resume per file, pause, quality folders, the ledger, the disk guard)
//! is shared. Port of `desktop/camera/offload.py`, plus job-wide pause.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::{json, Value};

use super::datalink::{CameraLink, Log, CAMERA_IP};
use super::http;
use super::manifest::{MediaFile, MediaInfo};
use super::models::CameraModel;
use super::pairing::WifiCredentials;
use super::wifi;

pub const LEDGER: &str = ".osmorelay-copied.json";
const STEPS: [(&str, &str); 4] = [
    ("pair", "Pair over Bluetooth"),
    ("wifi", "Join camera Wi-Fi"),
    ("list", "Read the card"),
    ("copy", "Copy chosen files"),
];

/// Pairing with a camera over Bluetooth (or a stand-in).
pub trait Pairing: Send {
    fn start(&mut self);
    /// The Wi-Fi details, once the camera has handed them over.
    fn credentials(&self) -> Option<WifiCredentials>;
    /// Set when pairing has failed for good.
    fn error(&self) -> Option<String>;
    fn close(&mut self);
}

/// How one brand lists its card and locates each file on its HTTP server.
pub trait MediaSource: Send {
    fn open(&mut self, check: &dyn Fn() -> Result<(), Stop>, progress: &dyn Fn(String)) -> Result<Vec<MediaFile>, Stop>;
    /// Find which store holds a file the list did not place (DJI: SD or internal).
    fn prepare(&mut self, media: &mut MediaFile, host: &str, port: u16);
    fn path(&self, media: &MediaFile) -> String;
    /// A 404 at byte 0: may we try somewhere else once?
    fn on_not_found(&mut self, media: &mut MediaFile, log: &Log) -> bool;
    /// Delete one file from the camera card. Only called when the person
    /// turned cleanup on and the copy finished (and verified). The default
    /// refuses, so a brand that has no safe delete simply keeps the file.
    fn delete(&mut self, _media: &MediaFile) -> bool {
        false
    }
    fn close(&mut self);
}

pub type EventFn = Arc<dyn Fn(&str) + Send + Sync>;
pub type PairingFactory = Box<dyn Fn(&str, EventFn, Log) -> Box<dyn Pairing> + Send + Sync>;

/// Everything an offload touches outside this module.
/// How copied files are sorted into subfolders inside the destination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SortMode {
    /// All files land directly in the destination folder.
    Flat,
    /// `4K 60fps Landscape/`, `1080p 30fps Portrait/`, `Photos/…` (original behaviour).
    ByQuality,
    /// `2026-10-14/` — one folder per shoot day, extracted from the filename.
    ByDate,
    /// `2026-10-14/4K 60fps Landscape/` — date outer, quality inner.
    ByDateAndQuality,
}

pub struct Environment {
    pub destination: PathBuf,
    pub pairing: PairingFactory,
    pub join: Box<dyn Fn(&WifiCredentials, &Log) -> bool + Send + Sync>,
    pub reachable: Box<dyn Fn() -> bool + Send + Sync>,
    pub source: Box<dyn Fn(&CameraModel, Log) -> Box<dyn MediaSource> + Send + Sync>,
    pub http_host: String,
    pub http_port: u16,
    pub free_space: Box<dyn Fn(&Path) -> u64 + Send + Sync>,
    pub pair_timeout: Duration,
    /// Never fill the disk to the last byte.
    pub reserve_bytes: u64,
    /// How files are sorted into subfolders in the destination.
    pub sort_mode: SortMode,
    pub manual_join_timeout: Duration,
    /// Wait after reading the card for the person to pick files.
    pub choose: bool,
    /// Hash the bytes as they arrive and compare them with the file read back
    /// from disk before it is renamed into place. A mismatch fails the attempt
    /// and the file is fetched again. A resumed copy cannot be hashed whole, so
    /// it is recorded without a digest and never shown as verified.
    /// Off by default (adds ~1 s/GB).
    pub verify_checksum: bool,
    /// **Opt-in only.** Delete each file from the camera card *after* a
    /// successful, verified copy. Never runs on a partial copy, and never
    /// runs unless the user has explicitly enabled this. Default: false.
    pub cleanup_after_copy: bool,
    /// Where each connection's technical log is also written (the latest one
    /// replaces the previous), so a failed live attempt can be read afterwards.
    pub log_file: Option<PathBuf>,
    /// A second folder (a shuttle SSD, a NAS share) that gets its own copy of
    /// every file as it lands, in the same subfolders. Copied from the saved
    /// file, not from the camera, so it costs the camera nothing. Never
    /// overwrites: a clash gets `-1`, `-2` … A failure here never fails the
    /// main copy; it is counted and shown.
    pub mirror: Option<PathBuf>,
}

pub fn disk_free(path: &Path) -> u64 {
    let mut dir = path.to_path_buf();
    while !dir.exists() && dir.pop() {}
    fs4::available_space(&dir).unwrap_or(u64::MAX)
}

/// DJI: list over the UDP datalink, download from `/v2?storage=N&path=…`.
pub struct DjiSource {
    model: CameraModel,
    link: Box<dyn Fn(&CameraModel, Log) -> CameraLink + Send + Sync>,
    log: Log,
    open_link: Option<CameraLink>,
    switched: std::collections::HashSet<String>,
}

impl DjiSource {
    pub fn new(model: CameraModel, link: Box<dyn Fn(&CameraModel, Log) -> CameraLink + Send + Sync>, log: Log) -> Self {
        Self { model, link, log, open_link: None, switched: Default::default() }
    }

    fn url(media: &MediaFile, mount: u8) -> String {
        format!("/v2?storage={mount}&path={}", quote_path(&media.remote_path()))
    }
}

/// Percent-encode a camera path for a URL, keeping `/` (Python's `quote(…, safe="/")`).
pub fn quote_path(path: &str) -> String {
    path.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// How long to keep retrying the datalink handshake after joining the camera's network.
pub const HANDSHAKE_WINDOW: Duration = Duration::from_secs(45);

impl MediaSource for DjiSource {
    fn open(&mut self, check: &dyn Fn() -> Result<(), Stop>, progress: &dyn Fn(String)) -> Result<Vec<MediaFile>, Stop> {
        progress("Opening a session with the camera…".into());
        // The handshake is the real "camera is responding" signal: joining its
        // network says nothing about whether its services are up yet, so keep
        // trying (alternating the model's two datalink ports) for a while.
        let started = Instant::now();
        let mut tries = 0;
        let mut link = loop {
            let model = if tries % 2 == 0 { self.model.clone() } else { self.model.alternate() };
            tries += 1;
            if tries > 1 {
                (self.log)(&format!("datalink: retrying on udp/{} (try {tries})", model.datalink_port));
                progress(format!("Waiting for the camera to answer… (try {tries})"));
            }
            let mut link = (self.link)(&model, self.log.clone());
            if link.open() {
                break link;
            }
            link.close();
            check()?;
            if tries >= 2 && started.elapsed() >= HANDSHAKE_WINDOW {
                return Err(Stop::Failed("The camera's Wi-Fi is up but it did not answer the media session.".into()));
            }
        };
        check()?;
        progress("Switching the camera to playback…".into());
        link.enter_playback();
        check()?;
        let media = link.list_media(&|n| progress(format!("Found {n} files…")));
        link.start_keepalive(); // hold the camera's Wi-Fi up for the whole copy
        self.open_link = Some(link);
        Ok(media)
    }

    fn prepare(&mut self, media: &mut MediaFile, host: &str, port: u16) {
        if media.storage.is_some() {
            return;
        }
        for mount in [0u8, 1] {
            if matches!(http::head(host, port, &Self::url(media, mount)), Ok(200 | 206)) {
                media.storage = Some(mount);
                return;
            }
        }
        media.storage = Some(0);
    }

    fn path(&self, media: &MediaFile) -> String {
        Self::url(media, media.storage.unwrap_or(0))
    }

    fn on_not_found(&mut self, media: &mut MediaFile, log: &Log) -> bool {
        if !self.switched.insert(media.remote_path()) {
            return false;
        }
        let before = media.storage.unwrap_or(0);
        media.storage = Some(1 - before.min(1));
        log(&format!("{}: not on storage {before}; trying storage {}", media.name(), media.storage.unwrap()));
        true
    }

    fn close(&mut self) {
        if let Some(mut link) = self.open_link.take() {
            link.close();
        }
    }
}

pub fn real_environment(destination: PathBuf, sort_mode: SortMode, identity: String) -> Environment {
    let ble_identity = identity.clone();
    Environment {
        destination,
        pairing: Box::new(move |address, on_event, log| Box::new(super::ble::BlePairing::new(address, &ble_identity, on_event, log))),
        join: Box::new(|creds, log| {
            let say = |m: &str| log(m);
            wifi::join_and_wait(&creds.ssid, &creds.password, CAMERA_IP, 80, &say, &wifi::run)
        }),
        reachable: Box::new(|| wifi::camera_answers(CAMERA_IP, 80) || wifi::on_camera_network(&wifi::run)),
        source: Box::new(move |model, log| {
            let identity = identity.clone();
            Box::new(DjiSource::new(
                model.clone(),
                Box::new(move |m, l| {
                    let mut link = CameraLink::new(m.datalink_port, m.tcp_poke, CAMERA_IP, l);
                    link.identity = identity.clone();
                    link
                }),
                log,
            ))
        }),
        http_host: CAMERA_IP.into(),
        http_port: 80,
        free_space: Box::new(disk_free),
        pair_timeout: Duration::from_secs(90),
        reserve_bytes: 1 << 30,
        sort_mode,
        manual_join_timeout: Duration::from_secs(240),
        choose: true,
        verify_checksum: false,
        cleanup_after_copy: false,
        log_file: None,
        mirror: None,
    }
}

/// Why the job stopped early.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    Cancelled,
    Failed(String),
}

#[derive(Debug, Clone, Serialize)]
pub struct Step {
    pub key: &'static str,
    pub label: &'static str,
    pub status: &'static str,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Queued,
    Copying,
    Done,
    Skipped,
    Error,
    Stopped,
    Unselected,
}

impl Status {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Copying => "copying",
            Self::Done => "done",
            Self::Skipped => "skipped",
            Self::Error => "error",
            Self::Stopped => "stopped",
            Self::Unselected => "unselected",
        }
    }
}

#[derive(Debug, Clone)]
pub struct FileState {
    pub media: MediaFile,
    pub status: Status,
    pub received: u64,
    pub local: Option<String>,
    pub error: Option<String>,
    pub stop_requested: bool,
    /// Set only when the received stream was hashed whole and matched the
    /// file on disk. Never set for a resumed copy.
    pub verified: bool,
    /// `Some(true)` once the second copy is saved, `Some(false)` if it failed;
    /// `None` when there is no second folder.
    pub mirrored: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileView {
    #[serde(flatten)]
    pub info: MediaInfo,
    pub status: &'static str,
    pub received: u64,
    pub local: Option<String>,
    pub error: Option<String>,
    pub verified: bool,
    pub mirrored: Option<bool>,
}

struct State {
    phase: &'static str,
    error: Option<String>,
    steps: Vec<Step>,
    files: Vec<FileState>,
    wifi_ssid: Option<String>,
    manual_password: Option<String>,
    log: Vec<String>,
    finished_at: Option<f64>,
    rate: f64,
    rate_mark: Option<(Instant, u64)>,
    paused: bool,
    chosen: bool,
    queue_closed: bool,
    battery_percent: Option<u8>,
    low_battery_warning: bool,
}

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// Where a copy's time goes, for the connection log (#14 in docs/PLAN.md).
/// `files` is time inside each file's download; `ledger` is time writing the
/// save folder's ledger; whatever is left of the copy's wall time is the gap
/// between files (connection setup, naming, folders, queue bookkeeping).
#[derive(Default)]
struct Timing {
    copy_started: Option<Instant>,
    files: u32,
    bytes: u64,
    file_secs: f64,
    ledger_secs: f64,
    ledger_writes: u32,
}

/// The save folder's ledger, read once per job and written back in batches.
/// Before, every finished file re-read, re-parsed, pretty-printed and
/// rewrote the whole ledger, which grows for the life of the folder: at
/// 20,000 entries that was ~25 ms per file (tests/job.rs
/// `ledger_cost_in_a_long_lived_folder`).
///
/// Batching is safe: a copy that finished but whose entry was not yet
/// written is still recognised by `mark_existing`, by name and size in its
/// folder. The one thing a crash between writes can lose is the entry for a
/// file saved under a clash-avoiding name (`-1`, `-2` …), which would then be
/// copied again rather than skipped. Writes are frequent enough to keep that
/// window to a couple of seconds.
#[derive(Default)]
struct LedgerCache {
    map: Option<serde_json::Map<String, Value>>,
    unsaved: usize,
    saved_at: Option<Instant>,
}

const LEDGER_EVERY_FILES: usize = 8;
const LEDGER_EVERY: Duration = Duration::from_secs(2);

fn mb(bytes: u64) -> f64 {
    bytes as f64 / 1_000_000.0
}

struct Inner {
    camera_id: String,
    camera_name: String,
    model: CameraModel,
    env: Environment,
    started_at: f64,
    state: Mutex<State>,
    cancel: AtomicBool,
    timing: Mutex<Timing>,
    ledger: Mutex<LedgerCache>,
    /// Told whenever a step or the phase changes, so the window can show it
    /// at once instead of on its next scheduled poll (#14 finding 5).
    on_change: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

/// A running (or finished) offload. Cheap to clone; all clones see one job.
#[derive(Clone)]
pub struct Offload {
    inner: Arc<Inner>,
    thread: Arc<Mutex<Option<JoinHandle<()>>>>,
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

fn unique(path: &Path) -> Result<PathBuf, String> {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let suffix = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (1..10_000)
        .map(|n| path.with_file_name(format!("{stem}-{n}{suffix}")))
        .find(|p| !p.exists())
        .ok_or_else(|| format!("Could not find a free name for {} after 9 999 attempts — clear old files and try again", path.display()))
}

fn part_path(final_path: &Path) -> PathBuf {
    let mut name = final_path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    final_path.with_file_name(name)
}

impl Offload {
    pub fn new(camera_id: &str, camera_name: &str, model: CameraModel, env: Environment) -> Self {
        let steps = STEPS.iter().map(|(key, label)| Step { key, label, status: "pending", detail: String::new() }).collect();
        Self {
            inner: Arc::new(Inner {
                camera_id: camera_id.into(),
                camera_name: camera_name.into(),
                model,
                env,
                started_at: now(),
                state: Mutex::new(State {
                    phase: "starting",
                    error: None,
                    steps,
                    files: Vec::new(),
                    wifi_ssid: None,
                    manual_password: None,
                    log: Vec::new(),
                    finished_at: None,
                    rate: 0.0,
                    rate_mark: None,
                    paused: false,
                    chosen: false,
                    queue_closed: false,
                    battery_percent: None,
                    low_battery_warning: false,
                }),
                cancel: AtomicBool::new(false),
                timing: Mutex::new(Timing::default()),
                ledger: Mutex::new(LedgerCache::default()),
                on_change: Mutex::new(None),
            }),
            thread: Arc::new(Mutex::new(None)),
        }
    }

    /// Call `notify` whenever a step or the phase changes. Set before `start`.
    pub fn on_change(&self, notify: impl Fn() + Send + Sync + 'static) {
        *self.inner.on_change.lock().unwrap() = Some(Box::new(notify));
    }

    pub fn start(&self) {
        if let Some(path) = &self.inner.env.log_file {
            if let Some(dir) = path.parent() {
                let _ = fs::create_dir_all(dir);
            }
            let _ = fs::write(path, format!(
                "Offload {} · {} · {} ({})\n",
                env!("CARGO_PKG_VERSION"), std::env::consts::OS, self.inner.camera_name, self.inner.model.name
            ));
        }
        let job = self.clone();
        *self.thread.lock().unwrap() = Some(std::thread::spawn(move || job.run()));
    }

    pub fn cancel(&self) {
        self.inner.cancel.store(true, Ordering::SeqCst);
    }

    pub fn join(&self) {
        if let Some(handle) = self.thread.lock().unwrap().take() {
            let _ = handle.join();
        }
    }

    pub fn finished(&self) -> bool {
        matches!(self.inner.state.lock().unwrap().phase, "done" | "error" | "cancelled")
    }

    /// While choosing: copy these files (by camera path), leave the rest.
    pub fn select(&self, paths: &[String]) -> Result<usize, String> {
        let mut st = self.inner.state.lock().unwrap();
        if st.phase != "choosing" || st.chosen {
            return Err("not waiting for a choice".into());
        }
        let mut count = 0;
        for f in st.files.iter_mut() {
            if matches!(f.status, Status::Queued | Status::Unselected) {
                let wanted = paths.contains(&f.media.remote_path());
                f.status = if wanted { Status::Queued } else { Status::Unselected };
                count += wanted as usize;
            }
        }
        st.chosen = true;
        Ok(count)
    }

    /// Stop one file: a waiting one is dropped, the one copying stops mid-way
    /// and keeps its .part, so resuming carries on from the last byte.
    pub fn stop_file(&self, path: &str) -> bool {
        let mut st = self.inner.state.lock().unwrap();
        let Some(f) = st.files.iter_mut().find(|f| f.media.remote_path() == path) else { return false };
        match f.status {
            Status::Queued => {
                f.status = Status::Stopped;
                true
            }
            Status::Copying => {
                f.stop_requested = true;
                true
            }
            _ => false,
        }
    }

    /// Put a stopped or left-out file back in the queue while the camera is connected.
    pub fn resume_file(&self, path: &str) -> bool {
        let mut st = self.inner.state.lock().unwrap();
        if st.phase != "copying" || st.queue_closed {
            return false;
        }
        let Some(f) = st.files.iter_mut().find(|f| f.media.remote_path() == path) else { return false };
        if !matches!(f.status, Status::Stopped | Status::Unselected | Status::Error) {
            return false;
        }
        f.status = Status::Queued;
        f.error = None;
        f.stop_requested = false;
        true
    }

    /// Pause the whole copy; the current file keeps its bytes.
    pub fn pause(&self) -> Result<(), String> {
        let mut st = self.inner.state.lock().unwrap();
        if st.phase != "copying" {
            return Err("Nothing is copying.".into());
        }
        st.paused = true;
        st.rate = 0.0;
        drop(st);
        self.log("paused by you");
        Ok(())
    }

    pub fn resume(&self) -> Result<(), String> {
        let mut st = self.inner.state.lock().unwrap();
        if st.phase != "copying" {
            return Err("Nothing to resume.".into());
        }
        st.paused = false;
        st.rate_mark = None;
        drop(st);
        self.log("resumed");
        Ok(())
    }

    pub fn snapshot(&self) -> Value {
        let st = self.inner.state.lock().unwrap();
        let files: Vec<FileView> = st
            .files
            .iter()
            .map(|f| FileView { info: f.media.info(), status: f.status.as_str(), received: f.received, local: f.local.clone(), error: f.error.clone(), verified: f.verified, mirrored: f.mirrored })
            .collect();
        let wanted: Vec<&FileView> = files.iter().filter(|f| matches!(f.status, "queued" | "copying" | "done" | "error")).collect();
        let count = |s: &str| files.iter().filter(|f| f.status == s).count();
        // Whole-job time remaining, from the smoothed rate. `null` until the
        // rate settles, so the interface shows nothing rather than a wild guess.
        let total_bytes: u64 = wanted.iter().map(|f| f.info.size).sum();
        let received_bytes: u64 = wanted.iter().map(|f| f.received).sum();
        let eta_seconds: Option<u64> = (st.phase == "copying" && !st.paused && st.rate > 1.0)
            .then(|| (total_bytes.saturating_sub(received_bytes) as f64 / st.rate).round() as u64);
        json!({
            "phase": st.phase,
            "paused": st.paused,
            "error": st.error,
            "battery": st.battery_percent,
            "low_battery": st.low_battery_warning,
            "camera": {"id": self.inner.camera_id, "name": self.inner.camera_name, "model": self.inner.model.name, "verified": self.inner.model.verified},
            "steps": st.steps,
            "wifi": {"ssid": st.wifi_ssid, "password": st.manual_password},
            "totals": {
                "files": files.len(),
                "new": wanted.len(),
                "stopped": count("stopped"),
                "unselected": count("unselected"),
                "copied": count("done"),
                "skipped": count("skipped"),
                "failed": count("error"),
                "bytes": total_bytes,
                "received": received_bytes,
                "rate": st.rate.round(),
                "eta_seconds": eta_seconds,
            },
            "files": files,
            "destination": self.inner.env.destination.to_string_lossy(),
            "started_at": self.inner.started_at,
            "finished_at": st.finished_at,
            "log": st.log.iter().rev().take(120).rev().collect::<Vec<_>>(),
        })
    }

    // ---- internals --------------------------------------------------------

    pub fn log(&self, message: &str) {
        let line = format!("{} {message}", chrono_like_now());
        if let Some(path) = &self.inner.env.log_file {
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
                let _ = writeln!(f, "{line}");
            }
        }
        let mut st = self.inner.state.lock().unwrap();
        st.log.push(line);
        let excess = st.log.len().saturating_sub(400);
        st.log.drain(..excess);
    }

    fn logger(&self) -> Log {
        let job = self.clone();
        Arc::new(move |m: &str| job.log(m))
    }

    fn step(&self, key: &str, status: &'static str, detail: &str) {
        {
            let mut st = self.inner.state.lock().unwrap();
            if let Some(s) = st.steps.iter_mut().find(|s| s.key == key) {
                s.status = status;
                if !detail.is_empty() || matches!(status, "active" | "done") {
                    s.detail = detail.into();
                }
            }
        }
        self.changed();
    }

    fn set_phase(&self, phase: &'static str) {
        self.inner.state.lock().unwrap().phase = phase;
        self.changed();
    }

    /// Tell the window something it shows has changed. Called with the state
    /// lock released, so the listener can take a snapshot straight away.
    fn changed(&self) {
        if let Some(notify) = self.inner.on_change.lock().unwrap().as_ref() {
            notify();
        }
    }

    pub fn set_battery(&self, percent: u8) {
        let mut st = self.inner.state.lock().unwrap();
        st.battery_percent = Some(percent);
        st.low_battery_warning = percent < 20;
        if percent < 20 {
            st.log.push(format!("camera battery low: {percent}% (connect power if needed)"));
        }
    }

    fn check(&self) -> Result<(), Stop> {
        if self.inner.cancel.load(Ordering::SeqCst) { Err(Stop::Cancelled) } else { Ok(()) }
    }

    fn sleep(&self, d: Duration) -> Result<(), Stop> {
        let end = Instant::now() + d;
        while Instant::now() < end {
            self.check()?;
            std::thread::sleep(Duration::from_millis(50).min(end.saturating_duration_since(Instant::now())));
        }
        Ok(())
    }

    fn run(&self) {
        let mut pairing: Option<Box<dyn Pairing>> = None;
        let mut current = "pair";
        let result = (|| -> Result<(), Stop> {
            pairing = Some(self.pair()?);
            let creds = pairing.as_ref().and_then(|p| p.credentials());
            current = "wifi";
            self.join_wifi(creds)?;
            current = "list";
            self.list()?;
            if self.inner.env.choose {
                self.wait_for_choice()?;
            }
            current = "copy";
            self.copy()
        })();
        {
            let mut st = self.inner.state.lock().unwrap();
            st.finished_at = Some(now());
            st.rate = 0.0;
            st.paused = false;
        }
        self.flush_ledger();
        self.log_timing();
        match result {
            Ok(()) => {
                self.set_phase("done");
                self.log("offload finished");
            }
            Err(Stop::Cancelled) => {
                self.step(current, "error", "Cancelled");
                self.set_phase("cancelled");
                self.log("offload cancelled");
            }
            Err(Stop::Failed(message)) => {
                self.step(current, "error", &message);
                {
                    let mut st = self.inner.state.lock().unwrap();
                    st.phase = "error";
                    st.error = Some(message.clone());
                }
                self.changed();
                self.log(&format!("error: {message}"));
            }
        }
        if let Some(mut source) = self.take_source() {
            source.close();
        }
        if let Some(mut p) = pairing {
            p.close();
        }
    }

    fn pair(&self) -> Result<Box<dyn Pairing>, Stop> {
        self.set_phase("pairing");
        self.step("pair", "active", &format!("Connecting to {}…", self.inner.camera_name));
        let job = self.clone();
        let on_event: EventFn = Arc::new(move |name: &str| {
            match name {
                "connected" => job.step("pair", "active", "Connected. Asking the camera to pair…"),
                "approve" => {
                    job.set_phase("approve");
                    job.step("pair", "active", "Tap ✓ on the camera screen to allow this computer.");
                }
                "paired" => {
                    job.set_phase("pairing");
                    job.step("pair", "active", "Paired. Waking the camera's Wi-Fi…");
                }
                "not_activated" => job.step("pair", "active", "This camera has never been activated in DJI Mimo, so it has no Wi-Fi yet."),
                _ => {}
            }
            job.log(&format!("ble: {name}"));
        });
        let mut pairing = (self.inner.env.pairing)(&self.inner.camera_id, on_event, self.logger());
        pairing.start();
        let deadline = Instant::now() + self.inner.env.pair_timeout;
        let creds = loop {
            if let Err(stop) = self.check() {
                pairing.close();
                return Err(stop);
            }
            if let Some(creds) = pairing.credentials() {
                break creds;
            }
            if let Some(error) = pairing.error() {
                pairing.close();
                return Err(Stop::Failed(error));
            }
            if Instant::now() >= deadline {
                pairing.close();
                return Err(Stop::Failed("The camera did not hand over its Wi-Fi details in time.".into()));
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        self.inner.state.lock().unwrap().wifi_ssid = Some(creds.ssid.clone());
        self.step("pair", "done", &format!("Paired · network {}", creds.ssid));
        Ok(pairing)
    }

    fn join_wifi(&self, creds: Option<WifiCredentials>) -> Result<(), Stop> {
        let creds = creds.ok_or_else(|| Stop::Failed("No Wi-Fi details from the camera.".into()))?;
        self.set_phase("joining");
        self.step("wifi", "active", &format!("Joining {}…", creds.ssid));
        if (self.inner.env.join)(&creds, &self.logger()) {
            self.step("wifi", "done", &format!("On {}", creds.ssid));
            return Ok(());
        }
        // Could not automate it: show the details and wait for a manual join.
        {
            let mut st = self.inner.state.lock().unwrap();
            st.phase = "manual_join";
            st.manual_password = Some(creds.password.clone());
        }
        self.step("wifi", "active", &format!("Join “{}” from the Wi-Fi menu. The password is shown below.", creds.ssid));
        let deadline = Instant::now() + self.inner.env.manual_join_timeout;
        while Instant::now() < deadline {
            self.check()?;
            if (self.inner.env.reachable)() {
                self.inner.state.lock().unwrap().manual_password = None;
                self.step("wifi", "done", &format!("On {}", creds.ssid));
                return Ok(());
            }
            self.sleep(Duration::from_secs(1))?;
        }
        Err(Stop::Failed(format!("This computer never reached the camera on “{}”.", creds.ssid)))
    }

    fn take_source(&self) -> Option<Box<dyn MediaSource>> {
        SOURCES.lock().unwrap().remove(&(Arc::as_ptr(&self.inner) as usize))
    }

    fn with_source<R>(&self, f: impl FnOnce(&mut dyn MediaSource) -> R) -> Option<R> {
        let mut sources = SOURCES.lock().unwrap();
        sources.get_mut(&(Arc::as_ptr(&self.inner) as usize)).map(|s| f(s.as_mut()))
    }

    fn list(&self) -> Result<(), Stop> {
        self.set_phase("listing");
        self.step("list", "active", "Connecting to the camera's files…");
        let mut source = (self.inner.env.source)(&self.inner.model, self.logger());
        let job = self.clone();
        let media = source.open(&|| self.check(), &move |detail| job.step("list", "active", &detail));
        SOURCES.lock().unwrap().insert(Arc::as_ptr(&self.inner) as usize, source);
        let media = media?;
        let count = media.len();
        {
            let mut st = self.inner.state.lock().unwrap();
            st.files = media
                .into_iter()
                .map(|media| FileState { media, status: Status::Queued, received: 0, local: None, error: None, stop_requested: false, verified: false, mirrored: None })
                .collect();
        }
        self.mark_existing();
        let fresh = self.inner.state.lock().unwrap().files.iter().filter(|f| f.status != Status::Skipped).count();
        self.step("list", "done", &format!("{count} files on the card · {fresh} new"));
        Ok(())
    }

    fn wait_for_choice(&self) -> Result<(), Stop> {
        if !self.inner.state.lock().unwrap().files.iter().any(|f| f.status == Status::Queued) {
            return Ok(()); // nothing new: no question to ask
        }
        self.set_phase("choosing");
        self.step("copy", "active", "Choose the files to download");
        self.log("waiting for the file choice");
        while !self.inner.state.lock().unwrap().chosen {
            self.sleep(Duration::from_millis(200))?;
        }
        self.check()
    }

    // A small ledger in the destination remembers what each camera already
    // handed over, so a second connect copies only what is new. Same file and
    // format as the Python app, so both recognise each other's copies.

    /// One line for the connection log saying where the copy's time went.
    /// Logged whether the copy finished, failed or was cancelled.
    fn log_timing(&self) {
        let t = self.inner.timing.lock().unwrap();
        let Some(started) = t.copy_started else { return };
        let wall = started.elapsed().as_secs_f64();
        let between = (wall - t.file_secs - t.ledger_secs).max(0.0);
        let line = format!(
            "timing: {} files, {:.1} MB in {wall:.2}s · copying {:.2}s ({:.1} MB/s) · ledger {:.3}s in {} writes · between files {between:.2}s",
            t.files,
            mb(t.bytes),
            t.file_secs,
            if t.file_secs > 0.0 { mb(t.bytes) / t.file_secs } else { 0.0 },
            t.ledger_secs,
            t.ledger_writes,
        );
        drop(t);
        self.log(&line);
    }

    fn ledger_key(&self, media: &MediaFile) -> String {
        format!("{}|{}", self.inner.model.name, media.remote_path())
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
    fn read_ledger(&self) -> serde_json::Map<String, Value> {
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
    fn flush_ledger(&self) {
        let mut cache = self.inner.ledger.lock().unwrap();
        if cache.unsaved > 0 {
            self.save_ledger(&mut cache);
        }
    }

    /// SHA-256 of a file on disk, streamed so a 4 GB clip costs one buffer.
    /// Returns None if the file cannot be read; the copy still counts as done
    /// (the size check already passed), it is just not marked verified.
    fn sha256_of(path: &Path) -> Option<String> {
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
    fn cleanup_on_camera(&self, media: &MediaFile) {
        let ok = self.with_source(|s| s.delete(media)).unwrap_or(false);
        if ok {
            self.log(&format!("removed {} from the camera card", media.name()));
        } else {
            self.log(&format!("could not remove {} from the camera card (kept)", media.name()));
        }
    }

    fn remember(&self, media: &MediaFile, local: &Path, size: u64, checksum: Option<&str>) {
        let mut entry = json!({"local": local.to_string_lossy(), "bytes": size});
        if let Some(sum) = checksum {
            entry["sha256"] = json!(sum);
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

    fn folder_for(&self, media: &MediaFile) -> PathBuf {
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

    fn mark_existing(&self) {
        let ledger = self.read_ledger();
        let jobs: Vec<(usize, MediaFile)> = {
            let st = self.inner.state.lock().unwrap();
            st.files.iter().enumerate().map(|(i, f)| (i, f.media.clone())).collect()
        };
        let mut updates = Vec::new();
        for (i, media) in jobs {
            let entry = ledger.get(&self.ledger_key(&media));
            let mut local = match entry.and_then(|e| e["local"].as_str()) {
                Some(p) => PathBuf::from(p),
                None => self.folder_for(&media).join(safe_name(&media.name())),
            };
            if let (Some(e), false) = (entry, local.exists()) {
                // The folder was moved (or the files were): look for it here by name, sorted or not.
                let name = Path::new(e["local"].as_str().unwrap_or("")).file_name().map(|n| n.to_os_string()).unwrap_or_default();
                let candidates = [self.folder_for(&media).join(&name), self.inner.env.destination.join(&name)];
                local = candidates.iter().find(|c| c.exists()).cloned().unwrap_or_else(|| candidates[0].clone());
            }
            let size = entry.and_then(|e| e["bytes"].as_u64()).unwrap_or(media.size);
            if size > 0 && fs::metadata(&local).map(|m| m.len() == size).unwrap_or(false) {
                updates.push((i, size, local));
            }
        }
        let mut st = self.inner.state.lock().unwrap();
        for (i, size, local) in updates {
            let f = &mut st.files[i];
            f.status = Status::Skipped;
            f.received = size;
            f.media.size = size;
            f.local = Some(local.to_string_lossy().into_owned());
        }
    }

    fn copy(&self) -> Result<(), Stop> {
        self.set_phase("copying");
        self.inner.timing.lock().unwrap().copy_started = Some(Instant::now());
        if !self.inner.state.lock().unwrap().files.iter().any(|f| f.status == Status::Queued) {
            self.step("copy", "done", if self.inner.env.choose { "Nothing chosen" } else { "Nothing new to copy" });
            return Ok(());
        }
        let _ = fs::create_dir_all(&self.inner.env.destination);
        let mut handled: Vec<usize> = Vec::new();
        loop {
            self.check()?;
            self.wait_while_paused(None)?;
            // Re-read the queue each time: files can be stopped or resumed meanwhile.
            let next = {
                let mut st = self.inner.state.lock().unwrap();
                let next = st.files.iter().position(|f| f.status == Status::Queued);
                let remaining = st.files.iter().filter(|f| f.status == Status::Queued).count();
                if next.is_none() {
                    st.queue_closed = true;
                }
                next.map(|i| (i, remaining))
            };
            let Some((index, remaining)) = next else { break };
            if !handled.contains(&index) {
                handled.push(index);
            }
            let done_so_far = {
                let st = self.inner.state.lock().unwrap();
                handled.iter().filter(|&&i| st.files[i].status != Status::Queued).count()
            };
            self.ensure_space(index, remaining)?;
            let name = self.inner.state.lock().unwrap().files[index].media.name();
            self.step("copy", "active", &format!("{} of {} · {name}", done_so_far + 1, done_so_far + remaining));
            self.download(index)?;
        }
        let (copied, failed, stopped) = {
            let st = self.inner.state.lock().unwrap();
            let count = |s: Status| handled.iter().filter(|&&i| st.files[i].status == s).count();
            (count(Status::Done), count(Status::Error), count(Status::Stopped))
        };
        let mut detail = format!("{copied} copied");
        if let Some(mirror) = &self.inner.env.mirror {
            let st = self.inner.state.lock().unwrap();
            let missed = handled.iter().filter(|&&i| st.files[i].mirrored == Some(false)).count();
            let name = mirror.file_name().map_or_else(|| mirror.display().to_string(), |n| n.to_string_lossy().into_owned());
            if missed > 0 {
                detail.push_str(&format!(" · {missed} not copied to {name}"));
            } else if copied > 0 {
                detail.push_str(&format!(" · also on {name}"));
            }
        }
        if stopped > 0 {
            detail.push_str(&format!(" · {stopped} stopped"));
        }
        if failed > 0 {
            self.step("copy", "error", &format!("{detail} · {failed} failed (connect again to retry)"));
        } else if stopped > 0 {
            self.step("copy", "done", &detail);
        } else {
            self.step("copy", "done", &format!("{detail} to {}", self.inner.env.destination.display()));
        }
        Ok(())
    }

    /// Save a second copy of a finished file in the mirror folder, at the same
    /// place relative to the destination. Written to `.part` first and renamed,
    /// so a pulled drive never leaves a file that looks whole.
    fn mirror_one(&self, saved: &Path) -> bool {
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
                target = unique(&target).map_err(std::io::Error::other)?; // never overwrite what is already on the drive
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

    /// Stop cleanly before a file that would fill the disk. Files already
    /// copied stay, and the ledger means the next connect carries on from here.
    fn ensure_space(&self, index: usize, remaining: usize) -> Result<(), Stop> {
        let media = self.inner.state.lock().unwrap().files[index].media.clone();
        let free = (self.inner.env.free_space)(&self.inner.env.destination);
        let part = part_path(&self.folder_for(&media).join(safe_name(&media.name())));
        let already = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let needed = media.size.saturating_sub(already) + self.inner.env.reserve_bytes;
        if free < needed {
            let gib = (1u64 << 30) as f64;
            return Err(Stop::Failed(format!(
                "Not enough disk space: {} needs {:.1} GB and {:.1} GB is free (keeping {:.0} GB spare). {remaining} file(s) left on the camera; free some space and connect again.",
                media.name(),
                media.size as f64 / gib,
                free as f64 / gib,
                self.inner.env.reserve_bytes as f64 / gib
            )));
        }
        Ok(())
    }

    /// Block while the job is paused. With a file index, a Stop on that file ends the wait.
    fn wait_while_paused(&self, index: Option<usize>) -> Result<bool, Stop> {
        loop {
            self.check()?;
            {
                let st = self.inner.state.lock().unwrap();
                if let Some(i) = index {
                    if st.files[i].stop_requested {
                        return Ok(true);
                    }
                }
                if !st.paused {
                    return Ok(false);
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn file_stopped(&self, index: usize) -> bool {
        self.inner.state.lock().unwrap().files[index].stop_requested
    }

    fn download(&self, index: usize) -> Result<(), Stop> {
        let mut media = self.inner.state.lock().unwrap().files[index].media.clone();
        let (host, port) = (self.inner.env.http_host.clone(), self.inner.env.http_port);
        self.with_source(|s| s.prepare(&mut media, &host, port));
        let folder = self.folder_for(&media);
        let _ = fs::create_dir_all(&folder); // created on first use, reused after
        let mut final_path = folder.join(safe_name(&media.name()));
        let part = part_path(&final_path);
        let loose = self.inner.env.destination.join(part.file_name().unwrap_or_default());
        if loose != part && loose.exists() && !part.exists() {
            let _ = fs::rename(&loose, &part); // a transfer started before sorting was on: resume it here
        }
        let started = Instant::now();
        {
            let mut st = self.inner.state.lock().unwrap();
            let f = &mut st.files[index];
            f.status = Status::Copying;
            f.stop_requested = false;
            f.media.storage = media.storage;
        }
        let display_name = media.name();
        let stopped = |job: &Self, received: u64| -> Result<(), Stop> {
            let mut st = job.inner.state.lock().unwrap();
            let f = &mut st.files[index];
            f.status = Status::Stopped;
            f.stop_requested = false;
            drop(st);
            job.log(&format!("{display_name}: stopped at {received} bytes; resume picks up from there"));
            Ok(())
        };
        let attempts = 6;
        let mut stalls = 0;
        let log = self.logger();
        while stalls < attempts {
            self.check()?;
            if self.wait_while_paused(Some(index))? || self.file_stopped(index) {
                let got = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                return stopped(self, got);
            }
            let mut offset = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
            let path = self.with_source(|s| s.path(&media)).unwrap_or_default();
            // Hash the bytes as they arrive so the file can be checked against
            // what the camera actually sent. Only a download that starts at byte 0
            // can produce a whole-file digest, so a resumed attempt leaves this
            // None and the copy is recorded without a verification claim.
            let mut whole_file_digest: Option<String> = None;
            let attempt = (|| -> Result<Option<u64>, String> {
                let mut resp = http::get(&host, port, &path, offset).map_err(|e| e.to_string())?;
                if resp.status == 404 && offset == 0 && self.with_source(|s| s.on_not_found(&mut media, &log)).unwrap_or(false) {
                    self.inner.state.lock().unwrap().files[index].media.storage = media.storage;
                    return Ok(None); // try the other store
                }
                if resp.status != 200 && resp.status != 206 {
                    return Err(format!("HTTP {}", resp.status));
                }
                if offset > 0 && resp.status == 200 {
                    offset = 0; // range ignored: the body starts at byte 0, so start over
                }
                if let Some(len) = resp.content_length {
                    media.size = offset + len;
                    self.inner.state.lock().unwrap().files[index].media.size = media.size;
                }
                let mut out = OpenOptions::new().create(true).write(true).truncate(offset == 0).open(&part).map_err(|e| e.to_string())?;
                out.set_len(offset).map_err(|e| e.to_string())?;
                out.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
                let mut received = offset;
                // offset is final here (the range-ignored fixup above may reset it).
                let mut hasher = (self.inner.env.verify_checksum && offset == 0).then(<sha2::Sha256 as sha2::Digest>::new);
                let mut buf = vec![0u8; 256 * 1024];
                loop {
                    if self.check().is_err() {
                        return Err("cancelled".into());
                    }
                    if self.file_stopped(index) {
                        return Ok(Some(u64::MAX)); // stopped mid-file
                    }
                    if self.inner.state.lock().unwrap().paused {
                        // Hold here; if the camera drops the idle connection, the read fails and we resume by Range.
                        match self.wait_while_paused(Some(index)) {
                            Ok(true) => return Ok(Some(u64::MAX)),
                            Ok(false) => {}
                            Err(_) => return Err("cancelled".into()),
                        }
                    }
                    let n = resp.read_chunk(&mut buf).map_err(|e| e.to_string())?;
                    if n == 0 {
                        break;
                    }
                    out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                    if let Some(h) = hasher.as_mut() {
                        sha2::Digest::update(h, &buf[..n]);
                    }
                    received += n as u64;
                    self.inner.state.lock().unwrap().files[index].received = received;
                    self.tick_rate();
                }
                if media.size > 0 && received < media.size {
                    return Err(format!("connection ended at {received} of {} bytes", media.size));
                }
                if let Some(h) = hasher.take() {
                    // Flush before reading back, then compare the stream we received
                    // with the bytes that actually reached the disk.
                    out.flush().map_err(|e| e.to_string())?;
                    drop(out);
                    let from_camera = format!("{:x}", sha2::Digest::finalize(h));
                    match Self::sha256_of(&part) {
                        Some(on_disk) if on_disk == from_camera => whole_file_digest = Some(on_disk),
                        Some(_) => {
                            // The saved bytes are not the bytes that arrived. Throw the
                            // file away so the retry starts clean instead of resuming
                            // on top of something we know is wrong.
                            let _ = fs::remove_file(&part);
                            return Err("what was saved does not match what the camera sent".into());
                        }
                        // Unreadable right after writing it: record nothing, claim nothing.
                        None => {}
                    }
                }
                Ok(Some(received))
            })();
            match attempt {
                Ok(None) => continue,
                Ok(Some(u64::MAX)) => {
                    let got = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                    return stopped(self, got);
                }
                Ok(Some(received)) => {
                    if final_path.exists() {
                        // same name, different file: never overwrite — fail loudly if we run out of slots
                        final_path = match unique(&final_path) {
                            Ok(p) => p,
                            Err(e) => return Err(Stop::Failed(e)),
                        };
                    }
                    if let Err(e) = fs::rename(&part, &final_path) {
                        return Err(Stop::Failed(format!("Could not save {}: {e}", media.name())));
                    }
                    {
                        let mut st = self.inner.state.lock().unwrap();
                        let f = &mut st.files[index];
                        f.status = Status::Done;
                        f.local = Some(final_path.to_string_lossy().into_owned());
                        f.received = received;
                        if f.media.size == 0 {
                            f.media.size = received;
                        }
                    }
                    let secs = started.elapsed().as_secs_f64();
                    {
                        let mut t = self.inner.timing.lock().unwrap();
                        t.files += 1;
                        t.bytes += received;
                        t.file_secs += secs;
                    }
                    self.log(&format!(
                        "copied {} ({received} bytes) in {secs:.2}s · {:.1} MB/s",
                        media.name(),
                        if secs > 0.0 { mb(received) / secs } else { 0.0 }
                    ));
                    // `whole_file_digest` is set only when the bytes received were
                    // hashed end to end and matched the file on disk, so it is proof
                    // rather than a label. A resumed copy cannot produce one; it is
                    // recorded as copied, not as verified.
                    if let Some(hex) = &whole_file_digest {
                        self.inner.state.lock().unwrap().files[index].verified = true;
                        self.log(&format!("verified {} sha256 {}", media.name(), &hex[..16]));
                    } else if self.inner.env.verify_checksum {
                        self.log(&format!("{} was resumed, so it could not be checked end to end", media.name()));
                    }
                    self.remember(&media, &final_path, received, whole_file_digest.as_deref());
                    if self.inner.env.mirror.is_some() {
                        let ok = self.mirror_one(&final_path);
                        self.inner.state.lock().unwrap().files[index].mirrored = Some(ok);
                    }
                    // Cleanup is opt-in, and when verification is on it only ever runs
                    // on a copy that was actually proved whole.
                    let safe_to_remove = if self.inner.env.verify_checksum { whole_file_digest.is_some() } else { true };
                    if self.inner.env.cleanup_after_copy && safe_to_remove {
                        self.cleanup_on_camera(&media);
                    }
                    return Ok(());
                }
                Err(e) if e == "cancelled" => return Err(Stop::Cancelled),
                Err(e) => {
                    let now_size = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                    if now_size > offset {
                        // The camera cut a long transfer mid-way; pick up from here at once.
                        self.log(&format!("{}: cut at {now_size} bytes ({e}); resuming", media.name()));
                    } else {
                        stalls += 1;
                        self.log(&format!("{}: attempt failed ({e}); retry {stalls} of {attempts}", media.name()));
                        self.sleep(Duration::from_secs_f64((0.5 * 2f64.powi(stalls)).min(8.0)))?;
                    }
                }
            }
        }
        let mut st = self.inner.state.lock().unwrap();
        let f = &mut st.files[index];
        f.status = Status::Error;
        f.error = Some("The camera kept dropping this file.".into());
        Ok(())
    }

    fn tick_rate(&self) {
        let now = Instant::now();
        let mut st = self.inner.state.lock().unwrap();
        let total: u64 = st.files.iter().filter(|f| matches!(f.status, Status::Copying | Status::Done)).map(|f| f.received).sum();
        match st.rate_mark {
            None => st.rate_mark = Some((now, total)),
            Some((mark, bytes)) => {
                let secs = now.duration_since(mark).as_secs_f64();
                if secs >= 1.0 {
                    st.rate = 0.7 * st.rate + 0.3 * (total.saturating_sub(bytes) as f64 / secs);
                    st.rate_mark = Some((now, total));
                }
            }
        }
    }
}

// The open media source per job, kept outside the job's lock so a long
// listing or keep-alive never blocks the interface's polling.
static SOURCES: std::sync::LazyLock<Mutex<HashMap<usize, Box<dyn MediaSource>>>> = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

/// `HH:MM:SS` in local time, without pulling in a date library.
fn chrono_like_now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let offset = local_offset_secs();
    let t = (secs as i64 + offset).rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", t / 3600, (t / 60) % 60, t % 60)
}

#[cfg(unix)]
fn local_offset_secs() -> i64 {
    // SAFETY: localtime_r only reads `now` and writes the tm we own.
    unsafe {
        let now = libc_time();
        let mut tm: Tm = std::mem::zeroed();
        localtime_r(&now, &mut tm);
        tm.tm_gmtoff
    }
}

#[cfg(not(unix))]
fn local_offset_secs() -> i64 {
    0
}

#[cfg(unix)]
#[repr(C)]
struct Tm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
    tm_gmtoff: i64,
    tm_zone: *const i8,
}

#[cfg(unix)]
extern "C" {
    fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
    fn time(t: *mut i64) -> i64;
}

#[cfg(unix)]
unsafe fn libc_time() -> i64 {
    time(std::ptr::null_mut())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_names_match_python() {
        for (name, expected) in [
            ("DJI_0001.MP4", "DJI_0001.MP4"),
            ("../../etc/passwd", "passwd"),
            ("a b/c?d.MP4", "c_d.MP4"),
            ("..", "camera-file-9d891e731f"),
            (".hidden.MP4", "hidden.MP4"),
        ] {
            assert_eq!(safe_name(name), expected, "{name}");
        }
    }

    #[test]
    fn quote_keeps_slashes() {
        assert_eq!(quote_path("DCIM/DJI_001/A B.MP4"), "DCIM/DJI_001/A%20B.MP4");
    }

    #[test]
    fn unique_adds_a_number() {
        let dir = std::env::temp_dir().join(format!("offload-unique-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let a = dir.join("clip.MP4");
        fs::write(&a, b"x").unwrap();
        assert_eq!(unique(&a).unwrap(), dir.join("clip-1.MP4"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
