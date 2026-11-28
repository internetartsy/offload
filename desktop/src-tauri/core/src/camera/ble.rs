//! Bluetooth: find cameras advertising nearby, and pair with one.
//!
//! Drives [`PairingProtocol`](super::pairing::PairingProtocol) over btleplug.
//! The link stays up after the Wi-Fi details arrive, answering the camera's
//! requests, until [`Pairing::close`]: the camera keeps its access point up
//! for a connected app. A camera that stays completely silent gets a fresh
//! connection (up to three), which clears a stale link on the computer's side.
//! Port of `desktop/camera/ble_pair.py` (`BlePairing`) and `scanner.py`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use btleplug::api::{Central, Manager as _, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::{Manager, Peripheral};
use futures::StreamExt;
use uuid::Uuid;

use super::datalink::Log;
use super::job::{EventFn, Pairing};
use super::models::{classify, AdvertInfo};
use super::pairing::{describe, Event, PairingProtocol, WifiCredentials, CHAR_NOTIFY, CHAR_WRITE, SERVICE};

const WRITE_SPACING: Duration = Duration::from_millis(120); // fff5 drops back-to-back frames (Osmosis: 100–500 ms)
const SILENT_RECONNECT_AFTER: Duration = Duration::from_secs(8);
/// A camera that talks but never answers the pairing request in this long is
/// not in a state to pair; say so instead of waiting out the full timeout.
const NO_PAIRING_REPLY_AFTER: Duration = Duration::from_secs(60); // the camera's pairing screen can take a while to open
/// Paired over Bluetooth, but the SSID and password never arrived (an access
/// point that stays down, or a camera that won't hand them over), so no card
/// can be read. Without
/// this the session just keeps answering the camera's telemetry forever and the
/// app appears to hang on "Read the card". Long enough for a slow AP (a Pocket
/// 4 Pro can take several seconds per switch), short enough to be actionable.
const NO_WIFI_DETAILS_AFTER: Duration = Duration::from_secs(45);
const KEEPALIVE_EVERY: Duration = Duration::from_secs(1);
const ASK_CREDENTIALS_EVERY: Duration = Duration::from_secs(4);
const CONNECT_ATTEMPTS: usize = 3;
/// After the Wi-Fi details arrive, the Bluetooth link is the lease on the
/// camera's access point: a Pocket 4 Pro dropped its network ~10 s after the
/// link went (seen live). Reconnect this many times to keep it on.
const LEASE_RECONNECTS: usize = 5;

/// One runtime for all Bluetooth work, so peripherals found in a scan stay usable for pairing.
pub(crate) static RUNTIME: LazyLock<tokio::runtime::Runtime> =
    LazyLock::new(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("bluetooth runtime"));
pub(crate) static FOUND: LazyLock<Mutex<HashMap<String, Peripheral>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Whether macOS lets this process use Bluetooth. Its privacy guard kills a
/// process that touches CoreBluetooth without the Bluetooth usage text in its
/// Info.plist, which only the packaged Offload.app has (not `tauri dev`).
/// iPadOS has the same guard, but there every build is a signed bundle with
/// the key, so there is nothing to refuse.
pub fn bluetooth_allowed() -> bool {
    if !cfg!(target_os = "macos") {
        return true;
    }
    std::env::current_exe().map(|p| p.to_string_lossy().contains(".app/Contents/MacOS/")).unwrap_or(false)
}

/// This app's Bluetooth permission, read without asking for it:
/// `granted`, `not_determined` (macOS asks on the first search), `denied`,
/// `restricted` (blocked by a device policy), or `unavailable` (a macOS
/// development build, which macOS would stop if it touched Bluetooth).
/// Windows and Linux have no per-app Bluetooth permission: `granted`.
pub fn permission() -> &'static str {
    if !bluetooth_allowed() {
        return "unavailable";
    }
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        use objc2_core_bluetooth::{CBManager, CBManagerAuthorization};
        // SAFETY: a class property read; it allocates no manager and shows no prompt.
        let state = unsafe { CBManager::authorization_class() };
        return match state {
            CBManagerAuthorization::AllowedAlways => "granted",
            CBManagerAuthorization::Denied => "denied",
            CBManagerAuthorization::Restricted => "restricted",
            _ => "not_determined",
        };
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    "granted"
}

/// Open the system's Bluetooth settings (on macOS, the privacy page where
/// Offload is switched on).
pub fn open_settings() -> Result<(), String> {
    let result = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Bluetooth").status()
    } else if cfg!(windows) {
        std::process::Command::new("cmd").args(["/C", "start", "", "ms-settings:bluetooth"]).status()
    } else {
        std::process::Command::new("gnome-control-center").arg("bluetooth").status()
    };
    result.map(|_| ()).map_err(|e| format!("Couldn't open Bluetooth settings: {e}"))
}

/// The adapter's power state once it has settled. CoreBluetooth reports
/// `Unknown` for a moment after start-up, so on Apple platforms wait briefly
/// for a real answer; elsewhere one read is the answer (btleplug's Android
/// backend always says `Unknown`, and waiting there would only add delay).
async fn settled_state(adapter: &btleplug::platform::Adapter) -> Option<btleplug::api::CentralState> {
    use btleplug::api::CentralState;
    let apple = cfg!(any(target_os = "macos", target_os = "ios"));
    let mut state = adapter.adapter_state().await.ok();
    let mut waited = 0;
    while apple && state == Some(CentralState::Unknown) && waited < 2000 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        waited += 100;
        state = adapter.adapter_state().await.ok();
    }
    state
}

/// Why a scan should not start, from the settled adapter state.
///
/// Off is refused everywhere. On Apple platforms a state that is still
/// `Unknown` after settling means CoreBluetooth said unsupported,
/// unauthorized or resetting (btleplug folds all three into `Unknown`).
/// Scanning then does nothing, and the person would be told "no camera
/// found" and sent to check a camera that was never the problem.
fn refuse_scan(state: Option<btleplug::api::CentralState>, apple: bool) -> Option<&'static str> {
    use btleplug::api::CentralState;
    match state {
        Some(CentralState::PoweredOff) => Some("Bluetooth is off. Turn it on, then search again."),
        Some(CentralState::Unknown) if apple => Some(
            "Bluetooth isn't available right now. Check that it's on and that Offload is allowed to use it, then search again.",
        ),
        _ => None,
    }
}

/// Supported cameras nearby, best first.
pub fn scan(seconds: f64) -> Result<Vec<AdvertInfo>, String> {
    scan_for(seconds, false)
}

/// Like [`scan`]; with `include_gopro` also lists GoPros (`camera::gopro`),
/// which are off unless `experimental_gopro` is set in settings.json.
pub fn scan_for(seconds: f64, include_gopro: bool) -> Result<Vec<AdvertInfo>, String> {
    match permission() {
        "unavailable" => return Err("Bluetooth needs the packaged Offload.app on macOS; a development build would be stopped by macOS.".into()),
        "denied" => return Err("Offload isn't allowed to use Bluetooth. Switch it on in System Settings → Privacy & Security → Bluetooth.".into()),
        "restricted" => return Err("Bluetooth is blocked on this Mac by a device policy.".into()),
        _ => {}
    }
    RUNTIME.block_on(async move {
        let manager = Manager::new().await.map_err(|e| format!("Bluetooth: {e}"))?;
        let adapter = manager.adapters().await.map_err(|e| format!("Bluetooth: {e}"))?.into_iter().next().ok_or("No Bluetooth adapter found on this computer.")?;
        if let Some(reason) = refuse_scan(settled_state(&adapter).await, cfg!(any(target_os = "macos", target_os = "ios"))) {
            return Err(reason.to_string());
        }
        adapter.start_scan(ScanFilter::default()).await.map_err(|e| format!("Bluetooth: {e}"))?;
        tokio::time::sleep(Duration::from_secs_f64(seconds.clamp(2.0, 15.0))).await;
        let _ = adapter.stop_scan().await;
        let mut cameras = Vec::new();
        for p in adapter.peripherals().await.map_err(|e| format!("Bluetooth: {e}"))? {
            let Ok(Some(props)) = p.properties().await else { continue };
            let id = p.id().to_string();
            let services: Vec<String> = props.services.iter().map(|u| u.to_string()).collect();
            let gopro = || if include_gopro { super::gopro::classify(&id, props.local_name.as_deref(), props.rssi, &services) } else { None };
            if let Some(advert) = classify(&id, props.local_name.as_deref(), props.rssi, &props.manufacturer_data).or_else(gopro) {
                FOUND.lock().unwrap().insert(id, p.clone());
                cameras.push(advert.info());
            }
        }
        cameras.sort_by_key(|c| (!c.supported, -(c.rssi.unwrap_or(-127) as i32)));
        Ok(cameras)
    })
}

#[derive(Default)]
struct Shared {
    credentials: Option<WifiCredentials>,
    error: Option<String>,
}

pub struct BlePairing {
    address: String,
    identity: String,
    on_event: EventFn,
    log: Log,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl BlePairing {
    pub fn new(address: &str, identity: &str, on_event: EventFn, log: Log) -> Self {
        Self {
            address: address.into(),
            identity: identity.into(),
            on_event,
            log,
            shared: Default::default(),
            stop: Arc::new(AtomicBool::new(false)),
            task: None,
        }
    }
}

impl Pairing for BlePairing {
    fn start(&mut self) {
        let (address, on_event, log, shared, stop) = (self.address.clone(), self.on_event.clone(), self.log.clone(), self.shared.clone(), self.stop.clone());
        let identity = self.identity.clone();
        self.task = Some(RUNTIME.spawn(async move {
            if let Err(e) = session(&address, &identity, &on_event, &log, &shared, &stop).await {
                log(&format!("ble: {e}"));
                shared.lock().unwrap().error.get_or_insert(e);
            }
        }));
    }

    fn credentials(&self) -> Option<WifiCredentials> {
        self.shared.lock().unwrap().credentials.clone()
    }

    fn error(&self) -> Option<String> {
        self.shared.lock().unwrap().error.clone()
    }

    fn close(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(task) = self.task.take() {
            let _ = RUNTIME.block_on(async { tokio::time::timeout(Duration::from_secs(5), task).await });
        }
    }
}

fn uuid(s: &str) -> Uuid {
    Uuid::parse_str(s).expect("valid uuid")
}

async fn session(address: &str, identity: &str, on_event: &EventFn, log: &Log, shared: &Arc<Mutex<Shared>>, stop: &Arc<AtomicBool>) -> Result<(), String> {
    if !bluetooth_allowed() {
        return Err("Bluetooth needs the packaged Offload.app on macOS.".into());
    }
    let peripheral = FOUND.lock().unwrap().get(address).cloned().ok_or("That camera is no longer in range; search again.")?;
    let mut attempt = 0;
    let mut lease_reconnects = 0;
    while attempt < CONNECT_ATTEMPTS {
        attempt += 1;
        match attempt_once(&peripheral, attempt, identity, on_event, log, shared, stop).await? {
            Outcome::Silent if !stop.load(Ordering::SeqCst) => {
                if attempt < CONNECT_ATTEMPTS {
                    log(&format!("ble: camera silent for {}s; reconnecting ({} of {CONNECT_ATTEMPTS})", SILENT_RECONNECT_AFTER.as_secs(), attempt + 1));
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
            _ if stop.load(Ordering::SeqCst) => return Ok(()),
            _ if shared.lock().unwrap().credentials.is_some() && lease_reconnects < LEASE_RECONNECTS => {
                // The job is still using the camera's Wi-Fi: hold the lease.
                lease_reconnects += 1;
                attempt = 0;
                log(&format!(
                    "ble: link dropped after the Wi-Fi details; reconnecting to keep the camera's Wi-Fi on ({lease_reconnects} of {LEASE_RECONNECTS})"
                ));
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            _ => return Ok(()),
        }
    }
    log("ble: no reply from the camera after every attempt");
    Err("Bluetooth connected, but the camera never answered. Close DJI Mimo on your phone (or turn its Bluetooth off), restart the camera, then connect again.".into())
}

enum Outcome {
    Done,
    Silent,
}

async fn attempt_once(
    p: &Peripheral,
    attempt: usize,
    identity: &str,
    on_event: &EventFn,
    log: &Log,
    shared: &Arc<Mutex<Shared>>,
    stop: &Arc<AtomicBool>,
) -> Result<Outcome, String> {
    let ble = |e: btleplug::Error| format!("Bluetooth: {e}");
    log(&format!("ble: connecting to {}{}", p.id(), if attempt > 1 { format!(" (attempt {attempt})") } else { String::new() }));
    tokio::time::timeout(Duration::from_secs(20), p.connect()).await.map_err(|_| "Bluetooth: connecting timed out".to_string())?.map_err(ble)?;
    p.discover_services().await.map_err(ble)?;
    let services: Vec<String> = p.services().iter().map(|s| s.uuid.to_string()[4..8].to_string()).collect();
    log(&format!("ble: services {}", if services.is_empty() { "none".into() } else { services.join(", ") }));
    if !p.services().iter().any(|s| s.uuid == uuid(SERVICE)) {
        log("ble: the camera has no fff0 service (wrong device, or DJI firmware hid it)");
    }
    let chars = p.characteristics();
    let notify = chars.iter().find(|c| c.uuid == uuid(CHAR_NOTIFY)).cloned().ok_or("Bluetooth: the camera has no fff4 characteristic")?;
    let write = chars.iter().find(|c| c.uuid == uuid(CHAR_WRITE)).cloned().ok_or("Bluetooth: the camera has no fff5 characteristic")?;
    let mut notifications = p.notifications().await.map_err(ble)?;
    p.subscribe(&notify).await.map_err(ble)?;
    if let Err(e) = p.subscribe(&write).await {
        log(&format!("ble: fff5 notify unavailable ({e})")); // not every firmware notifies on fff5
    }
    p.write(&notify, &[0x01, 0x00], WriteType::WithResponse).await.map_err(ble)?;
    tokio::time::sleep(Duration::from_millis(200)).await;
    log("ble: subscribed to fff4 + fff5");
    on_event("connected");

    log(&format!("ble: pairing as {}…", &identity[..8.min(identity.len())]));
    let mut proto = PairingProtocol::new("osmo", identity);
    proto.start();
    let mut last_status_retry = Instant::now();
    let mut reported_status: Option<i16> = None;
    let started = Instant::now();
    let mut retries = vec![Duration::from_millis(2500), Duration::from_secs(5)];
    let mut last_keepalive = Instant::now();
    let mut last_credentials_ask = Instant::now();
    let (mut heard, mut sent) = (0usize, 0usize);
    let mut kinds: Vec<String> = Vec::new(); // what the camera sent, for the log and the error
    let mut pending: Vec<(Instant, Vec<u8>)> = Vec::new();
    let mut silent = false;

    while !stop.load(Ordering::SeqCst) && p.is_connected().await.unwrap_or(false) {
        let now = Instant::now();
        pending.extend(proto.take_outgoing().into_iter().map(|o| (now + Duration::from_secs_f64(o.delay), o.frame)));
        pending.sort_by_key(|(due, _)| *due);
        for event in proto.take_events() {
            match event {
                Event::Approve => on_event("approve"),
                Event::Paired => on_event("paired"),
                Event::NotActivated(_) => on_event("not_activated"),
                Event::Credentials(creds) => {
                    shared.lock().unwrap().credentials = Some(creds);
                    on_event("credentials");
                }
                Event::Ssid(_) => {}
            }
        }
        if pending.first().is_some_and(|(due, _)| *due <= Instant::now()) {
            let (_, frame) = pending.remove(0);
            sent += 1;
            if sent <= 400 && !is_keepalive(&frame) {
                log(&format!("ble: -> {}", describe(&frame)));
            }
            p.write(&write, &frame, WriteType::WithoutResponse).await.map_err(ble)?;
            tokio::time::sleep(WRITE_SPACING).await;
            continue;
        }
        let elapsed = started.elapsed();
        // A status other than 1 (paired) or 2 (approve on the camera): ask again
        // every 2 s with the same identity, then give up with what the camera said.
        if let Some(status) = proto.awaiting_unknown_status() {
            if reported_status != Some(status) {
                reported_status = Some(status);
                log(&format!("ble: camera answered pairing with status 0x{status:02x} (not 1 or 2); asking again"));
            }
            if last_status_retry.elapsed() >= Duration::from_secs(2) {
                last_status_retry = Instant::now();
                proto.retry_pairing();
            }
        }
        let waiting_on_person = proto.pair_status == Some(0x02); // the ✓ prompt is up: give them the full timeout
        if heard > 0 && !proto.paired && !waiting_on_person && elapsed >= NO_PAIRING_REPLY_AFTER {
            let said = match proto.pair_status {
                Some(s) => format!("pairing status {s}"),
                None => "no answer to the pairing request".into(),
            };
            log(&format!("ble: not paired after {}s ({said}); heard {heard} messages ({})", elapsed.as_secs(), kinds.join(", ")));
            shared.lock().unwrap().error.get_or_insert(format!(
                "The camera answered over Bluetooth but didn't accept pairing ({said}). On the camera, open \
                 Settings → Pairing (the Bluetooth pairing screen) and keep it open, turn your phone's Bluetooth \
                 off (closing DJI Mimo isn't enough), then connect again and tap ✓ on the camera."
            ));
            break;
        }
        if heard == 0 && elapsed >= SILENT_RECONNECT_AFTER {
            log(&format!("ble: sent {sent} frames, heard nothing back"));
            silent = true;
            break;
        }
        // Paired, but the camera never gave up its Wi-Fi: the getters it would
        // answer with are silent while the access point is down, so nothing can
        // list the card. Say what to do instead of spinning until they give up.
        if proto.paired
            && shared.lock().unwrap().credentials.is_none()
            && elapsed >= NO_WIFI_DETAILS_AFTER
        {
            let (why, message) = proto.wifi_failure();
            log(&format!("ble: paired, but no Wi-Fi details after {}s ({why})", elapsed.as_secs()));
            shared.lock().unwrap().error.get_or_insert(message);
            break;
        }
        if retries.first().is_some_and(|&r| elapsed >= r) {
            retries.remove(0);
            proto.retry_pairing();
        }
        if last_keepalive.elapsed() >= KEEPALIVE_EVERY {
            last_keepalive = Instant::now();
            proto.keepalive();
        }
        let have_creds = shared.lock().unwrap().credentials.is_some();
        if !proto.paired {
            last_credentials_ask = Instant::now();
        } else if !have_creds && last_credentials_ask.elapsed() >= ASK_CREDENTIALS_EVERY {
            last_credentials_ask = Instant::now();
            proto.request_credentials_again();
        }
        if let Ok(Some(n)) = tokio::time::timeout(Duration::from_millis(50), notifications.next()).await {
            heard += 1;
            let what = describe(&n.value);
            let kind = what.split(" (").next().unwrap_or(&what).to_string();
            if !kinds.contains(&kind) {
                kinds.push(kind.clone());
            }
            if heard <= 400 && !is_chatter(&kind) {
                // Raw bytes too: on a live failure this is the only record of what the camera said.
                let head: String = if kind == "0x07/0x0e reply" {
                    "password withheld".into() // the camera's Wi-Fi passphrase
                } else {
                    n.value.iter().take(24).map(|b| format!("{b:02x}")).collect()
                };
                log(&format!("ble: <- {what} on {} [{head}]", &n.uuid.to_string()[4..8]));
            }
            proto.on_notification(&n.value);
        }
    }
    let have_creds = shared.lock().unwrap().credentials.is_some();
    let connected = p.is_connected().await.unwrap_or(false);
    if !silent && !connected && !have_creds && !stop.load(Ordering::SeqCst) {
        shared.lock().unwrap().error.get_or_insert("The camera dropped the Bluetooth connection.".into());
    }
    let _ = p.disconnect().await;
    log("ble: disconnected");
    Ok(if silent { Outcome::Silent } else { Outcome::Done })
}

fn is_keepalive(frame: &[u8]) -> bool {
    describe(frame).starts_with("0x00/0x2b")
}

/// Telemetry the camera repeats every second; logging each copy buries the rest.
fn is_chatter(kind: &str) -> bool {
    matches!(kind, "0x0d/0x02 reply" | "0x04/0x38 reply" | "0x00/0xf1 reply")
}

#[cfg(test)]
mod scan_state_tests {
    use super::refuse_scan;
    use btleplug::api::CentralState;

    #[test]
    fn scan_is_refused_when_bluetooth_is_off_or_unavailable() {
        assert!(refuse_scan(Some(CentralState::PoweredOff), true).unwrap().contains("off"));
        assert!(refuse_scan(Some(CentralState::PoweredOff), false).unwrap().contains("off"));
        assert!(refuse_scan(Some(CentralState::Unknown), true).unwrap().contains("isn't available"));
        assert_eq!(refuse_scan(Some(CentralState::Unknown), false), None);
        assert_eq!(refuse_scan(Some(CentralState::PoweredOn), true), None);
        assert_eq!(refuse_scan(None, true), None);
    }
}
