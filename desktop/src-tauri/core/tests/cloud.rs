//! Cloud backup end to end: the stand-in camera finishes a real copy, then
//! the chosen files go on to a folder destination, verified by size, with the
//! save folder's layout kept and the local copies untouched.

use std::path::{Path, PathBuf};
use std::time::Duration;

use offload_core::camera::job::{Offload, SortMode};
use offload_core::camera::models::model_by_id;
use offload_core::cloud::config::{Destination, Kind};
use offload_core::cloud::ledger::Ledger;
use offload_core::cloud::queue::{Batch, Uploader};
use offload_core::cloud::{choose, target, Selection};
#[path = "support/simulator.rs"]
mod simulator;
use serde_json::Value;
use simulator::{demo_environment, FakeCamera};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("offload-cloud-e2e-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn finished_copy(save: &Path) -> Value {
    let cam = FakeCamera::start(64 * 1024, None).unwrap();
    let mut env = demo_environment(&cam, save.to_path_buf(), true, false, Duration::from_millis(50));
    env.sort_mode = SortMode::ByQuality;
    let job = Offload::new("demo", "Demo camera", model_by_id(0x0022).unwrap(), env);
    job.start();
    job.join();
    let snap = job.snapshot();
    assert_eq!(snap["phase"], "done", "{}", snap["error"]);
    snap
}

fn folder(path: &Path) -> Destination {
    Destination { id: "nas".into(), name: "NAS".into(), kind: Kind::Folder { path: path.to_string_lossy().into() } }
}

#[test]
fn a_finished_copy_goes_on_to_the_cloud_verified() {
    let save = temp("save");
    let cloud = temp("cloud");
    let data = temp("data");
    let snap = finished_copy(&save);
    let copied = snap["totals"]["copied"].as_u64().unwrap() as usize;

    let items = choose(&snap, &Selection::default());
    assert_eq!(items.len(), copied);
    let dest = folder(&cloud);
    let up = Uploader::start(Batch::new(&dest.id, &dest.label(), items), Box::new(target::open(&dest, None).unwrap()), save.join(".cloud-queue.json"), Some(Ledger::open(&data)));
    up.join();

    let result = up.snapshot();
    assert_eq!(result["phase"], "done");
    assert_eq!(result["totals"]["uploaded"].as_u64().unwrap() as usize, copied);
    for item in result["items"].as_array().unwrap() {
        assert_eq!(item["verified"], true);
        // Same layout as the save folder, same bytes, local copy still there.
        let local = std::fs::read(item["local"].as_str().unwrap()).unwrap();
        assert_eq!(std::fs::read(cloud.join(item["remote"].as_str().unwrap())).unwrap(), local);
    }

    // Sending the session again finds everything already there.
    let again = Uploader::start(Batch::new(&dest.id, &dest.label(), choose(&snap, &Selection::default())), Box::new(target::open(&dest, None).unwrap()), save.join(".cloud-queue.json"), Some(Ledger::open(&data)));
    again.join();
    assert_eq!(again.snapshot()["totals"]["skipped"].as_u64().unwrap() as usize, copied);
}

#[test]
fn only_the_chosen_kind_of_clip_is_sent() {
    let save = temp("pick-save");
    let snap = finished_copy(&save);
    let first_category = snap["files"].as_array().unwrap().iter().find(|f| f["status"] == "done").unwrap()["category"].as_str().unwrap().to_string();
    let expected = snap["files"].as_array().unwrap().iter().filter(|f| f["status"] == "done" && f["category"] == first_category.as_str()).count();
    let items = choose(&snap, &Selection { categories: vec![first_category.clone()], ..Default::default() });
    assert_eq!(items.len(), expected);
    assert!(items.iter().all(|i| i.category == first_category && i.remote.contains(&first_category)));
}
