//! Put this computer on the camera's own Wi-Fi network, and tell when it is there.
//!
//! macOS uses `networksetup`, Linux `nmcli`, Windows `netsh wlan`. When the
//! join is refused, the caller shows the network name and password and waits
//! for [`camera_reachable`]: joining by hand from the Wi-Fi menu works too.
//!
//! Port of `desktop/camera/wifi.py`. Every command goes through a [`Runner`],
//! so tests never touch the real Wi-Fi.

use std::net::{SocketAddr, TcpStream};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// What a command printed and how it ended.
#[derive(Debug, Clone, Default)]
pub struct Output {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

pub type Runner = dyn Fn(&[&str]) -> std::io::Result<Output> + Send + Sync;

/// Run a system command (no console window on Windows).
pub fn run(cmd: &[&str]) -> std::io::Result<Output> {
    let mut command = std::process::Command::new(cmd[0]);
    command.args(&cmd[1..]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = command.output()?;
    Ok(Output {
        ok: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// A WLAN profile for `netsh wlan add profile`: WPA2-Personal, AES, connect manually.
pub fn windows_profile(ssid: &str, password: &str) -> String {
    let name = xml_escape(ssid);
    format!(
        r#"<?xml version="1.0"?>
<WLANProfile xmlns="http://www.microsoft.com/networking/WLAN/profile/v1">
  <name>{name}</name>
  <SSIDConfig><SSID><name>{name}</name></SSID></SSIDConfig>
  <connectionType>ESS</connectionType>
  <connectionMode>manual</connectionMode>
  <MSM><security>
    <authEncryption><authentication>WPA2PSK</authentication><encryption>AES</encryption><useOneX>false</useOneX></authEncryption>
    <sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{key}</keyMaterial></sharedKey>
  </security></MSM>
</WLANProfile>
"#,
        key = xml_escape(password)
    )
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct JoinError(pub String);

fn message(out: &Output, fallback: &str) -> String {
    let text = format!("{}{}", out.stdout, out.stderr).trim().to_string();
    if text.is_empty() { fallback.into() } else { text }
}

/// The Wi-Fi device name on macOS (`en0` on most Macs).
pub fn wifi_interface(run: &Runner) -> Option<String> {
    let out = run(&["networksetup", "-listallhardwareports"]).ok()?.stdout;
    let lines: Vec<&str> = out.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let port = line.trim();
        if port == "Hardware Port: Wi-Fi" || port == "Hardware Port: AirPort" {
            return lines.get(i + 1)?.trim().strip_prefix("Device: ").map(|d| d.trim().to_string());
        }
    }
    None
}

fn join_windows(ssid: &str, password: &str, run: &Runner) -> Result<(), JoinError> {
    let path = std::env::temp_dir().join(format!("offload-wlan-{}.xml", std::process::id()));
    std::fs::write(&path, windows_profile(ssid, password)).map_err(|e| JoinError(e.to_string()))?;
    let filename = format!("filename={}", path.display());
    let added = run(&["netsh", "wlan", "add", "profile", &filename, "user=current"]);
    // The file holds the camera's Wi-Fi key; never leave it behind.
    let _ = std::fs::remove_file(&path);
    let added = added.map_err(|e| JoinError(e.to_string()))?;
    if !added.ok {
        return Err(JoinError(message(&added, "Windows refused the camera's network profile.")));
    }
    let name = format!("name={ssid}");
    let ssid_arg = format!("ssid={ssid}");
    let result = run(&["netsh", "wlan", "connect", &name, &ssid_arg]).map_err(|e| JoinError(e.to_string()))?;
    if !result.ok {
        return Err(JoinError(message(&result, "Windows could not join the camera's network.")));
    }
    Ok(())
}

/// Ask the OS to join `ssid`. The password goes as a process argument
/// because that is the only interface these tools offer; it is the camera's
/// own access-point key.
pub fn join(ssid: &str, password: &str, run: &Runner, platform: &str) -> Result<(), JoinError> {
    match platform {
        "macos" => {
            let iface = wifi_interface(run).ok_or_else(|| JoinError("No Wi-Fi interface found.".into()))?;
            let out = run(&["networksetup", "-setairportnetwork", &iface, ssid, password]).map_err(|e| JoinError(e.to_string()))?;
            // networksetup exits 0 even when it fails; the message is the signal.
            let text = format!("{}{}", out.stdout, out.stderr).trim().to_string();
            let lower = text.to_lowercase();
            if !out.ok || lower.contains("could not") || lower.contains("failed") || lower.contains("error") {
                return Err(JoinError(if text.is_empty() { "macOS refused to join the camera's network.".into() } else { text }));
            }
            Ok(())
        }
        "linux" => {
            let out = run(&["nmcli", "device", "wifi", "connect", ssid, "password", password]).map_err(|e| JoinError(e.to_string()))?;
            if !out.ok {
                return Err(JoinError(message(&out, "nmcli could not join.")));
            }
            Ok(())
        }
        "windows" => join_windows(ssid, password, run),
        // iPadOS and Android keep joining a network to themselves — only
        // `NEHotspotConfiguration` and `WifiNetworkSpecifier` can do it — and
        // a system nobody built for has no command worth trying. Which
        // platforms land here is also what `host::of(…).joins_wifi_itself()`
        // reports, and a test holds the two together. The wording carries
        // "not available" because `join_and_wait` stops retrying on that and
        // falls through to the manual join: Offload shows the network and its
        // password, the person joins from Settings, and the copy carries on.
        _ => Err(JoinError(format!(
            "Joining a camera's Wi-Fi from inside the app is not available on this system. Join {ssid} from the Wi-Fi settings and Offload carries on from there."
        ))),
    }
}

/// True once the camera's web server answers — the only test that matters.
/// How long to keep retrying a join while the camera's network is not found.
pub const JOIN_WINDOW: Duration = Duration::from_secs(90);

/// TCP 7001 is the datalink poke port; a Pocket 4 Pro can be on its own access
/// point with the HTTP server (port 80) not yet up, so either one counts.
pub const POKE_PORT: u16 = 7001;

pub fn camera_answers(ip: &str, http_port: u16) -> bool {
    camera_reachable(ip, http_port, Duration::from_secs(1)) || camera_reachable(ip, POKE_PORT, Duration::from_secs(1))
}

/// The prefix every DJI camera access point hands out (`192.168.2.x`).
/// Which connect error still means the camera is on the other end. Only a
/// refusal does: the host answered, so something is there. A timeout or an
/// unreachable host is what an absent camera looks like, so neither may count
/// as present or every failed join would report a camera that isn't there.
fn refusal_means_present(kind: std::io::ErrorKind) -> bool {
    kind == std::io::ErrorKind::ConnectionRefused
}

pub const CAMERA_SUBNET: &str = "192.168.2.";

/// This computer has an address on the camera's network: the join worked,
/// whether or not the camera answers a port yet (seen live: 192.168.2.150
/// while 192.168.2.1 answered neither 80 nor 7001). A tablet has no tool that
/// reads its own address, so there the answer is always no and
/// [`camera_answers`] is the only test.
pub fn on_camera_network(run: &Runner) -> bool {
    address_on_camera_network(&wifi_address(run))
}

fn address_on_camera_network(addresses: &str) -> bool {
    addresses.split([',', ' ']).any(|a| a.trim().starts_with(CAMERA_SUBNET))
}

/// For the log: the Wi-Fi network's router, which is the camera on its access point.
pub fn wifi_router(run: &Runner) -> String {
    if std::env::consts::OS != "macos" {
        return "not checked".into();
    }
    let Some(iface) = wifi_interface(run) else { return "unknown".into() };
    match run(&["ipconfig", "getoption", &iface, "router"]) {
        Ok(out) if out.ok && !out.stdout.trim().is_empty() => out.stdout.trim().to_string(),
        _ => "unknown".into(),
    }
}

/// For the log: the Wi-Fi interface's IPv4 address (`192.168.2.x` once on a
/// DJI camera's access point), or why it isn't known.
pub fn wifi_address(run: &Runner) -> String {
    wifi_address_on(run, std::env::consts::OS)
}

fn wifi_address_on(run: &Runner, platform: &str) -> String {
    match platform {
        "macos" => {
            let Some(iface) = wifi_interface(run) else { return "no Wi-Fi interface".into() };
            match run(&["ipconfig", "getifaddr", &iface]) {
                Ok(out) if out.ok && !out.stdout.trim().is_empty() => format!("{} on {iface}", out.stdout.trim()),
                _ => format!("none yet on {iface}"),
            }
        }
        // Every IPv4 address; the camera's network shows up as 192.168.2.x.
        "linux" => match run(&["hostname", "-I"]) {
            Ok(out) if out.ok && !out.stdout.trim().is_empty() => out.stdout.split_whitespace().collect::<Vec<_>>().join(", "),
            _ => "none yet".into(),
        },
        "windows" => match run(&["netsh", "interface", "ip", "show", "addresses"]) {
            Ok(out) if out.ok => {
                let found: Vec<&str> = out
                    .stdout
                    .lines()
                    .filter_map(|l| l.trim().strip_prefix("IP Address:").map(str::trim))
                    .filter(|a| !a.starts_with("127."))
                    .collect();
                if found.is_empty() { "none yet".into() } else { found.join(", ") }
            }
            _ => "none yet".into(),
        },
        // No `ipconfig`/`hostname` on a tablet, and nothing to gain by
        // guessing: `camera_answers` is the test that matters there.
        "ios" | "android" => "not read on a tablet".into(),
        _ => "not checked on this system".into(),
    }
}

pub fn camera_reachable(ip: &str, port: u16, timeout: Duration) -> bool {
    match format!("{ip}:{port}").parse::<SocketAddr>() {
        // Refused still means the camera is there: a Pocket 4 Pro on its own
        // access point can refuse 80 and 7001 until the datalink opens.
        Ok(addr) => match TcpStream::connect_timeout(&addr, timeout) {
            Ok(_) => true,
            Err(e) => refusal_means_present(e.kind()),
        },
        Err(_) => false,
    }
}

/// The Wi-Fi network this computer is on now, by the name the system uses to
/// join it again: the network name on macOS, the saved connection on Linux and
/// the saved profile on Windows. None when Wi-Fi is off, the system won't say
/// (recent macOS hides the name from apps without Location access), or on a
/// tablet.
pub fn current_network(run: &Runner, platform: &str) -> Option<String> {
    let named = |name: &str| {
        let name = name.trim();
        (!name.is_empty() && name != "<redacted>").then(|| name.to_string())
    };
    match platform {
        "macos" => {
            let iface = wifi_interface(run)?;
            if let Ok(out) = run(&["networksetup", "-getairportnetwork", &iface]) {
                if let Some(name) = out.stdout.lines().find_map(|l| l.trim().strip_prefix("Current Wi-Fi Network:")).and_then(named) {
                    return Some(name);
                }
            }
            let out = run(&["ipconfig", "getsummary", &iface]).ok()?;
            out.stdout.lines().find_map(|l| l.trim().strip_prefix("SSID : ")).and_then(named)
        }
        "linux" => {
            let out = run(&["nmcli", "-t", "-f", "NAME,TYPE", "connection", "show", "--active"]).ok()?;
            out.stdout.lines().find_map(|line| {
                let (name, kind) = line.rsplit_once(':')?;
                (kind == "802-11-wireless").then(|| name.replace("\\:", ":").replace("\\\\", "\\")).and_then(|n| named(&n))
            })
        }
        "windows" => {
            let out = run(&["netsh", "wlan", "show", "interfaces"]).ok()?;
            out.stdout.lines().find_map(|line| {
                let (key, value) = line.split_once(':')?;
                (key.trim() == "Profile").then(|| named(value)).flatten()
            })
        }
        _ => None,
    }
}

/// Join a network the system already knows, with the password it saved.
pub fn rejoin(name: &str, run: &Runner, platform: &str) -> Result<(), JoinError> {
    let fail = |e: std::io::Error| JoinError(e.to_string());
    let out = match platform {
        "macos" => {
            let iface = wifi_interface(run).ok_or_else(|| JoinError("No Wi-Fi interface found.".into()))?;
            run(&["networksetup", "-setairportnetwork", &iface, name]).map_err(fail)?
        }
        "linux" => run(&["nmcli", "connection", "up", "id", name]).map_err(fail)?,
        "windows" => {
            let arg = format!("name={name}");
            run(&["netsh", "wlan", "connect", &arg]).map_err(fail)?
        }
        _ => return Err(JoinError("Rejoining a network is not available on this system.".into())),
    };
    let text = format!("{}{}", out.stdout, out.stderr).trim().to_string();
    let lower = text.to_lowercase();
    // networksetup exits 0 even when it fails; the message is the signal.
    if !out.ok || lower.contains("could not") || lower.contains("failed") || lower.contains("error") {
        return Err(JoinError(if text.is_empty() { format!("The system could not rejoin {name}.") } else { text }));
    }
    Ok(())
}

/// The network to go back to, and the camera's network that replaced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Previous {
    pub network: String,
    pub camera: String,
}

/// Kept for the whole run of the app: set before the first camera join, cleared
/// once this computer is back on it.
static PREVIOUS: Mutex<Option<Previous>> = Mutex::new(None);

/// Note the network this computer is on before it joins `camera`. The first
/// note stands until it is used, so a second camera in a row (or a retry) never
/// replaces the person's own network with a camera's.
pub fn remember(camera: &str, run: &Runner, platform: &str, slot: &Mutex<Option<Previous>>, log: &dyn Fn(&str)) {
    let mut held = slot.lock().unwrap_or_else(|e| e.into_inner());
    if held.is_some() {
        return;
    }
    match current_network(run, platform) {
        Some(network) if network != camera => {
            log(&format!("wifi: will go back to {network} after the copy"));
            *held = Some(Previous { network, camera: camera.into() });
        }
        Some(_) => {}
        None => log("wifi: could not read the network this computer is on, so it is left to the system afterwards"),
    }
}

/// Go back to the noted network, if this computer is still on the camera's
/// network or on none. A network the person picked since is left alone.
/// Returns true when it rejoined.
pub fn go_back(run: &Runner, platform: &str, slot: &Mutex<Option<Previous>>, log: &dyn Fn(&str)) -> bool {
    let Some(previous) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() else { return false };
    match current_network(run, platform) {
        Some(now) if now == previous.network => return false,
        Some(now) if now != previous.camera => {
            log(&format!("wifi: this computer moved to {now} since the copy started, so it stays there"));
            return false;
        }
        _ => {}
    }
    match rejoin(&previous.network, run, platform) {
        Ok(()) => {
            log(&format!("wifi: back on {}", previous.network));
            true
        }
        Err(e) => {
            log(&format!("wifi: could not go back to {}: {}", previous.network, e.0));
            false
        }
    }
}

/// [`remember`] for the real Wi-Fi.
pub fn remember_before_joining(camera: &str, log: &dyn Fn(&str)) {
    remember(camera, &run, std::env::consts::OS, &PREVIOUS, log);
}

/// [`go_back`] for the real Wi-Fi: after a copy ends (finished, stopped, or the
/// camera dropped) and when the app quits.
pub fn go_back_to_previous(log: &dyn Fn(&str)) -> bool {
    go_back(&run, std::env::consts::OS, &PREVIOUS, log)
}

/// Join, retrying while the access point comes up, then wait for the camera.
/// Returns true when the camera answers. False means the join could not be
/// automated; the caller asks the person to join by hand.
pub fn join_and_wait(ssid: &str, password: &str, ip: &str, port: u16, log: &dyn Fn(&str), run: &Runner) -> bool {
    let reachable = || camera_answers(ip, port) || on_camera_network(run);
    if reachable() {
        return true;
    }
    remember(ssid, run, std::env::consts::OS, &PREVIOUS, log);
    let mut last_error = String::new();
    // A camera's access point can take a minute to start beaconing (5.8 GHz
    // channel check, or Wi-Fi that was off until pairing), so keep trying for
    // JOIN_WINDOW rather than a fixed number of attempts.
    let started = Instant::now();
    let mut attempt = 0;
    while attempt < 6 || started.elapsed() < JOIN_WINDOW {
        attempt += 1;
        if let Err(e) = join(ssid, password, run, std::env::consts::OS) {
            last_error = e.0;
            log(&format!("wifi: join attempt {attempt} failed: {last_error}"));
            if last_error.contains("not available") {
                return false;
            }
            std::thread::sleep(Duration::from_secs(3));
            continue;
        }
        log(&format!(
            "wifi: join attempt {attempt} accepted; this computer's Wi-Fi address: {}, router: {}",
            wifi_address(run),
            wifi_router(run)
        ));
        log(&format!("wifi: network adapter: {}", super::netinfo::describe()));
        let deadline = Instant::now() + Duration::from_secs(25);
        while Instant::now() < deadline {
            if reachable() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
    log(&format!(
        "wifi: giving up on automatic join ({})",
        if last_error.is_empty() { "camera never answered" } else { &last_error }
    ));
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn runner(replies: Vec<Output>) -> (Box<Runner>, std::sync::Arc<Mutex<Vec<Vec<String>>>>) {
        let calls = std::sync::Arc::new(Mutex::new(Vec::new()));
        let seen = calls.clone();
        let replies = Mutex::new(replies.into_iter());
        let run = move |cmd: &[&str]| {
            seen.lock().unwrap().push(cmd.iter().map(|s| s.to_string()).collect());
            Ok(replies.lock().unwrap().next().unwrap_or_default())
        };
        (Box::new(run), calls)
    }

    const PORTS: &str = "Hardware Port: Ethernet\nDevice: en1\n\nHardware Port: Wi-Fi\nDevice: en0\nEthernet Address: aa\n";

    #[test]
    fn wifi_address_reads_each_systems_tool() {
        let out = |text: &str| Output { ok: true, stdout: text.into(), ..Default::default() };
        let (run, _) = runner(vec![out(PORTS), out("192.168.2.23\n")]);
        assert_eq!(wifi_address_on(&*run, "macos"), "192.168.2.23 on en0");
        let (run, _) = runner(vec![out("10.0.0.4 192.168.2.40 \n")]);
        assert_eq!(wifi_address_on(&*run, "linux"), "10.0.0.4, 192.168.2.40");
        let netsh = "Configuration for interface \"Wi-Fi\"\n    DHCP enabled: Yes\n    IP Address:                           192.168.2.31\n\nConfiguration for interface \"Loopback\"\n    IP Address:                           127.0.0.1\n";
        let (run, _) = runner(vec![out(netsh)]);
        assert_eq!(wifi_address_on(&*run, "windows"), "192.168.2.31");
    }

    #[test]
    fn mac_join_uses_the_wifi_interface() {
        let (run, calls) = runner(vec![Output { ok: true, stdout: PORTS.into(), ..Default::default() }, Output { ok: true, ..Default::default() }]);
        join("OsmoPocket4P-6E55", "pw", run.as_ref(), "macos").unwrap();
        assert_eq!(calls.lock().unwrap()[1], ["networksetup", "-setairportnetwork", "en0", "OsmoPocket4P-6E55", "pw"]);
    }

    #[test]
    fn mac_failure_text_is_an_error_even_with_exit_0() {
        let (run, _) = runner(vec![
            Output { ok: true, stdout: PORTS.into(), ..Default::default() },
            Output { ok: true, stdout: "Could not find network OsmoX.".into(), ..Default::default() },
        ]);
        let err = join("OsmoX", "pw", run.as_ref(), "macos").unwrap_err();
        assert!(err.0.contains("Could not find"));
    }

    #[test]
    fn linux_and_unsupported() {
        let (run, calls) = runner(vec![Output { ok: true, ..Default::default() }]);
        join("Cam", "pw", run.as_ref(), "linux").unwrap();
        assert_eq!(calls.lock().unwrap()[0], ["nmcli", "device", "wifi", "connect", "Cam", "password", "pw"]);
        let (run, _) = runner(vec![]);
        assert!(join("Cam", "pw", run.as_ref(), "plan9").unwrap_err().0.contains("not available"));
    }

    #[test]
    fn a_tablet_falls_through_to_the_manual_join() {
        for platform in ["ios", "android"] {
            let (run, calls) = runner(vec![]);
            let err = join("OsmoPocket4P-6E55", "secretkey", run.as_ref(), platform).unwrap_err();
            // The wording is load-bearing: join_and_wait stops retrying on it.
            assert!(err.0.contains("not available"), "{platform}: {}", err.0);
            assert!(err.0.contains("OsmoPocket4P-6E55"), "say which network to join");
            assert!(!err.0.contains("secretkey"), "never put the camera's key in a message that gets logged");
            assert!(calls.lock().unwrap().is_empty(), "{platform} has no command to run");
            let (run, calls) = runner(vec![]);
            assert_eq!(wifi_address_on(run.as_ref(), platform), "not read on a tablet");
            assert!(calls.lock().unwrap().is_empty());
        }
    }

    /// `host` tells the window which platforms join by themselves; `join` is
    /// what actually does it. A platform in one list and not the other would
    /// show the wrong screen, so they are checked against each other.
    #[test]
    fn join_agrees_with_what_host_promises() {
        for os in crate::camera::host::PLATFORMS {
            let promised = crate::camera::host::of(os).joins_wifi_itself();
            let (run, _) = runner(vec![]);
            let refused = join("Cam", "pw", run.as_ref(), os).is_err_and(|e| e.0.contains("not available"));
            assert_ne!(promised, refused, "{os}: host says {promised}, join says {}", !refused);
        }
    }

    #[test]
    fn windows_profile_escapes_and_is_removed() {
        let xml = windows_profile("Cam & <1>", "p\"w");
        assert!(xml.contains("<name>Cam &amp; &lt;1&gt;</name>") && xml.contains("<keyMaterial>p&quot;w</keyMaterial>"));
        let (run, calls) = runner(vec![Output { ok: true, ..Default::default() }, Output { ok: true, ..Default::default() }]);
        join("Cam", "pw", run.as_ref(), "windows").unwrap();
        let first = calls.lock().unwrap()[0].clone();
        let file = first[4].trim_start_matches("filename=").to_string();
        assert!(!std::path::Path::new(&file).exists(), "the profile with the key must be deleted");
    }

    #[test]
    fn reachable_when_something_listens() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(camera_reachable("127.0.0.1", port, Duration::from_millis(300)));
        assert!(!camera_reachable("not an ip", 80, Duration::from_millis(100)));
    }

    /// The refusal rule used to be checked by closing the listener above and
    /// connecting again, which is not portable: on Windows a just-closed
    /// loopback port can time out instead of refusing, because the first
    /// connect is still sitting in the accept backlog when the socket goes.
    /// The rule itself is what matters, so it is checked directly.
    #[test]
    fn a_refusal_counts_as_present_and_nothing_else_does() {
        use std::io::ErrorKind;
        assert!(refusal_means_present(ErrorKind::ConnectionRefused));
        for kind in [ErrorKind::TimedOut, ErrorKind::HostUnreachable, ErrorKind::NetworkUnreachable, ErrorKind::PermissionDenied] {
            assert!(!refusal_means_present(kind), "{kind:?} must not read as a camera being there");
        }
    }

    #[test]
    fn a_camera_network_address_counts_as_joined() {
        assert!(address_on_camera_network("192.168.2.150 on en0"));
        assert!(address_on_camera_network("10.0.0.4, 192.168.2.40"));
        assert!(!address_on_camera_network("192.168.20.5 on en0"));
        assert!(!address_on_camera_network("none yet on en0"));
    }

    fn said(text: &str) -> Output {
        Output { ok: true, stdout: text.into(), ..Default::default() }
    }

    #[test]
    fn the_current_network_is_read_on_each_system() {
        let (run, calls) = runner(vec![said(PORTS), said("Current Wi-Fi Network: Home 5G\n")]);
        assert_eq!(current_network(run.as_ref(), "macos").as_deref(), Some("Home 5G"));
        assert_eq!(calls.lock().unwrap()[1], ["networksetup", "-getairportnetwork", "en0"]);
        // Recent macOS hides the name from networksetup; ipconfig may still say it.
        let (run, _) = runner(vec![said(PORTS), said("You are not associated with an AirPort network.\n"), said("<dictionary> {\n  SSID : Studio\n}\n")]);
        assert_eq!(current_network(run.as_ref(), "macos").as_deref(), Some("Studio"));
        let (run, _) = runner(vec![said(PORTS), said("You are not associated with an AirPort network.\n"), said("  SSID : <redacted>\n")]);
        assert_eq!(current_network(run.as_ref(), "macos"), None, "a hidden name is no name");

        let (run, _) = runner(vec![said("Wired 1:802-3-ethernet\nCafe\\: upstairs:802-11-wireless\n")]);
        assert_eq!(current_network(run.as_ref(), "linux").as_deref(), Some("Cafe: upstairs"));
        let (run, _) = runner(vec![said("Wired 1:802-3-ethernet\n")]);
        assert_eq!(current_network(run.as_ref(), "linux"), None);

        let interfaces = "    Name                   : Wi-Fi\r\n    SSID                   : Home\r\n    Profile                : Home profile\r\n";
        let (run, _) = runner(vec![said(interfaces)]);
        assert_eq!(current_network(run.as_ref(), "windows").as_deref(), Some("Home profile"));

        let (run, calls) = runner(vec![]);
        assert_eq!(current_network(run.as_ref(), "ios"), None);
        assert!(calls.lock().unwrap().is_empty());
    }

    #[test]
    fn rejoining_uses_the_saved_password() {
        let (run, calls) = runner(vec![said(PORTS), said("")]);
        rejoin("Home 5G", run.as_ref(), "macos").unwrap();
        assert_eq!(calls.lock().unwrap()[1], ["networksetup", "-setairportnetwork", "en0", "Home 5G"]);
        let (run, calls) = runner(vec![said("")]);
        rejoin("Cafe", run.as_ref(), "linux").unwrap();
        assert_eq!(calls.lock().unwrap()[0], ["nmcli", "connection", "up", "id", "Cafe"]);
        let (run, calls) = runner(vec![said("Connection request was completed successfully.")]);
        rejoin("Home", run.as_ref(), "windows").unwrap();
        assert_eq!(calls.lock().unwrap()[0], ["netsh", "wlan", "connect", "name=Home"]);
        let (run, _) = runner(vec![said(PORTS), said("Could not find network Home 5G.")]);
        assert!(rejoin("Home 5G", run.as_ref(), "macos").is_err(), "networksetup exits 0 on failure");
    }

    #[test]
    fn the_first_network_is_kept_and_given_back_once() {
        let slot = Mutex::new(None);
        let quiet = |_: &str| {};
        let (run, _) = runner(vec![said("Home:802-11-wireless\n")]);
        remember("OsmoPocket4P-6E55", run.as_ref(), "linux", &slot, &quiet);
        // A second camera, or a retry, while already on a camera's network.
        let (run, calls) = runner(vec![said("OsmoPocket4P-6E55:802-11-wireless\n")]);
        remember("OsmoAction5-1234", run.as_ref(), "linux", &slot, &quiet);
        assert!(calls.lock().unwrap().is_empty(), "the first note stands");
        assert_eq!(slot.lock().unwrap().as_ref().map(|p| p.network.as_str()), Some("Home"));

        let (run, calls) = runner(vec![said("OsmoPocket4P-6E55:802-11-wireless\n"), said("")]);
        assert!(go_back(run.as_ref(), "linux", &slot, &quiet));
        assert_eq!(calls.lock().unwrap()[1], ["nmcli", "connection", "up", "id", "Home"]);
        let (run, calls) = runner(vec![]);
        assert!(!go_back(run.as_ref(), "linux", &slot, &quiet), "used once");
        assert!(calls.lock().unwrap().is_empty());
    }

    #[test]
    fn a_network_picked_since_is_left_alone() {
        let quiet = |_: &str| {};
        let slot = Mutex::new(Some(Previous { network: "Home".into(), camera: "OsmoPocket4P-6E55".into() }));
        let (run, calls) = runner(vec![said("Phone hotspot:802-11-wireless\n")]);
        assert!(!go_back(run.as_ref(), "linux", &slot, &quiet));
        assert_eq!(calls.lock().unwrap().len(), 1, "read only, no rejoin");

        let slot = Mutex::new(Some(Previous { network: "Home".into(), camera: "OsmoPocket4P-6E55".into() }));
        let (run, calls) = runner(vec![said("Home:802-11-wireless\n")]);
        assert!(!go_back(run.as_ref(), "linux", &slot, &quiet), "already back");
        assert_eq!(calls.lock().unwrap().len(), 1);

        // Off the camera's network and on none (the camera turned off): rejoin.
        let slot = Mutex::new(Some(Previous { network: "Home".into(), camera: "OsmoPocket4P-6E55".into() }));
        let (run, _) = runner(vec![said(""), said("")]);
        assert!(go_back(run.as_ref(), "linux", &slot, &quiet));
    }

    #[test]
    fn a_camera_network_or_an_unknown_one_is_never_noted() {
        let quiet = |_: &str| {};
        let slot = Mutex::new(None);
        let (run, _) = runner(vec![said("OsmoPocket4P-6E55:802-11-wireless\n")]);
        remember("OsmoPocket4P-6E55", run.as_ref(), "linux", &slot, &quiet);
        assert!(slot.lock().unwrap().is_none());
        let (run, _) = runner(vec![said("")]);
        remember("OsmoPocket4P-6E55", run.as_ref(), "linux", &slot, &quiet);
        assert!(slot.lock().unwrap().is_none());
    }

}
