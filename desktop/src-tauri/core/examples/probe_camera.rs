//! Live check of "Read the card" from Terminal: run it while Offload holds the
//! camera's Wi-Fi (this computer on 192.168.2.x). Opens the media session,
//! switches to playback and lists the files. Read-only: nothing is copied or
//! changed. Usage: cargo run --example probe_camera
use offload_core::camera::datalink::{CameraLink, CAMERA_IP};
use std::sync::Arc;

fn main() {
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

fn dirs_identity() -> Option<String> {
    let home = std::env::var("HOME").ok()?;
    std::fs::read_to_string(format!("{home}/Library/Application Support/app.offload.desktop/pairing-identity")).ok().map(|s| s.trim().to_string())
}
