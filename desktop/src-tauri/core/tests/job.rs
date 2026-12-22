//! The Rust transfer job end to end, against the stand-in camera (UDP
//! datalink + HTTP on localhost). The same scenarios as the Python job tests
//! (desktop/tests/test_camera_offload.py), plus job-wide pause.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use offload_core::camera::job::{Environment, Offload, SortMode, LEDGER};
use offload_core::camera::models::model_by_id;
#[path = "support/simulator.rs"]
mod simulator;
use simulator::{demo_environment, FakeCamera};
use serde_json::Value;

/// SHA-256 of a file, computed independently of the engine so the test
/// checks the engine's claim rather than trusting it.
fn sha256_hex(path: &Path) -> String {
    use sha2::Digest;
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    format!("{:x}", sha2::Sha256::digest(&bytes))
}

fn blake3_hex(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    blake3::hash(&bytes).to_hex().to_string()
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("offload-job-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn env(cam: &Arc<FakeCamera>, dest: &Path, sort: bool, choose: bool) -> Environment {
    demo_environment(cam, dest.to_path_buf(), sort, choose, Duration::from_millis(50))
}

/// The same stand-in camera, with the newer folder/verify settings applied.
fn env_with(cam: &Arc<FakeCamera>, dest: &Path, mode: SortMode, verify: bool) -> Environment {
    let mut e = env(cam, dest, true, false);
    e.sort_mode = mode;
    e.verify_checksum = verify;
    e
}

fn job(env: Environment) -> Offload {
    let job = Offload::new("demo", "Demo camera", model_by_id(0x0022).unwrap(), env);
    job.start();
    job
}

fn run(env: Environment) -> Value {
    let job = job(env);
    job.join();
    job.snapshot()
}

fn wait_for(job: &Offload, what: &str, done: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let snap = job.snapshot();
        if done(&snap) {
            return snap;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}; phase {}", snap["phase"]);
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn files_named(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in walk(dir) {
        if entry.extension().is_some_and(|e| e == ext) {
            out.push(entry);
        }
    }
    out
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() { out.extend(walk(&p)) } else { out.push(p) }
        }
    }
    out
}

#[test]
fn copies_everything_resumes_cut_transfers_then_skips() {
    let cam = FakeCamera::start(150_000, Some(60_000)).unwrap(); // every first transfer is cut part-way
    let dest = temp("all");
    let first = run(env(&cam, &dest, false, false));
    assert_eq!(first["phase"], "done", "{}", first["error"]);
    assert_eq!(first["totals"]["copied"], 45);
    assert_eq!(first["totals"]["failed"], 0);
    assert!(first["steps"].as_array().unwrap().iter().all(|s| s["status"] == "done"));
    for f in first["files"].as_array().unwrap() {
        let path = f["path"].as_str().unwrap();
        let bytes = std::fs::read(dest.join(f["name"].as_str().unwrap())).unwrap();
        assert_eq!(bytes, cam.content(path), "{path}");
    }
    assert!(first["log"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().contains("resuming")));
    assert!(files_named(&dest, "part").is_empty(), "no half-written file is left");
    // The ledger keeps the Python app's format: "model|path" -> {local, bytes}.
    let ledger: Value = serde_json::from_str(&std::fs::read_to_string(dest.join(LEDGER)).unwrap()).unwrap();
    assert!(ledger.as_object().unwrap().keys().all(|k| k.starts_with("Osmo Pocket 4 Pro|DCIM/")));

    let second = run(env(&cam, &dest, false, false));
    assert_eq!(second["phase"], "done");
    assert_eq!((second["totals"]["skipped"].as_u64(), second["totals"]["copied"].as_u64()), (Some(45), Some(0)));
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn quality_folders_are_created_and_reused() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("sort");
    let snap = run(env(&cam, &dest, true, false));
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    assert_eq!(files_named(&dest, "MP4").len(), 45);
    assert!(dest.join("4K 60fps Landscape").is_dir());
    assert!(run(env(&cam, &dest, true, false))["totals"]["skipped"] == 45);
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn choosing_copies_only_the_picked_files() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("choose");
    let job = job(env(&cam, &dest, false, true));
    let snap = wait_for(&job, "choosing", |s| s["phase"] == "choosing");
    assert!(files_named(&dest, "MP4").is_empty(), "nothing moves before the choice");
    let picked: Vec<String> = snap["files"].as_array().unwrap()[..3].iter().map(|f| f["path"].as_str().unwrap().to_string()).collect();
    assert_eq!(job.select(&picked), Ok(3));
    assert!(job.select(&[]).is_err(), "a second click can't re-choose");
    job.join();
    let done = job.snapshot();
    assert_eq!(done["phase"], "done", "{}", done["error"]);
    assert_eq!((done["totals"]["copied"].as_u64(), done["totals"]["unselected"].as_u64()), (Some(3), Some(42)));
    assert_eq!(files_named(&dest, "MP4").len(), 3);
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn cancel_while_choosing() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("cancel");
    let job = job(env(&cam, &dest, false, true));
    wait_for(&job, "choosing", |s| s["phase"] == "choosing");
    job.cancel();
    job.join();
    assert_eq!(job.snapshot()["phase"], "cancelled");
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn stop_one_file_mid_copy_then_resume_it() {
    let cam = FakeCamera::start(6 * 1024 * 1024, None).unwrap(); // slow enough to stop mid-way
    let dest = temp("stop");
    let job = job(env(&cam, &dest, false, true));
    let snap = wait_for(&job, "choosing", |s| s["phase"] == "choosing");
    let files = snap["files"].as_array().unwrap();
    let (first, second) = (files[0]["path"].as_str().unwrap().to_string(), files[1]["path"].as_str().unwrap().to_string());
    job.select(&[first.clone(), second]).unwrap();
    wait_for(&job, "first file copying", |s| s["files"][0]["status"] == "copying" && s["files"][0]["received"].as_u64() > Some(0));
    assert!(job.stop_file(&first));
    let stopped = wait_for(&job, "first file stopped", |s| s["files"][0]["status"] == "stopped");
    let partial = stopped["files"][0]["received"].as_u64().unwrap();
    assert!(partial > 0 && partial < 6 * 1024 * 1024);
    assert!(!files_named(&dest, "part").is_empty(), "a stopped file keeps its partial copy");
    assert!(job.resume_file(&first));
    job.join();
    let done = job.snapshot();
    assert_eq!(done["phase"], "done", "{}", done["error"]);
    assert_eq!(done["files"][0]["status"], "done");
    assert_eq!(done["files"][1]["status"], "done");
    let name = done["files"][0]["name"].as_str().unwrap();
    assert_eq!(std::fs::read(dest.join(name)).unwrap(), cam.content(&first));
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn pause_holds_the_copy_and_resume_finishes_it() {
    let cam = FakeCamera::start(6 * 1024 * 1024, None).unwrap();
    let dest = temp("pause");
    let job = job(env(&cam, &dest, false, true));
    let snap = wait_for(&job, "choosing", |s| s["phase"] == "choosing");
    let first = snap["files"][0]["path"].as_str().unwrap().to_string();
    job.select(&[first.clone()]).unwrap();
    wait_for(&job, "copying", |s| s["files"][0]["received"].as_u64() > Some(0));
    job.pause().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let a = job.snapshot();
    std::thread::sleep(Duration::from_millis(600));
    let b = job.snapshot();
    assert_eq!(a["paused"], true);
    assert_eq!(a["files"][0]["received"], b["files"][0]["received"], "no bytes move while paused");
    assert_eq!(b["phase"], "copying");
    job.resume().unwrap();
    job.join();
    let done = job.snapshot();
    assert_eq!(done["phase"], "done", "{}", done["error"]);
    assert_eq!(std::fs::read(dest.join(done["files"][0]["name"].as_str().unwrap())).unwrap(), cam.content(&first));
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn stops_cleanly_when_the_disk_would_fill() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("disk");
    let mut e = env(&cam, &dest, false, false);
    e.reserve_bytes = 1 << 30;
    e.free_space = Box::new(|_| 1 << 20); // 1 MB free, 1 GB reserve: nothing fits
    let snap = run(e);
    assert_eq!(snap["phase"], "error");
    assert!(snap["error"].as_str().unwrap().starts_with("Not enough disk space"));
    assert_eq!(snap["totals"]["copied"], 0);
    assert!(files_named(&dest, "part").is_empty());
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn moved_files_are_still_recognised() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let base = temp("moved");
    let (old, new) = (base.join("old"), base.join("new"));
    std::fs::create_dir_all(&old).unwrap();
    run(env(&cam, &old, false, false));
    std::fs::rename(&old, &new).unwrap(); // the person moves the whole folder
    let snap = run(env(&cam, &new, false, false));
    assert_eq!((snap["totals"]["skipped"].as_u64(), snap["totals"]["copied"].as_u64()), (Some(45), Some(0)));
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn waits_for_a_camera_slow_to_answer_the_media_session() {
    // Live Pocket 4 Pro: on its network well before its services answered.
    // The first handshake goes nowhere; the next one reaches the camera.
    use offload_core::camera::datalink::CameraLink;
    use offload_core::camera::job::DjiSource;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cam = FakeCamera::start(64 * 1024, None).unwrap();
    let dest = temp("slow-handshake");
    let mut e = env(&cam, &dest, false, false);
    let dead = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let (udp, poke) = (cam.udp_port, cam.poke_port);
    let opened = Arc::new(AtomicUsize::new(0));
    let seen = opened.clone();
    e.source = Box::new(move |model, log| {
        let seen = seen.clone();
        Box::new(DjiSource::new(
            model.clone(),
            Box::new(move |m, l| {
                let port = if seen.fetch_add(1, Ordering::SeqCst) == 0 { dead } else { udp };
                CameraLink::with_poke_port(port, m.tcp_poke, "127.0.0.1", poke, l)
            }),
            log,
        ))
    });
    let snap = run(e);
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    assert!(opened.load(Ordering::SeqCst) >= 2);
    assert!(!files_named(&dest, "MP4").is_empty());
}

#[test]
fn date_folders_group_a_shoot_by_day() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("bydate");
    let snap = run(env_with(&cam, &dest, SortMode::ByDate, false));
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    assert_eq!(files_named(&dest, "MP4").len(), 45);
    // Every folder created is a date, and no quality folder appears.
    let dirs: Vec<String> = std::fs::read_dir(&dest)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(!dirs.is_empty(), "the shoot should be grouped into day folders");
    for d in &dirs {
        assert!(
            d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-',
            "{d} is not a YYYY-MM-DD folder"
        );
    }
    assert!(!dest.join("4K 60fps Landscape").exists(), "quality folders are not used in this mode");
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn date_and_quality_nests_quality_inside_the_day() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("bydateq");
    let snap = run(env_with(&cam, &dest, SortMode::ByDateAndQuality, false));
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    assert_eq!(files_named(&dest, "MP4").len(), 45);
    // At least one day folder holds a quality folder holding the clips.
    let nested = std::fs::read_dir(&dest)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .any(|day| {
            std::fs::read_dir(day.path())
                .map(|inner| inner.filter_map(|e| e.ok()).any(|e| e.path().is_dir()))
                .unwrap_or(false)
        });
    assert!(nested, "expected <date>/<quality>/ nesting");
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn flat_mode_puts_every_clip_in_the_destination() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("flat");
    let snap = run(env_with(&cam, &dest, SortMode::Flat, false));
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    assert_eq!(files_named(&dest, "MP4").len(), 45);
    let subdirs = std::fs::read_dir(&dest).unwrap().filter_map(|e| e.ok()).filter(|e| e.path().is_dir()).count();
    assert_eq!(subdirs, 0, "flat mode makes no subfolders");
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn checksum_pass_marks_files_verified_and_records_the_hash() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("verify");
    let snap = run(env_with(&cam, &dest, SortMode::ByQuality, true));
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    let files = snap["files"].as_array().unwrap();
    let done: Vec<&Value> = files.iter().filter(|f| f["status"] == "done").collect();
    assert_eq!(done.len(), 45);
    assert!(done.iter().all(|f| f["verified"] == true), "every copied file should be verified");
    // The ledger's hash must be the real hash of the file that was saved,
    // not merely a well-shaped string: recompute it from disk and compare.
    let ledger: Value = serde_json::from_str(&std::fs::read_to_string(dest.join(LEDGER)).unwrap()).unwrap();
    let entries = ledger.as_object().unwrap();
    assert_eq!(entries.len(), 45);
    for (key, entry) in entries {
        let sum = entry["sha256"].as_str().unwrap_or_else(|| panic!("{key} has no sha256"));
        let saved = entry["local"].as_str().unwrap();
        assert_eq!(sum, &sha256_hex(Path::new(saved)), "{key}: the ledger hash is not the file's hash");
        // The BLAKE3 marker says this copy was checked with BLAKE3, and it too
        // must be the real hash of the saved file.
        let b3 = entry["blake3"].as_str().unwrap_or_else(|| panic!("{key} has no blake3"));
        assert_eq!(b3, &blake3_hex(Path::new(saved)), "{key}: the ledger blake3 is not the file's hash");
    }
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn without_the_checksum_pass_nothing_is_marked_verified() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("noverify");
    let snap = run(env_with(&cam, &dest, SortMode::ByQuality, false));
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    let files = snap["files"].as_array().unwrap();
    assert!(files.iter().all(|f| f["verified"] == false));
    let ledger: Value = serde_json::from_str(&std::fs::read_to_string(dest.join(LEDGER)).unwrap()).unwrap();
    assert!(ledger.as_object().unwrap().values().all(|e| e["sha256"].is_null() && e["blake3"].is_null()));
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn cleanup_switched_on_still_leaves_the_card_alone() {
    // No brand implements a delete yet, so the trait default refuses and the
    // job keeps every file on the card even with cleanup switched on. This
    // guards the "footage is the person's data" rule against a half-built
    // delete path: the copy must still finish, and the card must be untouched.
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("cleanup");
    let mut e = env_with(&cam, &dest, SortMode::ByQuality, true);
    e.cleanup_after_copy = true;
    let snap = run(e);
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    assert_eq!(files_named(&dest, "MP4").len(), 45, "the copy still completes");
    // The camera still serves every file: re-running sees them all again.
    let again = run(env_with(&cam, &dest, SortMode::ByQuality, false));
    assert_eq!(again["totals"]["skipped"], 45, "the card kept every file");
    // And the log says each one was kept rather than removed.
    let log = snap["log"].as_array().unwrap().iter().filter_map(|l| l.as_str()).collect::<Vec<_>>().join("\n");
    assert!(log.contains("could not remove"), "cleanup should report that files were kept");
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn cleanup_without_verification_never_asks_the_camera_to_delete() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("cleanup-unverified");
    let mut e = env_with(&cam, &dest, SortMode::ByQuality, false);
    e.cleanup_after_copy = true;
    let snap = run(e);
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    let log = snap["log"].as_array().unwrap().iter().filter_map(|l| l.as_str()).collect::<Vec<_>>().join("\n");
    assert!(log.contains("the copy was not verified"), "each file should be reported as kept");
    assert!(!log.contains("could not remove") && !log.contains("removed "), "the card must not even be asked");
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn a_resumed_copy_is_never_claimed_as_verified() {
    // Every first transfer is cut part-way, so each file finishes by resuming
    // from an offset. The engine only hashes a stream it saw from byte 0, so it
    // must record these as copied and refuse to call them verified rather than
    // reporting a guarantee it cannot back up.
    let cam = FakeCamera::start(150_000, Some(60_000)).unwrap();
    let dest = temp("resumeverify");
    let snap = run(env_with(&cam, &dest, SortMode::Flat, true));
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    assert_eq!(snap["totals"]["copied"], 45);
    // The bytes are still correct — resuming works; only the claim is withheld.
    for f in snap["files"].as_array().unwrap() {
        let saved = std::fs::read(dest.join(f["name"].as_str().unwrap())).unwrap();
        assert_eq!(saved, cam.content(f["path"].as_str().unwrap()));
        assert_eq!(f["verified"], false, "a resumed file must not be marked verified");
    }
    let ledger: Value = serde_json::from_str(&std::fs::read_to_string(dest.join(LEDGER)).unwrap()).unwrap();
    assert!(ledger.as_object().unwrap().values().all(|e| e["sha256"].is_null()), "no hash is recorded for a resumed copy");
    std::fs::remove_dir_all(&dest).unwrap();
}

/// The time in a DJI file name (`DJI_YYYYMMDDHHMMSS_…`), read as local time.
fn shoot_time_in(name: &str) -> Option<i64> {
    use chrono::TimeZone;
    let stamp = name.split('_').find(|s| s.len() >= 14 && s[..14].bytes().all(|b| b.is_ascii_digit()))?;
    let naive = chrono::NaiveDateTime::parse_from_str(&stamp[..14], "%Y%m%d%H%M%S").ok()?;
    chrono::Local.from_local_datetime(&naive).earliest().map(|t| t.timestamp())
}

fn modified(path: &Path) -> i64 {
    let t = std::fs::metadata(path).unwrap().modified().unwrap();
    t.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

#[test]
fn saved_clips_keep_the_cameras_shoot_time() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("shoot-time");
    let snap = run(env_with(&cam, &dest, SortMode::Flat, false));
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    let clips = files_named(&dest, "MP4");
    let mut dated = 0;
    for clip in &clips {
        let name = clip.file_name().unwrap().to_string_lossy().into_owned();
        if let Some(expected) = shoot_time_in(&name) {
            assert_eq!(modified(clip), expected, "{name}");
            dated += 1;
        }
    }
    assert!(dated > 0, "the stand-in camera's clips carry DJI dates");
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn second_folder_gets_its_own_copy_and_never_overwrites() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let (dest, ssd) = (temp("mirror-main"), temp("mirror-ssd"));
    // Something already on the drive with a clip's name must survive.
    std::fs::create_dir_all(ssd.join("4K 60fps Landscape")).unwrap();
    let mut e = env(&cam, &dest, true, false);
    e.mirror = Some(ssd.clone());
    let snap = run(e);
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    let main = files_named(&dest, "MP4");
    assert_eq!(main.len(), 45);
    for f in &main {
        let copy = ssd.join(f.strip_prefix(&dest).unwrap());
        assert_eq!(std::fs::read(&copy).unwrap(), std::fs::read(f).unwrap(), "{}", copy.display());
        assert_eq!(modified(&copy), modified(f), "the second copy keeps the shoot time: {}", copy.display());
    }
    assert!(snap["files"].as_array().unwrap().iter().all(|f| f["mirrored"] == true));
    assert!(files_named(&ssd, "part").is_empty());
    let done = snap["steps"].as_array().unwrap().iter().find(|s| s["key"] == "copy").unwrap();
    assert!(done["detail"].as_str().unwrap().contains("also on"), "{}", done["detail"]);

    // A clash on the drive gets -1, the existing file is left alone.
    let first = &main[0];
    let on_drive = ssd.join(first.strip_prefix(&dest).unwrap());
    std::fs::write(&on_drive, b"keep me").unwrap();
    std::fs::remove_file(first).unwrap();
    std::fs::remove_file(dest.join(LEDGER)).unwrap();
    let mut e = env(&cam, &dest, true, false);
    e.mirror = Some(ssd.clone());
    run(e);
    assert_eq!(std::fs::read(&on_drive).unwrap(), b"keep me");
    let stem = on_drive.file_stem().unwrap().to_string_lossy().into_owned();
    assert!(on_drive.with_file_name(format!("{stem}-1.MP4")).exists());
    std::fs::remove_dir_all(&dest).unwrap();
    std::fs::remove_dir_all(&ssd).unwrap();
}

#[test]
fn with_checks_on_every_second_copy_is_read_back() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let (dest, ssd) = (temp("mirror-check-main"), temp("mirror-check-ssd"));
    let mut e = env_with(&cam, &dest, SortMode::Flat, true);
    e.mirror = Some(ssd.clone());
    let job = job(e);
    job.join();
    let snap = job.snapshot();
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    assert!(snap["files"].as_array().unwrap().iter().all(|f| f["mirrored"] == true));
    let log: Vec<String> = snap["log"].as_array().unwrap().iter().map(|l| l.as_str().unwrap_or_default().to_string()).collect();
    assert!(log.iter().any(|l| l.contains("second copies checked: 45 of 45 match")), "{log:#?}");
    std::fs::remove_dir_all(&dest).unwrap();
    std::fs::remove_dir_all(&ssd).unwrap();
}

#[test]
fn unplugged_second_drive_is_reported_and_not_recreated() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("mirror-gone");
    let gone = std::env::temp_dir().join(format!("offload-job-unplugged-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&gone);
    let mut e = env(&cam, &dest, false, false);
    e.mirror = Some(gone.clone());
    let snap = run(e);
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    assert_eq!(snap["totals"]["copied"], 45, "the main copy is never held up");
    assert!(!gone.exists(), "a missing drive must not be created on the internal disk");
    assert!(snap["files"].as_array().unwrap().iter().all(|f| f["mirrored"] == false));
    let done = snap["steps"].as_array().unwrap().iter().find(|s| s["key"] == "copy").unwrap();
    assert!(done["detail"].as_str().unwrap().contains("45 not copied to"), "{}", done["detail"]);
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn a_watcher_hears_every_stage_without_polling() {
    // The window follows a job through `on_change` instead of polling. Every
    // phase must reach the watcher, and the last thing it hears must be the
    // finished job, or the screen would sit on a stale "copying".
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("watch");
    let job = Offload::new("demo", "Demo camera", model_by_id(0x0022).unwrap(), env_with(&cam, &dest, SortMode::ByQuality, false));
    let seen = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let (watched, heard) = (job.clone(), seen.clone());
    job.on_change(Arc::new(move || {
        // Reading the snapshot from inside the watcher must not deadlock.
        let phase = watched.snapshot()["phase"].as_str().unwrap_or("").to_string();
        let mut heard = heard.lock().unwrap();
        if heard.last() != Some(&phase) {
            heard.push(phase);
        }
    }));
    job.start();
    job.join();
    let seen = seen.lock().unwrap().clone();
    for phase in ["pairing", "joining", "listing", "copying", "done"] {
        assert!(seen.iter().any(|p| p == phase), "watcher never heard {phase}: {seen:?}");
    }
    assert_eq!(seen.last().map(String::as_str), Some("done"), "{seen:?}");
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn a_cancelled_copy_still_records_every_file_it_finished() {
    // The ledger is written in batches, so a job that ends between writes
    // must still put every finished file on disk before it stops.
    let cam = FakeCamera::start(150_000, None).unwrap();
    let dest = temp("cancelledger");
    let job = job(env(&cam, &dest, false, false));
    wait_for(&job, "a few files copied", |s| s["totals"]["copied"].as_u64().unwrap_or(0) >= 3);
    job.cancel();
    job.join();
    let snap = job.snapshot();
    assert_eq!(snap["phase"], "cancelled");
    let copied = snap["totals"]["copied"].as_u64().unwrap();
    assert!(copied >= 3 && copied < 45, "cancelled part-way, copied {copied}");
    let ledger: Value = serde_json::from_str(&std::fs::read_to_string(dest.join(LEDGER)).unwrap()).unwrap();
    assert_eq!(ledger.as_object().unwrap().len() as u64, copied, "every finished file is in the ledger on disk");
    // And the next connect skips exactly those.
    let again = run(env(&cam, &dest, false, false));
    assert_eq!(again["totals"]["skipped"].as_u64().unwrap(), copied);
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn the_window_is_told_about_every_step_and_can_read_it_at_once() {
    // Each notification takes a snapshot straight away, as the window does.
    // If one fired while the state lock was held this would deadlock, so
    // finishing at all is part of the test.
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("notify");
    let job = Offload::new("demo", "Demo camera", model_by_id(0x0022).unwrap(), env(&cam, &dest, false, false));
    let seen: Arc<std::sync::Mutex<Vec<(String, String)>>> = Arc::default();
    {
        let (seen, watcher) = (seen.clone(), job.clone());
        job.on_change(Arc::new(move || {
            let snap = watcher.snapshot();
            let active = snap["steps"].as_array().unwrap().iter().find(|s| s["status"] == "active").and_then(|s| s["key"].as_str()).unwrap_or("-").to_string();
            seen.lock().unwrap().push((snap["phase"].as_str().unwrap_or("").to_string(), active));
        }));
    }
    job.start();
    job.join();
    assert_eq!(job.snapshot()["phase"], "done");

    let seen = seen.lock().unwrap();
    for step in ["pair", "wifi", "list", "copy"] {
        assert!(seen.iter().any(|(_, active)| active == step), "never told while {step} was active: {seen:?}");
    }
    assert_eq!(seen.last().unwrap().0, "done", "the last thing the window hears about is the finish");
    std::fs::remove_dir_all(&dest).unwrap();
}

/// Not a pass/fail test: the timing for #14 in docs/PLAN.md, run by hand.
///   cargo test --release --test job ledger_cost -- --ignored --nocapture
/// The same 45-file copy as above, into a folder that already holds 20,000
/// earlier copies, the size a save folder reaches after a year or two of use.
/// Prints the job's own timing line so before and after can be compared.
#[test]
#[ignore]
fn ledger_cost_in_a_long_lived_folder() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("ledgerbench");
    let earlier: serde_json::Map<String, Value> = (0..20_000)
        .map(|i| {
            (
                format!("Osmo Action 4|DCIM/DJI_001/DJI_2025{i:010}_D.MP4"),
                serde_json::json!({"local": format!("/Volumes/Archive/2025/DJI_2025{i:010}_D.MP4"), "bytes": 500_000_000u64}),
            )
        })
        .collect();
    std::fs::write(dest.join(LEDGER), serde_json::to_string_pretty(&Value::Object(earlier)).unwrap()).unwrap();

    let snap = run(env(&cam, &dest, false, false));
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    assert_eq!(snap["totals"]["copied"], 45);
    let ledger: Value = serde_json::from_str(&std::fs::read_to_string(dest.join(LEDGER)).unwrap()).unwrap();
    assert_eq!(ledger.as_object().unwrap().len(), 20_045, "every earlier entry kept, every new one added");
    for line in snap["log"].as_array().unwrap().iter().filter_map(Value::as_str) {
        if line.contains("timing:") {
            println!("{line}");
        }
    }
    std::fs::remove_dir_all(&dest).unwrap();
}

/// Not a pass/fail test: what one window poll costs (#14 finding 4).
///   cargo test --release --test job snapshot_cost -- --ignored --nocapture
/// The job waits at "choosing" with the 45-file card listed, and is
/// snapshotted the way the window does every 400 ms.
#[test]
#[ignore]
fn snapshot_cost() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("snapbench");
    let job = job(env(&cam, &dest, false, true));
    let first = wait_for(&job, "choosing", |s| s["phase"] == "choosing");
    let files = first["files"].as_array().unwrap().len();
    let bytes = serde_json::to_vec(&first).unwrap().len();
    let n = 5_000;
    let started = Instant::now();
    for _ in 0..n {
        std::hint::black_box(serde_json::to_vec(&job.snapshot()).unwrap());
    }
    let each = started.elapsed().as_secs_f64() / n as f64;
    println!(
        "snapshot: {files} files, {bytes} bytes as JSON, {:.1} µs per poll incl. serialising ({:.2} µs per file); at 2.5 polls/s that is {:.4}% of one core",
        each * 1e6,
        each * 1e6 / files as f64,
        each * 2.5 * 100.0
    );
    job.cancel();
    job.join();
    std::fs::remove_dir_all(&dest).unwrap();
}

/// The engine asks for the person's own Wi-Fi back however a copy ends:
/// finished, cancelled, or never reaching the camera.
#[test]
fn the_previous_wifi_is_asked_for_however_the_copy_ends() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let counted = |e: &mut Environment| {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        e.rejoin = Box::new(move |_| {
            seen.fetch_add(1, Ordering::SeqCst);
        });
        calls
    };
    let cam = FakeCamera::start(40_000, None).unwrap();

    let dest = temp("rejoin-done");
    let mut e = env(&cam, &dest, false, false);
    let calls = counted(&mut e);
    assert_eq!(run(e)["phase"], "done");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    std::fs::remove_dir_all(&dest).unwrap();

    let dest = temp("rejoin-cancel");
    let mut e = env(&cam, &dest, false, true);
    let calls = counted(&mut e);
    let job = job(e);
    wait_for(&job, "choosing", |s| s["phase"] == "choosing");
    assert_eq!(calls.load(Ordering::SeqCst), 0, "not while the copy is still going");
    job.cancel();
    job.join();
    assert_eq!(job.snapshot()["phase"], "cancelled");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    std::fs::remove_dir_all(&dest).unwrap();

    let dest = temp("rejoin-fail");
    let mut e = env(&cam, &dest, false, false);
    e.join = Box::new(|_, _| false);
    e.reachable = Box::new(|| false);
    e.manual_join_timeout = Duration::from_millis(200);
    let calls = counted(&mut e);
    assert_eq!(run(e)["phase"], "error");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    std::fs::remove_dir_all(&dest).unwrap();
}

/// Big files in pieces: every byte right, checked when checks are on, and the
/// camera really served more than one range at once.
fn in_pieces(e: &mut Environment) {
    e.parallel = offload_core::camera::job::Parallel { pieces: 3, min_size: 0 };
}

#[test]
fn big_files_arrive_whole_when_fetched_in_pieces() {
    let cam = FakeCamera::start(300_000, None).unwrap();
    let dest = temp("pieces");
    let mut e = env_with(&cam, &dest, SortMode::Flat, true);
    in_pieces(&mut e);
    let snap = run(e);
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    assert_eq!(snap["totals"]["copied"], 45);
    for f in snap["files"].as_array().unwrap() {
        let path = f["path"].as_str().unwrap();
        let local = f["local"].as_str().unwrap();
        assert_eq!(std::fs::read(local).unwrap(), cam.content(path), "{path}");
        assert_eq!(f["verified"], true, "{path}: checked piece by piece and read back");
    }
    assert!(cam.most_at_once.load(std::sync::atomic::Ordering::SeqCst) >= 2, "pieces went at the same time");
    let log: Vec<&str> = snap["log"].as_array().unwrap().iter().map(|l| l.as_str().unwrap()).collect();
    // The snapshot shows only the latest 120 log lines; none of them is a fallback.
    assert!(log.iter().filter(|l| l.contains("in 3 pieces")).count() >= 30, "{log:?}");
    assert!(!log.iter().any(|l| l.contains("one stream")), "{log:?}");
    assert!(walk(&dest).iter().all(|p| !p.to_string_lossy().contains(".part")), "no piece or part file is left");
    // The ledger knows them, so a second connect copies nothing.
    let mut again = env_with(&cam, &dest, SortMode::Flat, true);
    in_pieces(&mut again);
    assert_eq!(run(again)["totals"]["skipped"], 45);
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn a_cut_piece_carries_on_as_one_stream_from_what_arrived_in_order() {
    // Every file's first GET is cut after 20 KB: with pieces, that is one of them.
    let cam = FakeCamera::start(300_000, Some(20_000)).unwrap();
    let dest = temp("piececut");
    let mut e = env_with(&cam, &dest, SortMode::Flat, false);
    in_pieces(&mut e);
    let snap = run(e);
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    assert_eq!((snap["totals"]["copied"].as_u64(), snap["totals"]["failed"].as_u64()), (Some(45), Some(0)));
    for f in snap["files"].as_array().unwrap() {
        assert_eq!(std::fs::read(f["local"].as_str().unwrap()).unwrap(), cam.content(f["path"].as_str().unwrap()));
    }
    assert!(snap["log"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().contains("carrying on as one stream")));
    assert!(walk(&dest).iter().all(|p| !p.to_string_lossy().contains(".part")));
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn a_camera_that_ignores_ranges_gets_one_stream_for_every_file() {
    let cam = FakeCamera::start(300_000, None).unwrap();
    cam.ignore_ranges.store(true, std::sync::atomic::Ordering::SeqCst);
    let dest = temp("noranges");
    let mut e = env_with(&cam, &dest, SortMode::Flat, true);
    in_pieces(&mut e);
    let snap = run(e);
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    assert_eq!(snap["totals"]["copied"], 45);
    for f in snap["files"].as_array().unwrap() {
        assert_eq!(std::fs::read(f["local"].as_str().unwrap()).unwrap(), cam.content(f["path"].as_str().unwrap()));
        assert_eq!(f["verified"], true);
    }
    let log: Vec<&str> = snap["log"].as_array().unwrap().iter().map(|l| l.as_str().unwrap()).collect();
    assert_eq!(log.iter().filter(|l| l.contains("in 3 pieces")).count(), 1, "tried once, then never again in this job");
    assert!(log.iter().any(|l| l.contains("does not send parts of a file")));
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn files_under_the_size_stay_one_stream() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("piecesmall");
    let mut e = env(&cam, &dest, false, false);
    e.parallel = offload_core::camera::job::Parallel { pieces: 3, min_size: 1 << 20 };
    let snap = run(e);
    assert_eq!(snap["phase"], "done");
    assert!(!snap["log"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().contains("pieces")));
    assert_eq!(cam.most_at_once.load(std::sync::atomic::Ordering::SeqCst), 1);
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn cancelling_mid_pieces_leaves_only_a_clean_part_file() {
    let cam = FakeCamera::start(6_000_000, None).unwrap();
    let dest = temp("piececancel");
    let mut e = env(&cam, &dest, false, false);
    in_pieces(&mut e);
    let job = job(e);
    wait_for(&job, "a file in pieces", |s| s["files"].as_array().unwrap().iter().any(|f| f["received"].as_u64().unwrap_or(0) > 0));
    job.cancel();
    job.join();
    assert_eq!(job.snapshot()["phase"], "cancelled");
    let left = walk(&dest);
    assert!(left.iter().all(|p| !p.extension().is_some_and(|x| x.to_string_lossy().parse::<u32>().is_ok())), "no piece file is left: {left:?}");
    for part in left.iter().filter(|p| p.extension().is_some_and(|x| x == "part")) {
        let name = part.file_name().unwrap().to_string_lossy().trim_end_matches(".part").to_string();
        let file = job.snapshot()["files"].as_array().unwrap().iter().find(|f| f["name"] == name.as_str()).unwrap().clone();
        let bytes = std::fs::read(part).unwrap();
        assert_eq!(&cam.content(file["path"].as_str().unwrap())[..bytes.len()], &bytes[..], "the part file is a clean start of the clip");
    }
    std::fs::remove_dir_all(&dest).unwrap();
}
