//! The transfer job end to end against a stand-in Wi-Fi-only camera, once per
//! listing (Canon CCAPI, Novatek, Config.cgi). Same job, same rules as DJI and
//! GoPro: the whole card copied byte for byte and checked, folders by day from
//! the camera's own clock, a cut download resumed, a camera that ignores Range
//! given a fresh copy, a second connect copying nothing new, and only reading
//! requests ever sent to the camera.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use offload_core::camera::job::{Environment, Offload, SortMode, LEDGER};
use offload_core::camera::wifi_cam::{self, Dialect, HttpCardSource, WifiCamera, WifiPairing};
use serde_json::Value;
#[path = "support/wifi_cam_sim.rs"]
mod wifi_cam_sim;
use wifi_cam_sim::{FakeWifiCam, CARD};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("offload-wificam-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn env(cam: &Arc<FakeWifiCam>, dest: &Path, sort: SortMode) -> Environment {
    let camera = WifiCamera { dialect: cam.dialect, host: "127.0.0.1".into(), port: cam.port };
    Environment {
        destination: dest.to_path_buf(),
        pairing: Box::new(|_address, _on_event, _log| Box::new(WifiPairing::new("SJ4000_AIR_1234", "12345678"))),
        join: Box::new(|_creds, _log| true),
        reachable: Box::new(|| true),
        source: Box::new(move |_model, log| {
            let mut s = HttpCardSource::new(camera.clone(), log);
            s.list_tries = 2;
            Box::new(s)
        }),
        // Deliberately wrong: the source names its own address.
        http_host: "127.0.0.1".into(),
        http_port: 9,
        free_space: Box::new(|_| 1 << 40),
        pair_timeout: Duration::from_secs(5),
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

fn run(cam: &Arc<FakeWifiCam>, env: Environment) -> Value {
    let job = Offload::new("wifi-demo", "Wi-Fi camera", wifi_cam::model("Wi-Fi camera", cam.dialect), env);
    job.start();
    job.join();
    job.snapshot()
}

fn saved(dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { walk(&p, out) } else { out.push(p) }
        }
    }
    let mut all = Vec::new();
    walk(dir, &mut all);
    let mut names: Vec<String> = all
        .iter()
        .filter(|p| p.file_name().is_some_and(|n| n != LEDGER))
        .map(|p| p.strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/"))
        .collect();
    names.sort();
    names
}

/// The whole card, byte for byte, filed under the day each was recorded.
fn copies_whole_card(dialect: Dialect) {
    let cam = FakeWifiCam::start(dialect, 200_000, None, false);
    let dest = temp(&format!("{dialect:?}-whole"));
    let snap = run(&cam, env(&cam, &dest, SortMode::ByDate));
    assert_eq!(snap["phase"], "done", "{dialect:?}: {}", snap["error"]);
    let names = saved(&dest);
    assert_eq!(names.len(), CARD.len(), "{dialect:?}: {names:?}");
    for (name, recorded) in CARD {
        let day = &recorded[..10];
        let local = format!("{day}/{name}");
        assert!(names.contains(&local), "{dialect:?}: {local} not in {names:?}");
        assert_eq!(std::fs::read(dest.join(&local)).unwrap(), cam.content(name), "{dialect:?}: {name}");
    }
    assert!(snap["files"].as_array().unwrap().iter().all(|f| f["verified"] == true), "{dialect:?}: every copy checked");
    // No Bluetooth here, and the first step doesn't pretend otherwise.
    let pair = snap["steps"].as_array().unwrap().iter().find(|s| s["key"] == "pair").unwrap();
    assert_eq!(pair["label"], "Camera's Wi-Fi details", "{dialect:?}");
    assert_eq!(pair["detail"], "Network SJ4000_AIR_1234", "{dialect:?}");

    // A second connect finds everything already here.
    let again = run(&cam, env(&cam, &dest, SortMode::ByDate));
    assert_eq!(again["totals"]["skipped"].as_u64(), Some(CARD.len() as u64), "{dialect:?}");
    assert_eq!(saved(&dest).len(), CARD.len(), "{dialect:?}: nothing doubled");

    // Nothing but reads ever reached the camera.
    for line in cam.seen.lock().unwrap().iter() {
        assert!(line.starts_with("GET "), "{dialect:?}: {line}");
    }
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn a_novatek_card_is_copied_whole_by_day() {
    copies_whole_card(Dialect::Novatek);
}

#[test]
fn a_config_cgi_card_is_copied_whole_by_day() {
    copies_whole_card(Dialect::ConfigCgi);
}

#[test]
fn a_canon_ccapi_card_is_copied_whole_by_day_across_pages() {
    copies_whole_card(Dialect::Ccapi);
}

#[test]
fn config_cgi_videos_are_filed_by_the_frame_size_the_list_gives() {
    let cam = FakeWifiCam::start(Dialect::ConfigCgi, 50_000, None, false);
    let dest = temp("cgi-quality");
    let snap = run(&cam, env(&cam, &dest, SortMode::ByQuality));
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    let names = saved(&dest);
    assert!(names.iter().any(|n| n.starts_with("4K Landscape/") && n.ends_with(".MP4")), "{names:?}");
    std::fs::remove_dir_all(&dest).unwrap();
}

#[test]
fn a_cut_download_resumes_and_a_camera_that_ignores_range_gets_a_fresh_copy() {
    for (ignore_range, label) in [(false, "resume"), (true, "fresh")] {
        let cam = FakeWifiCam::start(Dialect::Novatek, 300_000, Some(100_000), ignore_range);
        let dest = temp(label);
        let snap = run(&cam, env(&cam, &dest, SortMode::Flat));
        assert_eq!(snap["phase"], "done", "{label}: {}", snap["error"]);
        for (name, _) in CARD {
            assert_eq!(std::fs::read(dest.join(name)).unwrap(), cam.content(name), "{label}: {name}");
        }
        std::fs::remove_dir_all(&dest).unwrap();
    }
}

#[test]
fn a_camera_that_never_lists_its_card_fails_plainly() {
    // A Novatek source pointed at a CCAPI camera: every list request is a 404.
    let cam = FakeWifiCam::start(Dialect::Ccapi, 10_000, None, false);
    let dest = temp("unlisted");
    let mut e = env(&cam, &dest, SortMode::Flat);
    let wrong = WifiCamera { dialect: Dialect::Novatek, host: "127.0.0.1".into(), port: cam.port };
    e.source = Box::new(move |_model, log| {
        let mut s = HttpCardSource::new(wrong.clone(), log);
        s.list_tries = 1;
        Box::new(s)
    });
    let snap = run(&cam, e);
    assert_eq!(snap["phase"], "error");
    assert!(snap["error"].as_str().unwrap().contains("couldn't be read"), "{}", snap["error"]);
    assert!(saved(&dest).is_empty());
    std::fs::remove_dir_all(&dest).unwrap();
}
