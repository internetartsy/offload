//! The transfer job end to end against a stand-in GoPro (Open GoPro HTTP on
//! localhost). Same job, same rules as DJI: nothing overwritten, resume after a
//! cut, a fresh copy when Range is ignored, folders by quality and by day.
//! The Bluetooth half is the shared FakePairing; the GoPro radio code has not
//! run against a camera yet.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use offload_core::camera::gopro::GoProSource;
use offload_core::camera::job::{Environment, Offload, SortMode, LEDGER};
use offload_core::camera::models::CameraModel;
use serde_json::Value;
#[path = "support/simulator.rs"]
mod simulator;
#[path = "support/gopro_sim.rs"]
mod gopro_sim;
use gopro_sim::{FakeGoPro, CARD};
use simulator::FakePairing;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("offload-gopro-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn env(cam: &Arc<FakeGoPro>, dest: &Path, sort: SortMode) -> Environment {
    let port = cam.port;
    Environment {
        destination: dest.to_path_buf(),
        pairing: Box::new(|_address, on_event, _log| Box::new(FakePairing::new(on_event, Duration::from_millis(50)))),
        join: Box::new(|_creds, _log| true),
        reachable: Box::new(|| true),
        source: Box::new(move |_model, log| {
            let mut s = GoProSource::new("127.0.0.1", port, log);
            s.keep_alive_every = Duration::from_millis(200);
            Box::new(s)
        }),
        // Deliberately wrong: a GoPro source must name its own address.
        http_host: "127.0.0.1".into(),
        http_port: 9,
        free_space: Box::new(|_| 1 << 40),
        pair_timeout: Duration::from_secs(30),
        reserve_bytes: 0,
        sort_mode: sort,
        verify_checksum: true,
        cleanup_after_copy: false,
        manual_join_timeout: Duration::from_secs(5),
        choose: false,
        log_file: None,
        mirror: None,
        free_cap: None,
        rejoin: Box::new(|_| {}),
        parallel: offload_core::camera::job::Parallel::OFF,
    }
}

fn run(env: Environment) -> Value {
    let job = Offload::new("gopro-demo", "HERO13 Black", CameraModel::gopro("HERO13 Black"), env);
    job.start();
    job.join();
    job.snapshot()
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let p = entry.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

fn saved(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = walk(dir)
        .iter()
        .filter(|p| p.file_name().is_some_and(|n| n != LEDGER))
        .map(|p| p.strip_prefix(dir).unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_gopro_card_is_copied_whole_and_sorted_by_quality() {
    let cam = FakeGoPro::start(300_000, None, false).unwrap();
    let dest = temp("quality");
    let snap = run(env(&cam, &dest, SortMode::ByQuality));
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    let names = saved(&dest);
    assert_eq!(names.len(), CARD.len(), "{names:?}");
    // The video's frame size and rate came from /gopro/media/info.
    assert!(names.iter().any(|n| n.starts_with("4K 60fps Landscape") && n.ends_with("GX010042.MP4")), "{names:?}");
    // The burst was expanded and its missing member was never asked for.
    assert!(names.iter().any(|n| n.ends_with("G0010047.JPG")) && !names.iter().any(|n| n.contains("G0010046")));
    // Byte for byte what the camera holds, and checked.
    for (remote, _) in CARD {
        let file = walk(&dest).into_iter().find(|p| p.ends_with(remote.rsplit('/').next().unwrap())).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), cam.content(remote), "{remote}");
    }
    let files = snap["files"].as_array().unwrap();
    assert!(files.iter().all(|f| f["verified"] == true), "every whole copy is checked");
    assert!(cam.keep_alives.load(Ordering::SeqCst) >= 1, "the source kept the camera awake");
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn a_second_run_skips_what_is_saved_and_overwrites_nothing() {
    let cam = FakeGoPro::start(50_000, None, false).unwrap();
    let dest = temp("again");
    assert_eq!(run(env(&cam, &dest, SortMode::Flat))["phase"], "done");
    let again = run(env(&cam, &dest, SortMode::Flat));
    assert_eq!(again["totals"]["skipped"], CARD.len() as u64, "{}", again["totals"]);
    assert_eq!(saved(&dest).len(), CARD.len(), "no -1 copies of the same clip");
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn a_cut_download_resumes_and_is_saved_whole() {
    let cam = FakeGoPro::start(400_000, Some(150_000), false).unwrap();
    let dest = temp("resume");
    let snap = run(env(&cam, &dest, SortMode::Flat));
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    for (remote, _) in CARD {
        let name = remote.rsplit('/').next().unwrap();
        assert_eq!(std::fs::read(dest.join(name)).unwrap(), cam.content(remote), "{name}");
    }
    // A resumed copy can't be hashed whole, so it is never claimed as verified.
    assert!(snap["files"].as_array().unwrap().iter().all(|f| f["verified"] == false));
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn a_camera_that_ignores_range_gets_a_fresh_whole_copy() {
    let cam = FakeGoPro::start(400_000, Some(150_000), true).unwrap();
    let dest = temp("norange");
    let snap = run(env(&cam, &dest, SortMode::Flat));
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    for (remote, _) in CARD {
        let name = remote.rsplit('/').next().unwrap();
        assert_eq!(std::fs::read(dest.join(name)).unwrap(), cam.content(remote), "{name}: no doubled bytes");
    }
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn gopro_clips_go_into_day_folders_by_their_recorded_time() {
    let cam = FakeGoPro::start(20_000, None, false).unwrap();
    let dest = temp("byday");
    assert_eq!(run(env(&cam, &dest, SortMode::ByDate))["phase"], "done");
    // 1_700_000_100 … 300 are all 2023-11-14 (UTC, the camera's clock).
    assert!(saved(&dest).iter().all(|n| n.starts_with("2023-11-14")), "{:?}", saved(&dest));
    std::fs::remove_dir_all(&dest).unwrap();
}
