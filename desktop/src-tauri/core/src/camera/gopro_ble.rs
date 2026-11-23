//! GoPro pairing over Bluetooth (Open GoPro), behind `job::Pairing`.
//!
//! **Not run against a GoPro yet.** Follows the spec's BLE Setup and the order
//! GoPro's own Python SDK uses (`_open_wifi`):
//! 1. Connect, find the Control & Query and Wi-Fi access-point services.
//!    Subscribing to the command responses is an encrypted operation, so the
//!    first time macOS asks to pair; the camera must be in its pairing mode
//!    (Preferences → Wireless Connections → Connect Device → GoPro Quik).
//! 2. Ask Get Hardware Info until it answers status 0: the camera's Bluetooth
//!    is ready.
//! 3. Read the network name and password, then switch the access point on.
//! 4. Hand over the Wi-Fi details and keep the link up (heartbeat every 3 s)
//!    until the job closes it, so the camera stays awake for the copy.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use btleplug::api::{Characteristic, Peripheral as _, WriteType};
use btleplug::platform::Peripheral;
use futures::{Stream, StreamExt};
use uuid::Uuid;

use super::ble::{bluetooth_allowed, FOUND, RUNTIME};
use super::datalink::Log;
use super::gopro::{self, Reassembler, Status};
use super::job::{EventFn, Pairing};
use super::pairing::WifiCredentials;

const READY_WITHIN: Duration = Duration::from_secs(15);
const HEARTBEAT_EVERY: Duration = Duration::from_secs(3);

#[derive(Default)]
struct Shared {
    credentials: Option<WifiCredentials>,
    error: Option<String>,
}

pub struct GoProPairing {
    address: String,
    on_event: EventFn,
    log: Log,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl GoProPairing {
    pub fn new(address: &str, on_event: EventFn, log: Log) -> Self {
        Self { address: address.into(), on_event, log, shared: Default::default(), stop: Arc::new(AtomicBool::new(false)), task: None }
    }
}

impl Pairing for GoProPairing {
    fn start(&mut self) {
        let (address, on_event, log, shared, stop) = (self.address.clone(), self.on_event.clone(), self.log.clone(), self.shared.clone(), self.stop.clone());
        self.task = Some(RUNTIME.spawn(async move {
            if let Err(e) = session(&address, &on_event, &log, &shared, &stop).await {
                log(&format!("gopro ble: {e}"));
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

fn uuid(short: u16) -> Uuid {
    Uuid::parse_str(&gopro::uuid(short)).expect("valid uuid")
}

/// Wait for the complete response to command `id` on the response characteristic.
async fn response<S>(notes: &mut S, id: u8, within: Duration) -> Option<Status>
where
    S: Stream<Item = btleplug::api::ValueNotification> + Unpin,
{
    let mut joiner = Reassembler::default();
    let deadline = Instant::now() + within;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        let Ok(Some(note)) = tokio::time::timeout(left, notes.next()).await else { return None };
        if note.uuid != uuid(gopro::COMMAND_RESPONSE) {
            continue;
        }
        if let Some(message) = joiner.push(&note.value) {
            if let Some(status) = gopro::response_status(&message, id) {
                return Some(status);
            }
        }
    }
    None
}

fn text(bytes: Vec<u8>, what: &str) -> Result<String, String> {
    let s = String::from_utf8(bytes).map_err(|_| format!("the camera's {what} isn't text"))?;
    let s = s.trim_end_matches('\0').trim().to_string();
    if s.is_empty() {
        return Err(format!("the camera sent an empty {what}"));
    }
    Ok(s)
}

async fn session(address: &str, on_event: &EventFn, log: &Log, shared: &Arc<Mutex<Shared>>, stop: &Arc<AtomicBool>) -> Result<(), String> {
    if !bluetooth_allowed() {
        return Err("Bluetooth needs the packaged Offload.app on macOS.".into());
    }
    let p: Peripheral = FOUND.lock().unwrap().get(address).cloned().ok_or("That camera is no longer in range; search again.")?;
    let ble = |e: btleplug::Error| format!("Bluetooth: {e}");
    log(&format!("gopro ble: connecting to {}", p.id()));
    tokio::time::timeout(Duration::from_secs(20), p.connect()).await.map_err(|_| "Bluetooth: connecting timed out".to_string())?.map_err(ble)?;
    p.discover_services().await.map_err(ble)?;
    let chars = p.characteristics();
    let find = |short: u16, name: &str| -> Result<Characteristic, String> {
        chars.iter().find(|c| c.uuid == uuid(short)).cloned().ok_or_else(|| format!("the camera has no {name} characteristic (GP-{short:04X}); is it a HERO9 or newer?"))
    };
    let (command, responses, settings) = (find(gopro::COMMAND, "command")?, find(gopro::COMMAND_RESPONSE, "command response")?, find(gopro::SETTINGS, "settings")?);
    let (ssid_char, password_char) = (find(gopro::AP_SSID, "Wi-Fi name")?, find(gopro::AP_PASSWORD, "Wi-Fi password")?);
    let mut notes = p.notifications().await.map_err(ble)?;
    // Encrypted: the first time, this is where macOS asks to pair.
    p.subscribe(&responses).await.map_err(|e| {
        format!("Bluetooth: couldn't pair ({e}). Put the GoPro in pairing mode (Preferences → Wireless Connections → Connect Device → GoPro Quik), then connect again.")
    })?;
    on_event("connected");

    // Ready when Get Hardware Info answers status 0.
    let started = Instant::now();
    loop {
        if stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        p.write(&command, &gopro::hardware_info(), WriteType::WithResponse).await.map_err(ble)?;
        match response(&mut notes, gopro::CMD_HARDWARE_INFO, Duration::from_secs(2)).await {
            Some(Status::Success) => break,
            other => log(&format!("gopro ble: not ready yet ({other:?})")),
        }
        if started.elapsed() > READY_WITHIN {
            return Err("The GoPro connected over Bluetooth but never said it was ready. Wake it (press a button) and connect again.".into());
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    on_event("paired");

    let password = text(p.read(&password_char).await.map_err(ble)?, "Wi-Fi password")?;
    let ssid = text(p.read(&ssid_char).await.map_err(ble)?, "Wi-Fi name")?;
    let mut switched = false;
    for attempt in 1..=3 {
        p.write(&command, &gopro::set_access_point(true), WriteType::WithResponse).await.map_err(ble)?;
        match response(&mut notes, gopro::CMD_SET_AP, Duration::from_secs(5)).await {
            Some(Status::Success) => {
                switched = true;
                break;
            }
            other => log(&format!("gopro ble: Wi-Fi on not confirmed ({other:?}), try {attempt} of 3")),
        }
    }
    if !switched {
        return Err("The GoPro didn't switch its Wi-Fi on. Check it isn't recording or connected to the Quik app, then connect again.".into());
    }
    // The SDK waits for AP mode before joining; the join itself retries too.
    tokio::time::sleep(Duration::from_secs(2)).await;
    log(&format!("gopro ble: Wi-Fi on ({ssid})"));
    shared.lock().unwrap().credentials = Some(WifiCredentials { ssid, password });
    on_event("credentials");

    // Hold the link (and the camera awake) until the job is done with it.
    let mut last = Instant::now() - HEARTBEAT_EVERY;
    while !stop.load(Ordering::SeqCst) && p.is_connected().await.unwrap_or(false) {
        if last.elapsed() >= HEARTBEAT_EVERY {
            if let Err(e) = p.write(&settings, &gopro::keep_alive_setting(), WriteType::WithResponse).await {
                log(&format!("gopro ble: heartbeat failed ({e})"));
            }
            last = Instant::now();
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let _ = p.disconnect().await;
    Ok(())
}
