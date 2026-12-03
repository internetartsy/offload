//! What does this Wi-Fi camera speak? Run it from Terminal while this computer
//! is on the camera's own Wi-Fi (turn the camera's Wi-Fi on, then join its
//! network by hand in the Wi-Fi menu). Read-only: it lists and describes,
//! and never downloads, records, deletes or changes anything on the camera.
//!
//! Usage:
//!   cargo run -p offload-core --example probe_wifi_camera -- --name brave8
//!   cargo run -p offload-core --example probe_wifi_camera -- --name v10 --host 192.168.1.2
//!
//! It tries the computer's gateway (the camera, on its own network) and the
//! usual camera addresses, checks which ports answer, asks the Canon CCAPI,
//! Novatek and Config.cgi questions, and saves every answer byte for byte to
//! `wifi-probes/<name>-<time>/` with a `summary.txt` on top. Send that folder
//! back: it is what a driver (and its stand-in camera for the tests) is built
//! from. It holds no Wi-Fi password and nothing from this computer.

use offload_core::camera::probe::{candidate_hosts, probe, Options};
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let name = value("--name").unwrap_or_else(|| "camera".into());
    assert!(name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'), "--name: letters, digits, - and _ only");
    let named: Vec<String> = args.windows(2).filter(|w| w[0] == "--host").map(|w| w[1].clone()).collect();

    let gateway = gateway();
    match &gateway {
        Some(g) => println!("probe: this computer's gateway is {g} (on a camera's own Wi-Fi, that is the camera)"),
        None => println!("probe: no gateway found; trying the usual camera addresses"),
    }
    let hosts = candidate_hosts(&named, gateway.as_deref());
    println!("probe: trying {}", hosts.join(", "));

    let report = probe(&hosts, &Options::default(), &|m| println!("probe: {m}"));
    println!("\n{}", report.summary());

    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dir = PathBuf::from("wifi-probes").join(format!("{name}-{stamp}"));
    match report.save(&dir, &name) {
        Ok(()) => println!("probe: saved every answer to {}", dir.display()),
        Err(e) => eprintln!("probe: couldn't save: {e}"),
    }
}

/// The default gateway, read from the system's routing table (read-only).
fn gateway() -> Option<String> {
    let (cmd, args): (&str, &[&str]) = if cfg!(target_os = "macos") {
        ("route", &["-n", "get", "default"])
    } else if cfg!(target_os = "linux") {
        ("ip", &["route", "show", "default"])
    } else {
        ("cmd", &["/C", "route", "print", "0.0.0.0"])
    };
    let out = String::from_utf8_lossy(&Command::new(cmd).args(args).output().ok()?.stdout).into_owned();
    out.split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|w| matches!(w[0], "gateway:" | "via"))
        .map(|w| w[1].to_string())
        .or_else(|| {
            // Windows: the line under "0.0.0.0  0.0.0.0" carries the gateway third.
            out.lines().find(|l| l.trim_start().starts_with("0.0.0.0")).and_then(|l| l.split_whitespace().nth(2)).map(str::to_string)
        })
        .filter(|g| g.parse::<std::net::Ipv4Addr>().is_ok())
}
