//! How much Offload has copied, from which camera, read from the ledger in
//! each save folder (`.osmorelay-copied.json`, keyed `"Camera|remote/path"`,
//! valued `{"local", "bytes", "sha256"?, "blake3"?}`).
//!
//! This is what Offload *copied*, not what is on disk now: a clip moved or
//! deleted afterwards still counts. The ledger has no copy date, so the
//! timeline is by the month the clip was *shot*, read from the camera's own
//! filename the same way the day folders are.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{json, Map, Value};

use super::job::LEDGER;
use super::manifest::MediaFile;
use super::places::display_path;

#[derive(Default, Clone, Copy)]
struct Tally {
    files: u64,
    bytes: u64,
}

impl Tally {
    fn add(&mut self, bytes: u64) {
        self.files += 1;
        self.bytes += bytes;
    }
    fn json(self) -> Value {
        json!({"files": self.files, "bytes": self.bytes})
    }
}

/// `"2026-10"` for a clip shot in October 2026, or `None` when the camera's
/// filename carries no date.
fn shot_month(remote_path: &str) -> Option<String> {
    let media = MediaFile { path: remote_path.to_string(), ..Default::default() };
    media.shoot_date().map(|day| day[..7].to_string())
}

/// One folder's ledger, or why it could not be read.
pub(crate) enum Ledger {
    Entries(Map<String, Value>),
    /// The folder exists but Offload has never copied into it.
    Empty,
    /// The ledger is there but is not the JSON object it should be.
    Unreadable,
}

pub(crate) fn read_ledger(folder: &Path) -> Ledger {
    let Ok(text) = std::fs::read_to_string(folder.join(LEDGER)) else { return Ledger::Empty };
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(map)) if map.is_empty() => Ledger::Empty,
        Ok(Value::Object(map)) => Ledger::Entries(map),
        _ => Ledger::Unreadable,
    }
}

/// Fold the ledgers of `folders` (path, reachable now) into totals per camera,
/// per folder and per shoot month. A folder that is not reachable — a drive
/// that is not connected — is listed as such rather than silently skipped,
/// so the person knows the totals leave it out.
pub fn summarise(folders: &[(String, bool)]) -> Value {
    let mut total = Tally::default();
    let mut cameras: BTreeMap<String, (Tally, BTreeMap<String, Tally>, Tally, usize)> = BTreeMap::new();
    let mut folder_rows = Vec::new();

    for (path, available) in folders {
        let dir = Path::new(path);
        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
        let base = json!({"path": path, "display": display_path(dir), "name": name});
        let row = |status: &str, folder: Tally, by_camera: Vec<Value>| {
            let mut r = base.clone();
            r["status"] = json!(status);
            r["files"] = json!(folder.files);
            r["bytes"] = json!(folder.bytes);
            r["cameras"] = json!(by_camera);
            r
        };

        if !available {
            folder_rows.push(row("unavailable", Tally::default(), vec![]));
            continue;
        }
        let entries = match read_ledger(dir) {
            Ledger::Entries(map) => map,
            Ledger::Empty => continue, // nothing copied here yet; nothing to report
            Ledger::Unreadable => {
                folder_rows.push(row("unreadable", Tally::default(), vec![]));
                continue;
            }
        };

        let mut folder = Tally::default();
        let mut here: BTreeMap<String, Tally> = BTreeMap::new();
        for (key, entry) in &entries {
            let (camera, remote) = key.split_once('|').unwrap_or(("Unknown camera", key.as_str()));
            let bytes = entry.get("bytes").and_then(Value::as_u64).unwrap_or(0);
            folder.add(bytes);
            total.add(bytes);
            here.entry(camera.to_string()).or_default().add(bytes);

            let cam = cameras.entry(camera.to_string()).or_default();
            cam.0.add(bytes);
            match shot_month(remote) {
                Some(month) => cam.1.entry(month).or_default().add(bytes),
                None => cam.2.add(bytes),
            }
        }
        for camera in here.keys() {
            cameras.get_mut(camera).expect("tallied above").3 += 1;
        }
        let by_camera = here.into_iter().map(|(camera, t)| {
            let mut v = t.json();
            v["camera"] = json!(camera);
            v
        });
        let mut by_camera: Vec<Value> = by_camera.collect();
        by_camera.sort_by_key(|v| std::cmp::Reverse(v["bytes"].as_u64().unwrap_or(0)));
        folder_rows.push(row("ok", folder, by_camera));
    }

    let mut camera_rows: Vec<Value> = cameras
        .into_iter()
        .map(|(camera, (t, months, undated, folder_count))| {
            let mut v = t.json();
            v["camera"] = json!(camera);
            v["folders"] = json!(folder_count);
            // Newest month first; BTreeMap orders "YYYY-MM" oldest first.
            v["months"] = json!(months
                .into_iter()
                .rev()
                .map(|(month, m)| {
                    let mut mv = m.json();
                    mv["month"] = json!(month);
                    mv
                })
                .collect::<Vec<_>>());
            v["undated"] = undated.json();
            v
        })
        .collect();
    camera_rows.sort_by_key(|v| std::cmp::Reverse(v["bytes"].as_u64().unwrap_or(0)));

    json!({
        "total": total.json(),
        "cameras": camera_rows,
        "folders": folder_rows,
        "unavailable": folder_rows.iter().filter(|f| f["status"] == "unavailable").count(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("offload-history-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn ledger(dir: &Path, entries: &[(&str, u64)]) {
        let map: Map<String, Value> =
            entries.iter().map(|(k, b)| (k.to_string(), json!({"local": "/x", "bytes": b}))).collect();
        std::fs::write(dir.join(LEDGER), serde_json::to_string(&map).unwrap()).unwrap();
    }

    fn folder(dir: &Path, available: bool) -> (String, bool) {
        (dir.to_string_lossy().into_owned(), available)
    }

    #[test]
    fn totals_per_camera_across_folders_largest_first() {
        let a = temp("a");
        let b = temp("b");
        ledger(&a, &[
            ("Osmo Pocket 4 Pro|DCIM/DJI_001/DJI_20261012013118_0093_D.MP4", 700),
            ("Osmo Pocket 4 Pro|DCIM/DJI_001/DJI_20261009200902_0085_D.MP4", 300),
            ("Osmo Action 5 Pro|DCIM/DJI_001/DJI_20260911183950_0001_D.JPG", 50),
        ]);
        ledger(&b, &[("Osmo Pocket 4 Pro|DCIM/DJI_001/DJI_20260803100000_0002_D.MP4", 2000)]);

        let s = summarise(&[folder(&a, true), folder(&b, true)]);
        assert_eq!(s["total"], json!({"files": 4, "bytes": 3050}));
        let cams = s["cameras"].as_array().unwrap();
        assert_eq!(cams[0]["camera"], "Osmo Pocket 4 Pro");
        assert_eq!((cams[0]["files"].as_u64(), cams[0]["bytes"].as_u64(), cams[0]["folders"].as_u64()), (Some(3), Some(3000), Some(2)));
        assert_eq!(cams[1]["camera"], "Osmo Action 5 Pro");
        assert_eq!(cams[1]["folders"], 1);
        for d in [a, b] {
            std::fs::remove_dir_all(d).unwrap();
        }
    }

    #[test]
    fn months_newest_first_and_undated_kept_apart() {
        let a = temp("months");
        ledger(&a, &[
            ("Osmo Pocket 4 Pro|DCIM/DJI_001/DJI_20260803100000_0001_D.MP4", 10),
            ("Osmo Pocket 4 Pro|DCIM/DJI_001/DJI_20261012013118_0002_D.MP4", 20),
            ("Osmo Pocket 4 Pro|DCIM/DJI_001/DJI_20261009200902_0003_D.MP4", 30),
            ("Osmo Pocket 4 Pro|DCIM/100MEDIA/CLIP0001.MP4", 5),
        ]);
        let s = summarise(&[folder(&a, true)]);
        let cam = &s["cameras"][0];
        let months: Vec<(&str, u64)> =
            cam["months"].as_array().unwrap().iter().map(|m| (m["month"].as_str().unwrap(), m["bytes"].as_u64().unwrap())).collect();
        assert_eq!(months, vec![("2026-10", 50), ("2026-08", 10)]);
        assert_eq!(cam["undated"], json!({"files": 1, "bytes": 5}));
        std::fs::remove_dir_all(a).unwrap();
    }

    #[test]
    fn a_disconnected_drive_is_reported_not_dropped() {
        let home = temp("home");
        ledger(&home, &[("Osmo Pocket 4 Pro|DCIM/DJI_001/DJI_20261012013118_0093_D.MP4", 100)]);
        let drive = ("/Volumes/not-connected/osmo clips".to_string(), false);

        let s = summarise(&[folder(&home, true), drive]);
        assert_eq!(s["unavailable"], 1);
        let rows = s["folders"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1]["status"], "unavailable");
        assert_eq!(rows[1]["name"], "osmo clips");
        assert_eq!(s["total"]["bytes"], 100, "the drive's copies are unknown, not counted as zero-and-fine");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn empty_and_broken_ledgers() {
        let never = temp("never"); // no ledger: nothing copied here, not listed
        let broken = temp("broken");
        std::fs::write(broken.join(LEDGER), "not json").unwrap();
        let odd = temp("odd"); // an entry with no camera and no bytes still counts as a file
        std::fs::write(odd.join(LEDGER), r#"{"DCIM/X.MP4": {"local": "/x"}}"#).unwrap();

        let s = summarise(&[folder(&never, true), folder(&broken, true), folder(&odd, true)]);
        let statuses: Vec<&str> = s["folders"].as_array().unwrap().iter().map(|f| f["status"].as_str().unwrap()).collect();
        assert_eq!(statuses, vec!["unreadable", "ok"]);
        assert_eq!(s["cameras"][0]["camera"], "Unknown camera");
        assert_eq!(s["total"], json!({"files": 1, "bytes": 0}));
        for d in [never, broken, odd] {
            std::fs::remove_dir_all(d).unwrap();
        }
    }

    #[test]
    fn nothing_copied_anywhere() {
        let s = summarise(&[]);
        assert_eq!(s["total"], json!({"files": 0, "bytes": 0}));
        assert!(s["cameras"].as_array().unwrap().is_empty());
    }
}
