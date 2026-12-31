//! One offload job: pair → join the camera's Wi-Fi → list → choose → copy.
//!
//! The job runs on its own thread and publishes one snapshot the interface
//! polls. Files on the camera are only read, unless the person turned card
//! cleanup on and the copy was verified whole (`store::may_remove_from_card`).
//!
//! | File | Stage |
//! | --- | --- |
//! | `mod.rs` | types, `Environment`, the `Pairing` / `MediaSource` traits, the job's public API and `run` |
//! | `connect.rs` | pair over Bluetooth, join the camera's Wi-Fi |
//! | `plan.rs` | list the card, wait for a choice, skip what's saved, disk check |
//! | `transfer.rs` | fetch each file: resume, retry, pause, stop, verify |
//! | `store.rs` | names, folders, ledger, second copy, cleanup rule |
//! | `dji.rs` | the DJI `MediaSource` |
//! | `clock.rs` | local time for log lines |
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
use std::sync::{Arc, Mutex, MutexGuard};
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

mod clock;
mod pieces;
mod connect;
mod dji;
mod plan;
mod store;
mod transfer;

pub use dji::{quote_path, DjiSource, HANDSHAKE_WINDOW};
pub use store::{may_remove_from_card, safe_name};
use clock::chrono_like_now;
use store::{part_path, unique};
pub use pieces::Parallel;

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
    /// False for a camera with no Bluetooth (its Wi-Fi details are known up
    /// front), so the first step doesn't claim a pairing that never happened.
    fn over_bluetooth(&self) -> bool {
        true
    }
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
    /// Where this brand serves its files, when it isn't the environment's
    /// `http_host` / `http_port` (DJI's 192.168.2.1:80). GoPro: 10.5.5.9:8080.
    fn address(&self) -> Option<(String, u16)> {
        None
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
    /// successful, verified copy. Has no effect unless `verify_checksum` is
    /// also on: an unverified or resumed copy keeps its file on the card
    /// (`may_remove_from_card`). Default: false.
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
    /// The free plan's monthly copy cap, or `None` for a paid (or development)
    /// install, which copies without limit. When set, the job stops before
    /// starting a file once the month's count (in `dir`, see `crate::usage`)
    /// reaches `cap`, and records each finished copy toward that count.
    pub free_cap: Option<FreeCap>,
    /// Put this computer back on the Wi-Fi it was on before the camera's,
    /// once the job ends for any reason (finished, stopped, failed, or the
    /// camera dropped). Tests pass one that does nothing.
    pub rejoin: Box<dyn Fn(&Log) + Send + Sync>,
    /// Fetch big fresh files as a few byte ranges at once while the camera
    /// honours ranges; [`Parallel::OFF`] keeps every file to one stream.
    pub parallel: Parallel,
}

/// The free plan's monthly copy cap and where its count is kept
/// (`<data>/usage.json`). Absent on a paid or development install.
#[derive(Debug, Clone)]
pub struct FreeCap {
    pub cap: u32,
    pub dir: PathBuf,
}

impl FreeCap {
    /// The cap for one offload, decided on this machine with no network. A
    /// paid (or development) install has none. Otherwise this offload counts
    /// toward the free trial (`crate::usage::begin_trial`, which starts it the
    /// first time): while the trial runs there is no cap either, and after it
    /// the cap is [`crate::usage::FREE_CLIPS_PER_MONTH`] clips a month.
    pub fn for_offload(paid: bool, data_dir: &Path, now: i64) -> Option<Self> {
        if paid || crate::usage::begin_trial(data_dir, now).active {
            None
        } else {
            Some(Self { cap: crate::usage::FREE_CLIPS_PER_MONTH, dir: data_dir.to_path_buf() })
        }
    }
}

pub fn disk_free(path: &Path) -> u64 {
    let mut dir = path.to_path_buf();
    while !dir.exists() && dir.pop() {}
    fs4::available_space(&dir).unwrap_or(u64::MAX)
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
        free_cap: None,
        rejoin: Box::new(|log| {
            wifi::go_back_to_previous(&|m| log(m));
        }),
        parallel: Parallel::default(),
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
    /// Where the second copy landed, for the check after the last file.
    pub mirror_local: Option<PathBuf>,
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
    /// The free plan's monthly cap, mirrored from `env.free_cap` so the
    /// snapshot can show it; `None` on a paid or development install.
    free_cap: Option<u32>,
    /// Copies counted toward the month so far (seeded from `crate::usage` at
    /// start, then one per finished copy). Only meaningful when `free_cap` is set.
    copied_this_month: u32,
    /// Set when the job stopped before a file because the monthly cap was reached.
    capped: bool,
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

/// "1.2 GB" (decimal units, as camera and drive makers use).
pub(crate) fn size(bytes: u64) -> String {
    bytesize::ByteSize::b(bytes).display().si().to_string()
}

/// "2m 3s 456ms", to the millisecond.
pub(crate) fn took(secs: f64) -> String {
    let ms = (secs.max(0.0) * 1000.0).round();
    // Whole milliseconds, never negative, so the cast can't wrap.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let d = Duration::from_millis(ms as u64);
    if d.is_zero() { "0ms".into() } else { humantime::format_duration(d).to_string() }
}

struct Inner {
    camera_id: String,
    camera_name: String,
    model: CameraModel,
    env: Environment,
    started_at: f64,
    state: Mutex<State>,
    cancel: AtomicBool,
    /// Set once the camera answers a range with the whole file: every later
    /// file in this job goes as one stream.
    no_ranges: AtomicBool,
    timing: Mutex<Timing>,
    ledger: Mutex<LedgerCache>,
    /// Called after every change to `state` (see [`Offload::on_change`]).
    watcher: Mutex<Option<ChangeFn>>,
}

/// Told that the job's snapshot may have changed. Cheap and non-blocking:
/// it runs with no job lock held, often many times a second during a copy,
/// so a listener should only flag the change and read the snapshot later.
pub type ChangeFn = Arc<dyn Fn() + Send + Sync>;

/// The job's state, locked. Releasing it tells the watcher, so every write
/// anywhere in the job reaches the screen without the screen polling.
struct StateGuard<'a> {
    guard: Option<MutexGuard<'a, State>>,
    inner: &'a Inner,
}

impl std::ops::Deref for StateGuard<'_> {
    type Target = State;
    fn deref(&self) -> &State {
        self.guard.as_ref().unwrap()
    }
}

impl std::ops::DerefMut for StateGuard<'_> {
    fn deref_mut(&mut self) -> &mut State {
        self.guard.as_mut().unwrap()
    }
}

impl Drop for StateGuard<'_> {
    fn drop(&mut self) {
        // Unlock first, so a watcher that reads the snapshot can't deadlock.
        self.guard.take();
        let watcher = self.inner.watcher.lock().unwrap().clone();
        if let Some(changed) = watcher {
            changed();
        }
    }
}

/// A running (or finished) offload. Cheap to clone; all clones see one job.
#[derive(Clone)]
pub struct Offload {
    inner: Arc<Inner>,
    thread: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl Offload {
    pub fn new(camera_id: &str, camera_name: &str, model: CameraModel, env: Environment) -> Self {
        let steps = STEPS.iter().map(|(key, label)| Step { key, label, status: "pending", detail: String::new() }).collect();
        // Seed the free-plan counter so the cap shows (and is enforced) from
        // the first phase, not only once copying starts.
        let (free_cap, copied_this_month) = match &env.free_cap {
            Some(fc) => (Some(fc.cap), crate::usage::count(&fc.dir, crate::license::now())),
            None => (None, 0),
        };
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
                    free_cap,
                    copied_this_month,
                    capped: false,
                }),
                cancel: AtomicBool::new(false),
                no_ranges: AtomicBool::new(false),
                watcher: Mutex::new(None),
                timing: Mutex::new(Timing::default()),
                ledger: Mutex::new(LedgerCache::default()),
            }),
            thread: Arc::new(Mutex::new(None)),
        }
    }

    /// Lock the job's state for a change; the watcher hears of it on release.
    fn state(&self) -> StateGuard<'_> {
        StateGuard { guard: Some(self.inner.state.lock().unwrap()), inner: &self.inner }
    }

    /// Be told whenever the snapshot may have changed, instead of polling it.
    /// Replaces any earlier watcher. See [`ChangeFn`] for what it may do.
    pub fn on_change(&self, changed: ChangeFn) {
        *self.inner.watcher.lock().unwrap() = Some(changed);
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
        matches!(self.state().phase, "done" | "error" | "cancelled")
    }

    /// While choosing: copy these files (by camera path), leave the rest.
    pub fn select(&self, paths: &[String]) -> Result<usize, String> {
        let mut st = self.state();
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
        let mut st = self.state();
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
        let mut st = self.state();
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
        let mut st = self.state();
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
        let mut st = self.state();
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
            // The free plan's monthly allowance, for the usage meter and the
            // "Get a plan" prompt; `null` on a paid or development install.
            "limit": st.free_cap.map(|cap| json!({
                "cap": cap,
                "used": st.copied_this_month,
                "remaining": cap.saturating_sub(st.copied_this_month),
                "reached": st.capped,
            })),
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
        let mut st = self.state();
        st.log.push(line);
        let excess = st.log.len().saturating_sub(400);
        st.log.drain(..excess);
    }

    fn logger(&self) -> Log {
        let job = self.clone();
        Arc::new(move |m: &str| job.log(m))
    }

    fn step(&self, key: &str, status: &'static str, detail: &str) {
        let mut st = self.state();
        if let Some(s) = st.steps.iter_mut().find(|s| s.key == key) {
            s.status = status;
            if !detail.is_empty() || matches!(status, "active" | "done") {
                s.detail = detail.into();
            }
        }
    }

    fn set_phase(&self, phase: &'static str) {
        self.state().phase = phase;
    }

    pub fn set_battery(&self, percent: u8) {
        let mut st = self.state();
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
            let mut st = self.state();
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
                    let mut st = self.state();
                    st.phase = "error";
                    st.error = Some(message.clone());
                }
                self.log(&format!("error: {message}"));
            }
        }
        if let Some(mut source) = self.take_source() {
            source.close();
        }
        if let Some(mut p) = pairing {
            p.close();
        }
        (self.inner.env.rejoin)(&self.logger());
    }

    fn take_source(&self) -> Option<Box<dyn MediaSource>> {
        SOURCES.lock().unwrap().remove(&(Arc::as_ptr(&self.inner) as usize))
    }

    fn with_source<R>(&self, f: impl FnOnce(&mut dyn MediaSource) -> R) -> Option<R> {
        let mut sources = SOURCES.lock().unwrap();
        sources.get_mut(&(Arc::as_ptr(&self.inner) as usize)).map(|s| f(s.as_mut()))
    }

    // A small ledger in the destination remembers what each camera already
    // handed over, so a second connect copies only what is new. Same file and
    // format as the Python app, so both recognise each other's copies.

}

// The open media source per job, kept outside the job's lock so a long
// listing or keep-alive never blocks the interface's polling.
static SOURCES: std::sync::LazyLock<Mutex<HashMap<usize, Box<dyn MediaSource>>>> = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

#[cfg(test)]
mod size_tests {
    use super::{size, took};

    #[test]
    fn sizes_and_times_read_plainly() {
        assert_eq!(size(1_234_000_000), "1.2 GB");
        assert_eq!(size(512), "512 B");
        assert_eq!(took(123.4567), "2m 3s 457ms");
        assert_eq!(took(0.0), "0ms");
        assert_eq!(took(-1.0), "0ms");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_keeps_any_file_whose_copy_was_not_proved_whole() {
        assert!(!may_remove_from_card(false, None), "cleanup off");
        assert!(!may_remove_from_card(false, Some("abc")), "cleanup off, even when verified");
        assert!(!may_remove_from_card(true, None), "cleanup on but unverified or resumed copy");
        assert!(may_remove_from_card(true, Some("abc")), "cleanup on and verified");
    }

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
