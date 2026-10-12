//! The Rust media-list decoder against the captured camera file lists.
//!
//! Same fixtures and checks as the Python tests (`test_manifest_matches_osmosis_golden`,
//! `test_video_resolution_and_fps_match_golden`), read in place from
//! `desktop/tests/fixtures/osmosis/` so the captures live once. The Pocket 4
//! Pro capture is `desktop/camera/demo_manifest.bin`, which the demo camera also uses.

use std::collections::HashMap;
use std::path::PathBuf;

use offload_lib::camera::manifest;

fn desktop() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../desktop")
}

fn sample(name: &str) -> Vec<u8> {
    let path = if name == "op4_45" {
        desktop().join("camera/demo_manifest.bin")
    } else {
        desktop().join(format!("tests/fixtures/osmosis/{name}.bin"))
    };
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn golden(name: &str) -> Vec<Vec<String>> {
    let path = desktop().join(format!("tests/fixtures/osmosis/{name}.bin.golden.txt"));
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
