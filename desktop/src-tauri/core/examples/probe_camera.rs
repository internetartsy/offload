//! Live check of "Read the card" from Terminal: run it while Offload holds the
//! camera's Wi-Fi (this computer on 192.168.2.x). Opens the media session,
//! switches to playback and lists the files. Read-only: nothing is copied or
//! changed.
//!
//! Usage:
//!   cargo run -p offload-core --example probe_camera
//!   cargo run -p offload-core --example probe_camera -- --save <name>
//!
//! `--save action5pro` also records the first media-list page, byte for byte,
//! to `fixtures/osmosis/action5pro.bin`, and writes what this decoder reads from
//! it to `action5pro.bin.draft.txt` beside it. The draft is *not* a golden
//! file: check its names and sizes against the clips Offload copied from that
//! camera (the saved files are the authority), then rename it to
//! `.golden.txt` and add the name to `CAPTURES` in `tests/golden.rs`.
use offload_core::camera::datalink::{CameraLink, CAMERA_IP};
use offload_core::camera::manifest;
use std::path::PathBuf;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let save = args.iter().position(|a| a == "--save").map(|i| {
        let name = args.get(i + 1).expect("--save needs a name, e.g. --save action5pro");
        assert!(name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), "use letters, digits and _ only");
        name.clone()
    });
    let identity = dirs_identity().unwrap_or_default();
    let log: offload_core::camera::datalink::Log = Arc::new(|m: &str| println!("{m}"));
    for (port, label) in [(9004u16, "udp/9004"), (10004, "udp/10004")] {
        println!("probe: opening the media session on {label}");
        let mut link = CameraLink::new(port, port == 9004, CAMERA_IP, log.clone());
        if !identity.is_empty() {
            link.identity = identity.clone();
        }
        if !link.open() {
            println!("probe: no session on {label}");
            continue;
        }
        println!("probe: playback {}", if link.enter_playback() { "on" } else { "not confirmed" });
        if let Some(name) = &save {
            record(&link, name);
        }
        let files = link.list_media(&|n| println!("probe: found {n} files…"));
        println!("probe: listed {} files", files.len());
        for f in files.iter().take(5) {
            println!("probe:   {} ({} bytes, storage {:?})", f.name(), f.size, f.storage);
        }
        link.close();
        return;
    }
    println!("probe: the camera answered no media session");
}

/// Save the first page's raw bytes and a draft listing of what was decoded.
/// Never overwrites an existing capture.
fn record(link: &CameraLink, name: &str) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/osmosis");
    let bin = dir.join(format!("{name}.bin"));
    assert!(!bin.exists(), "{} already exists; pick another name", bin.display());
    let raw = link.capture_first_page();
    std::fs::write(&bin, &raw).expect("write the capture");
    let files = manifest::decode(&manifest::reassemble(&raw, None));
    let draft = manifest::draft_listing(&files);
    std::fs::write(dir.join(format!("{name}.bin.draft.txt")), draft).expect("write the draft");
    println!("probe: saved {} bytes to {} ({} files decoded; check the draft before it becomes golden)", raw.len(), bin.display(), files.len());
}

fn dirs_identity() -> Option<String> {
    let home = std::env::var("HOME").ok()?;
    std::fs::read_to_string(format!("{home}/Library/Application Support/app.offload.desktop/pairing-identity")).ok().map(|s| s.trim().to_string())
}
