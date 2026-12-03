//! The Rust media-list decoder against the captured camera file lists in
//! `fixtures/osmosis/` (from the Osmosis project, MIT). The golden files are
//! the authority; the same checks the Python app ran. The Pocket 4 Pro
//! capture (`op4_45.bin`) is also the card of the tests' stand-in camera.

use std::collections::HashMap;
use std::path::PathBuf;

use offload_core::camera::manifest;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/osmosis")
}

fn sample(name: &str) -> Vec<u8> {
    let path = fixtures().join(format!("{name}.bin"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn golden(name: &str) -> Vec<Vec<String>> {
    let path = fixtures().join(format!("{name}.bin.golden.txt"));
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split('|').map(str::to_string).collect())
        .collect()
}

const CAPTURES: [&str; 5] = ["op4_45", "oa4_45", "nano_45", "op3_29", "xtra_13"];

#[test]
fn manifest_matches_osmosis_golden() {
    for name in CAPTURES {
        let files = manifest::decode(&manifest::reassemble(&sample(name), None));
        let by_name: HashMap<String, _> = files.iter().map(|f| (f.name(), f)).collect();
        let gold = golden(name);
        assert_eq!(files.len(), gold.len(), "{name}: file count");
        for row in &gold {
            let f = by_name.get(&row[0]).unwrap_or_else(|| panic!("{name}: missing {}", row[0]));
            assert_eq!(f.size, row[4].parse::<u64>().unwrap(), "{name}: size of {}", row[0]);
            let handle = u32::from_str_radix(&row[2], 16).unwrap();
            if handle != 0 {
                assert_eq!(f.handle, handle, "{name}: handle of {}", row[0]);
            }
        }
    }
}

#[test]
fn video_resolution_and_fps_match_golden() {
    for name in CAPTURES {
        let files = manifest::decode(&manifest::reassemble(&sample(name), None));
        let by_name: HashMap<String, _> = files.iter().map(|f| (f.name(), f)).collect();
        for row in golden(name).iter().filter(|r| r[1] == "MP4" || r[1] == "MOV") {
            let f = by_name[&row[0]];
            assert_eq!(f.resolution.clone().unwrap_or_default(), row[5], "{name}: resolution of {}", row[0]);
            let fps = f.fps.map(|v| format!("{v}fps")).unwrap_or_default();
            assert_eq!(fps, row[6], "{name}: fps of {}", row[0]);
        }
    }
}

#[test]
fn a_draft_from_probe_camera_reads_back_like_a_golden_file() {
    // `probe_camera --save` writes `manifest::draft_listing`; once a person has
    // checked it, it is renamed to `.golden.txt`. The layout must be one the
    // checks above can read, or a new capture could never become a test.
    let files = manifest::decode(&manifest::reassemble(&sample("nano_45"), None));
    let rows: Vec<Vec<String>> = manifest::draft_listing(&files).lines().map(|l| l.split('|').map(str::to_string).collect()).collect();
    assert_eq!(rows.len(), files.len());
    let gold = golden("nano_45");
    for row in &rows {
        let g = gold.iter().find(|g| g[0] == row[0]).unwrap_or_else(|| panic!("{} not in the golden file", row[0]));
        assert_eq!((&row[1], &row[4]), (&g[1], &g[4]), "{}", row[0]);
        // Resolution and frame rate are only read (and only checked) for videos.
        if row[1] == "MP4" || row[1] == "MOV" {
            assert_eq!((&row[5], &row[6]), (&g[5], &g[6]), "{}", row[0]);
        }
        assert_eq!(u32::from_str_radix(&row[2], 16).unwrap(), u32::from_str_radix(&g[2], 16).unwrap(), "{}", row[0]);
    }
}
