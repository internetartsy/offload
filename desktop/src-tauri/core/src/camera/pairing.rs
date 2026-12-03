//! Bluetooth pairing with a DJI camera, ending in its Wi-Fi name and password.
//!
//! GATT service `fff0`: commands go to `fff5` (write without response),
//! replies arrive as notifications on `fff4` (and `fff5`). The sequence, as
//! captured from DJI Mimo and verified by Osmosis on hardware (MIT):
//!
//! 1. subscribe `fff4` + `fff5`, write `01 00` to the `fff4` value (with response)
//! 2. session wake `0x00/0x2B 04 00`, then `SetPairingPIN 0x07/0x45`
//! 3. reply `0x07/0x45`: `01` already paired, `02` approve on the camera screen;
//!    an Osmo Pocket 4 Pro answers `08` for an identity it has approved and `09`
//!    for one it hasn't (seen live: `09`, approval, then `08` on every reconnect);
//!    a first approval arrives as a *request* `0x07/0x46` that must be answered
//! 4. once paired: `0x53/0x10` (wakes the camera and its access point), then
//!    straight away `0x07/0x07` → SSID and `0x07/0x0E` → password, as the 1.x
//!    app did; alongside them `0x07/0x39` (Wi-Fi work mode, `00 00` = its own
//!    access point) as a diagnosis, never as a gate. Only a mode that says the
//!    access point is down (`00 01` station, `00 06` / `00 ff`) gets
//!    `0x07/0x48 00` (DJI Mimo's AP switch) and another mode read; a Pocket 4
//!    Pro has answered `00 ff` again after a successful `0x48`, and its getters
//!    stay silent until the mode is `00 00`. Every body asks the same things:
//!    what a camera doesn't support shows up as a one-byte refusal (an Osmo
//!    Action 4 answers `e0` to both `0x53/0x10` and `0x07/0x39`), is noted in
//!    `refused` for the log, and changes nothing else.
//! 5. all along: `0x00/0x2B 01 01` about once a second, or the camera treats
//!    the session as idle and ignores the Wi-Fi getters (seen live on a Pocket 4 Pro)
//!
//! The camera also sends requests of its own (flags `0x40`); each must be
//! answered or it drops the link after a few seconds.
//!
//! This is the pure state machine (tested without a radio): notifications in,
//! frames to send and events out. Port of `PairingProtocol` in
//! `desktop/camera/ble_pair.py`; the Bluetooth driver comes in step 4.

use super::duml::{self, Frame, REQUEST};

pub const SERVICE: &str = "0000fff0-0000-1000-8000-00805f9b34fb";
pub const CHAR_NOTIFY: &str = "0000fff4-0000-1000-8000-00805f9b34fb";
pub const CHAR_WRITE: &str = "0000fff5-0000-1000-8000-00805f9b34fb";

const TARGET_WIFI: u16 = 0x0702; // App(0x02) -> WiFi(0x07)
const TARGET_SESSION: u16 = 0xF002; // App -> session endpoint (type 0x10, id 7)
const TARGET_1C: u16 = 0x1C02; // App -> type 0x1C, id 0
/// A Pocket 4 Pro can take several seconds to bring its AP up after `0x48`.
const AP_SWITCH_RECHECK: f64 = 3.0;
/// Stop hammering `0x48` if the mode never becomes `00 00`. Sized to cover the
/// driver's `NO_WIFI_DETAILS_AFTER` window, so the retries are still going when
/// it gives up and reports the failure instead of polling a camera that is down.
const MAX_AP_SWITCH: u8 = 12;
/// The identity moblin/dji-remote and Osmosis send to cameras. Shared by
/// every app built on that code, so they all contend for one remembered
/// approval slot on the camera; Offload sends its own per-install identity
/// (see `new_install_identity`) and keeps this only as a fallback.
pub const APP_IDENTIFIER: &str = "284ae5b8d76b3375a04a6417ad71bea3";

/// A fresh identity in the 32-character shape cameras accept (a UUID with
/// its last group cut to 8 hex, as DJI Fly uses). Mint it once per install
/// and keep it: a new one per connect would ask for approval every time.
pub fn new_install_identity() -> String {
    uuid::Uuid::new_v4().to_string().chars().take(32).collect()
}

pub const SESSION_WAKE: [u8; 2] = [0x04, 0x00];
pub const SESSION_KEEPALIVE: [u8; 2] = [0x01, 0x01];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiCredentials {
    pub ssid: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Look at the camera: it asks to trust this computer.
    Approve,
    Paired,
    Ssid(String),
    Credentials(WifiCredentials),
    /// The camera was never activated in DJI Mimo, so it has no Wi-Fi yet.
    NotActivated(u8),
}

/// A frame to write, after `delay` seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct Outgoing {
    pub frame: Vec<u8>,
    pub delay: f64,
}

/// The 62-byte "APP" identity sent at registration (and to answer 0x00/0x81).
pub fn app_device_info() -> Vec<u8> {
    let mut b = vec![0u8; 62];
    b[1..4].copy_from_slice(b"APP");
    b[41] = 0x02;
    b[50] = 0x02;
    b[51] = 0x08;
    b
}

pub fn pairing_frame(pin: &str, identity: &str) -> Vec<u8> {
    let mut payload = duml::pack_string(identity);
    payload.extend(duml::pack_string(pin));
    Frame::new(TARGET_WIFI, 0x8092, duml::make_type(0x07, 0x45, REQUEST), payload).encode()
}

pub fn session_ping(payload: &[u8]) -> Vec<u8> {
    Frame::new(TARGET_SESSION, 0x802B, duml::make_type(0x00, 0x2B, REQUEST), payload.to_vec()).encode()
}

pub fn session_wake_5310() -> Vec<u8> {
    Frame::new(TARGET_1C, 0x8053, duml::make_type(0x53, 0x10, REQUEST), vec![0, 0, 0, 0]).encode()
}

pub fn wifi_query(cmd_id: u8, msg_id: u16) -> Vec<u8> {
    Frame::new(TARGET_WIFI, msg_id, duml::make_type(0x07, cmd_id, REQUEST), vec![]).encode()
}

/// `0x07/0x39 00`: is the camera's Wi-Fi its own access point (`00 00`) or a
/// station on someone else's network (`00 01`)?
pub fn wifi_mode_query() -> Vec<u8> {
    Frame::new(TARGET_WIFI, 0x8039, duml::make_type(0x07, 0x39, REQUEST), vec![0x00]).encode()
}

/// `0x07/0x48 00`: back to its own access point (DJI Mimo's AP switch).
pub fn wifi_to_access_point() -> Vec<u8> {
    Frame::new(TARGET_WIFI, 0x8048, duml::make_type(0x07, 0x48, REQUEST), vec![0x00]).encode()
}

/// One short log line for a DUML frame.
pub fn describe(raw: &[u8]) -> String {
    match duml::try_decode(raw) {
        None => format!("{} bytes, not DUML ({})", raw.len(), duml::hex(&raw[..raw.len().min(8)])),
        Some(f) => format!(
            "0x{:02x}/0x{:02x} {} ({} bytes)",
            f.cmd_set(),
            f.cmd_id(),
            if f.is_request() { "request" } else { "reply" },
            f.payload.len()
        ),
    }
}

/// Turns notifications into replies and state. No I/O, no clock.
#[derive(Debug, Default)]
pub struct PairingProtocol {
    pub pin: String,
    /// What the camera files its approval under; retries must send the same one.
    pub identity: String,
    pub pair_status: Option<i16>,
    pub paired: bool,
    pub ssid: Option<String>,
    pub password: Option<String>,
    pub activation: Option<u8>,
    /// Reply to `0x07/0x39`, raw, for the log.
    pub wifi_mode: Option<Vec<u8>>,
    /// How many times we have sent `0x07/0x48` this session.
    pub ap_switch_attempts: u8,
    /// Requests the camera refused with a one-byte return code, e.g.
    /// `0x07/0x39 e0`, in the order first seen: what this body doesn't support.
    pub refused: Vec<String>,
    outbox: Vec<Outgoing>,
    events: Vec<Event>,
}

fn access_point_up(mode: &[u8]) -> bool {
    mode.len() >= 2 && mode[0] == 0x00 && mode[1] == 0x00
}

/// A one-byte, non-zero reply is a DJI return code, not an answer: the camera
/// doesn't support that request (an Osmo Action 4 answers `e0`, seen live
/// 2026-11-25).
fn is_refusal(payload: &[u8]) -> bool {
    payload.len() == 1 && payload[0] != 0x00
}

/// A real mode that says the access point is down: the one case worth a switch.
fn access_point_down(mode: &[u8]) -> bool {
    mode.len() >= 2 && mode[0] == 0x00 && !access_point_up(mode)
}

/// The camera's Wi-Fi mode in words, for the log and the error a person reads.
/// `00 00` is its own access point (what we need); `00 01` is a station on
/// another network and `00 06` / `00 ff` mean the access point is down, which
/// is why the SSID and password getters stay silent.
pub fn wifi_mode_label(mode: &[u8]) -> String {
    match mode {
        [0x00, 0x00] => "its own access point".to_string(),
        [0x00, 0x01] => "joined to another network".to_string(),
        [0x00, 0x06] => "access point down (00 06)".to_string(),
        [0x00, 0xff] => "access point down (00 ff)".to_string(),
        [] => "empty".to_string(),
        [code] if *code != 0x00 => format!("no Wi-Fi mode answer ({})", duml::hex(mode)),
        _ => format!("unknown ({})", duml::hex(mode)),
    }
}

impl PairingProtocol {
    pub fn new(pin: &str, identity: &str) -> Self {
        Self { pin: pin.into(), identity: identity.into(), ..Default::default() }
    }

    fn pair_request(&self) -> Vec<u8> {
        pairing_frame(&self.pin, &self.identity)
    }

    /// The camera answered with something other than "paired" (1, or 8 on a
    /// Pocket 4 Pro) or "approve on the camera" (2), e.g. a Pocket 4 Pro's 9
    /// before its pairing screen is open; ask again.
    pub fn awaiting_unknown_status(&self) -> Option<i16> {
        match self.pair_status {
            Some(s) if !self.paired && !matches!(s, 0x01 | 0x02 | 0x08) => Some(s),
            _ => None,
        }
    }

    fn send(&mut self, frame: Vec<u8>, delay: f64) {
        self.outbox.push(Outgoing { frame, delay });
    }

    /// Frames queued since the last call, oldest first.
    pub fn take_outgoing(&mut self) -> Vec<Outgoing> {
        std::mem::take(&mut self.outbox)
    }

    /// Events raised since the last call, oldest first.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn start(&mut self) {
        self.send(session_ping(&SESSION_WAKE), 0.0);
        self.send(self.pair_request(), 0.12);
    }

    /// Called by the driver when no 0x07/0x45 reply arrived (writes can drop),
    /// or the reply was a status other than 1 or 2. Same identity every time.
    pub fn retry_pairing(&mut self) {
        if !self.paired && (self.pair_status.is_none() || self.awaiting_unknown_status().is_some()) {
            self.send(self.pair_request(), 0.0);
        }
    }

    /// The driver calls this about once a second for the whole connection.
    pub fn keepalive(&mut self) {
        self.send(session_ping(&SESSION_KEEPALIVE), 0.0);
    }

    pub fn on_notification(&mut self, raw: &[u8]) {
        let Some(frame) = duml::try_decode(raw) else { return };
        if frame.is_request() {
            let reply = ((frame.cmd_set(), frame.cmd_id()) == (0x00, 0x81)).then(app_device_info);
            self.send(frame.response(reply).encode(), 0.0);
            if (frame.cmd_set(), frame.cmd_id()) == (0x07, 0x46) {
                self.on_paired();
            }
            return;
        }
        let p = &frame.payload;
        if is_refusal(p) {
            let what = format!("0x{:02x}/0x{:02x} {}", frame.cmd_set(), frame.cmd_id(), duml::hex(p));
            if !self.refused.contains(&what) {
                self.refused.push(what);
            }
        }
        match (frame.cmd_set(), frame.cmd_id()) {
            (0x07, 0x45) => {
                let status = if p.len() >= 2 { p[1] as i16 } else { -1 };
                if Some(status) != self.pair_status && status == 0x02 {
                    self.events.push(Event::Approve);
                }
                self.pair_status = Some(status);
                if status == 0x01 || status == 0x08 {
                    self.on_paired();
                }
            }
            (0x07, 0x46) => self.on_paired(),
            (0x07, 0x07) => {
                if let Some(ssid) = duml::unpack_status_string(p).filter(|s| !s.is_empty()) {
                    self.ssid = Some(ssid.clone());
                    self.events.push(Event::Ssid(ssid));
                    self.maybe_done();
                }
            }
            (0x07, 0x0E) => {
                if let Some(password) = duml::unpack_status_string(p).filter(|s| !s.is_empty()) {
                    self.password = Some(password);
                    self.maybe_done();
                }
            }
            (0x07, 0x39) => {
                self.wifi_mode = Some(p.clone());
                if access_point_up(p) {
                    // Up now (maybe after a switch): the getters will be answered.
                    self.request_credentials_again_after(0.0);
                } else if access_point_down(p) && self.ap_switch_attempts < MAX_AP_SWITCH {
                    self.bring_up_access_point();
                }
                // A refusal or an unknown mode: the getters are already out and
                // the driver keeps re-asking them; nothing to switch.
            }
            (0x00, 0x32) => {
                if p.len() >= 21 && p[0] == 0x33 && p[1] == 0x33 {
                    let state = p[20];
                    if Some(state) != self.activation && (state == 0 || state == 2) {
                        self.events.push(Event::NotActivated(state));
                    }
                    self.activation = Some(state);
                }
            }
            _ => {}
        }
    }

    fn on_paired(&mut self) {
        if self.paired {
            return;
        }
        self.paired = true;
        self.events.push(Event::Paired);
        self.send(session_wake_5310(), 0.1);
        self.send(wifi_mode_query(), 0.5);
        self.send_wifi_getters(0.9);
    }

    fn bring_up_access_point(&mut self) {
        self.ap_switch_attempts += 1;
        self.send(wifi_to_access_point(), 0.0);
        self.send(wifi_mode_query(), AP_SWITCH_RECHECK);
    }

    pub fn request_credentials_again(&mut self) {
        self.request_credentials_again_after(0.0);
    }

    fn request_credentials_again_after(&mut self, delay: f64) {
        if !self.paired || (self.ssid.is_some() && self.password.is_some()) {
            return;
        }
        if self.wifi_mode.is_none() {
            self.send(wifi_mode_query(), delay); // never answered: ask once more, for the log
        }
        self.send_wifi_getters(delay + 0.4);
    }

    /// Why no Wi-Fi details arrived, for the log and for the person, once the
    /// driver gives up. Only a mode that says "access point down" blames the
    /// camera's Wi-Fi; otherwise the camera simply didn't hand them over.
    pub fn wifi_failure(&self) -> (String, String) {
        let mode = self.wifi_mode.as_deref().map(wifi_mode_label).unwrap_or_else(|| "never answered".into());
        let refused = if self.refused.is_empty() { "none".into() } else { self.refused.join(", ") };
        let log = format!(
            "Wi-Fi mode: {mode}, {} access-point switch(es) sent, refused: {refused}",
            self.ap_switch_attempts
        );
        let person = if self.wifi_mode.as_deref().is_some_and(access_point_down) {
            format!(
                "The camera paired, but its own Wi-Fi stayed off (it reported {mode}). Offload can't read the card \
                 without that. Close DJI Mimo on your phone, restart the camera, and on the camera check Settings → \
                 Wi-Fi that it is set to its own access point, then connect again."
            )
        } else {
            "The camera paired, but it didn't send its Wi-Fi name and password. Close DJI Mimo on your phone, turn \
             the camera off and on, then connect again."
                .to_string()
        };
        (log, person)
    }

    fn send_wifi_getters(&mut self, delay: f64) {
        if self.ssid.is_none() {
            self.send(wifi_query(0x07, 0x8007), delay);
        }
        self.send(wifi_query(0x0E, 0x800E), delay + 0.5);
    }

    fn maybe_done(&mut self) {
        if let (Some(ssid), Some(password)) = (&self.ssid, &self.password) {
            self.events.push(Event::Credentials(WifiCredentials { ssid: ssid.clone(), password: password.clone() }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::duml::{decode, make_type, pack_string, RESPONSE};

    const CAMERA: u16 = 0x0207;

    fn cmds(out: &[Outgoing]) -> Vec<(u8, u8)> {
        out.iter().map(|o| decode(&o.frame).unwrap()).map(|f| (f.cmd_set(), f.cmd_id())).collect()
    }

    fn reply(msg_id: u16, cmd_id: u8, payload: Vec<u8>) -> Vec<u8> {
        Frame::new(CAMERA, msg_id, make_type(0x07, cmd_id, RESPONSE), payload).encode()
    }

    #[test]
    fn happy_path_already_paired() {
        let mut proto = PairingProtocol::new("osmo", APP_IDENTIFIER);
        proto.start();
        assert_eq!(cmds(&proto.take_outgoing()), vec![(0x00, 0x2B), (0x07, 0x45)]);
        proto.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x01]));
        assert!(proto.take_events().contains(&Event::Paired));
        assert_eq!(cmds(&proto.take_outgoing()), vec![(0x53, 0x10), (0x07, 0x39), (0x07, 0x07), (0x07, 0x0E)]);
        proto.on_notification(&reply(0x8039, 0x39, vec![0x00, 0x00]));
        assert_eq!(cmds(&proto.take_outgoing()), vec![(0x07, 0x07), (0x07, 0x0E)]);
        let mut ssid = vec![0x00];
        ssid.extend(pack_string("OsmoPocket4P-6E55"));
        let mut pw = vec![0x00];
        pw.extend(pack_string("s3cretpw"));
        proto.on_notification(&reply(0x8007, 0x07, ssid));
        proto.on_notification(&reply(0x800E, 0x0E, pw));
        let creds = WifiCredentials { ssid: "OsmoPocket4P-6E55".into(), password: "s3cretpw".into() };
        assert_eq!(proto.take_events().last(), Some(&Event::Credentials(creds)));
    }

    #[test]
    fn first_time_needs_approval_and_answers_requests() {
        let mut proto = PairingProtocol::new("osmo", APP_IDENTIFIER);
        proto.on_notification(&reply(1, 0x45, vec![0x00, 0x02]));
        assert_eq!(proto.take_events(), vec![Event::Approve]);
        // The approval arrives as a REQUEST and must be answered.
        proto.on_notification(&Frame::new(CAMERA, 0x55, make_type(0x07, 0x46, REQUEST), vec![1]).encode());
        let out = proto.take_outgoing();
        let answer = decode(&out[0].frame).unwrap();
        assert_eq!((answer.flags(), answer.msg_id, answer.target), (RESPONSE, 0x55, 0x0702));
        assert!(proto.take_events().contains(&Event::Paired));
        // A device-info request gets the APP identity.
        proto.on_notification(&Frame::new(CAMERA, 0x60, make_type(0x00, 0x81, REQUEST), vec![]).encode());
        let last = proto.take_outgoing().pop().unwrap();
        assert_eq!(&decode(&last.frame).unwrap().payload[1..4], b"APP");
    }

    #[test]
    fn keepalive_is_the_session_ping() {
        let mut proto = PairingProtocol::new("osmo", APP_IDENTIFIER);
        proto.keepalive();
        let frame = decode(&proto.take_outgoing()[0].frame).unwrap();
        assert_eq!((frame.cmd_set(), frame.cmd_id(), frame.payload.as_slice()), (0x00, 0x2B, &[0x01, 0x01][..]));
    }

    #[test]
    fn a_camera_in_station_mode_is_switched_back_to_its_access_point() {
        let mut proto = PairingProtocol::new("osmo", APP_IDENTIFIER);
        proto.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x01]));
        proto.take_outgoing();
        proto.on_notification(&reply(0x8039, 0x39, vec![0x00, 0x01]));
        let out = proto.take_outgoing();
        let switch = decode(&out[0].frame).unwrap();
        assert_eq!((switch.cmd_set(), switch.cmd_id(), switch.payload.as_slice()), (0x07, 0x48, &[0x00][..]));
        assert_eq!(cmds(&out[1..]), vec![(0x07, 0x39)]);
        // Still station: switch again. A Pocket 4 Pro has stayed on 00 ff after one 0x48.
        proto.on_notification(&reply(0x8039, 0x39, vec![0x00, 0x01]));
        assert_eq!(cmds(&proto.take_outgoing()), vec![(0x07, 0x48), (0x07, 0x39)]);
        proto.on_notification(&reply(0x8039, 0x39, vec![0x00, 0x00]));
        assert_eq!(cmds(&proto.take_outgoing()), vec![(0x07, 0x07), (0x07, 0x0E)]);
        // A Pocket 4 Pro with its access point down answered 00 06: switch that too.
        let mut down = PairingProtocol::new("osmo", APP_IDENTIFIER);
        down.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x08]));
        down.take_outgoing();
        down.on_notification(&reply(0x8039, 0x39, vec![0x00, 0x06]));
        assert_eq!(cmds(&down.take_outgoing()), vec![(0x07, 0x48), (0x07, 0x39)]);
        // Already an access point: skip the switch and ask for the name.
        let mut ap = PairingProtocol::new("osmo", APP_IDENTIFIER);
        ap.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x01]));
        ap.take_outgoing();
        ap.on_notification(&reply(0x8039, 0x39, vec![0x00, 0x00]));
        assert_eq!(cmds(&ap.take_outgoing()), vec![(0x07, 0x07), (0x07, 0x0E)]);
    }

    #[test]
    fn pairing_frame_carries_identifier_and_pin() {
        let frame = decode(&pairing_frame("osmo", APP_IDENTIFIER)).unwrap();
        assert_eq!((frame.cmd_set(), frame.cmd_id(), frame.target), (0x07, 0x45, 0x0702));
        assert!(frame.payload.ends_with(b"\x04osmo"));
    }

    #[test]
    fn retry_only_before_an_answer() {
        let mut proto = PairingProtocol::new("osmo", APP_IDENTIFIER);
        proto.retry_pairing();
        assert_eq!(proto.take_outgoing().len(), 1);
        proto.on_notification(&reply(1, 0x45, vec![0x00, 0x02]));
        proto.retry_pairing();
        assert!(proto.take_outgoing().is_empty(), "the camera is showing its prompt: don't re-ask");
    }

    #[test]
    fn action_4_refusing_the_mode_question_still_gets_the_wifi_details() {
        // Live Osmo Action 4 (2026-11-25): paired (00 01), then 0x53/0x10 and
        // 0x07/0x39 both answer e0. The getters go out with the mode question,
        // not after it, so the refusal blocks nothing.
        let mut proto = PairingProtocol::new("osmo", APP_IDENTIFIER);
        proto.start();
        proto.take_outgoing();
        proto.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x01]));
        assert!(proto.paired);
        assert_eq!(cmds(&proto.take_outgoing()), vec![(0x53, 0x10), (0x07, 0x39), (0x07, 0x07), (0x07, 0x0E)]);
        proto.on_notification(&Frame::new(0x021c, 0x8053, make_type(0x53, 0x10, RESPONSE), vec![0xe0]).encode());
        proto.on_notification(&reply(0x8039, 0x39, vec![0xe0]));
        assert!(proto.take_outgoing().is_empty(), "a refusal is not a reason to switch anything");
        assert_eq!(proto.ap_switch_attempts, 0);
        assert_eq!(proto.refused, vec!["0x53/0x10 e0".to_string(), "0x07/0x39 e0".to_string()]);
        assert_eq!(wifi_mode_label(&[0xe0]), "no Wi-Fi mode answer (e0)");
        // The driver's re-ask is the getters only: the mode was answered (refused).
        proto.request_credentials_again();
        assert_eq!(cmds(&proto.take_outgoing()), vec![(0x07, 0x07), (0x07, 0x0E)]);
        let mut ssid = vec![0x00];
        ssid.extend(pack_string("OsmoAction4-B958"));
        let mut pw = vec![0x00];
        pw.extend(pack_string("s3cretpw"));
        proto.on_notification(&reply(0x8007, 0x07, ssid));
        proto.on_notification(&reply(0x800E, 0x0E, pw));
        assert!(matches!(proto.take_events().last(), Some(Event::Credentials(c)) if c.ssid == "OsmoAction4-B958"));
    }

    #[test]
    fn a_camera_that_never_answers_the_mode_is_asked_again_with_the_getters() {
        let mut proto = PairingProtocol::new("osmo", APP_IDENTIFIER);
        proto.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x01]));
        proto.take_outgoing();
        proto.request_credentials_again();
        assert_eq!(cmds(&proto.take_outgoing()), vec![(0x07, 0x39), (0x07, 0x07), (0x07, 0x0E)]);
    }

    #[test]
    fn the_failure_names_the_right_cause() {
        // Refused mode, no details: don't blame the access point.
        let mut a4 = PairingProtocol::new("osmo", APP_IDENTIFIER);
        a4.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x01]));
        a4.on_notification(&reply(0x8039, 0x39, vec![0xe0]));
        let (log, person) = a4.wifi_failure();
        assert_eq!(log, "Wi-Fi mode: no Wi-Fi mode answer (e0), 0 access-point switch(es) sent, refused: 0x07/0x39 e0");
        assert!(person.contains("didn't send its Wi-Fi name and password"), "{person}");
        // A Pocket 4 Pro whose access point stayed down: say so.
        let mut p4 = PairingProtocol::new("osmo", APP_IDENTIFIER);
        p4.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x08]));
        p4.on_notification(&reply(0x8039, 0x39, vec![0x00, 0xff]));
        let (log, person) = p4.wifi_failure();
        assert!(log.contains("access point down (00 ff), 1 access-point switch(es)"), "{log}");
        assert!(person.contains("its own Wi-Fi stayed off"), "{person}");
    }

    #[test]
    fn the_access_point_switch_stops_at_its_limit() {
        let mut proto = PairingProtocol::new("osmo", APP_IDENTIFIER);
        proto.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x08]));
        for _ in 0..MAX_AP_SWITCH + 3 {
            proto.on_notification(&reply(0x8039, 0x39, vec![0x00, 0x06]));
        }
        assert_eq!(proto.ap_switch_attempts, MAX_AP_SWITCH);
    }

    #[test]
    fn pocket_4_pro_status_8_means_paired() {
        // A live Osmo Pocket 4 Pro answers [00][08] for an identity it approved.
        let mut proto = PairingProtocol::new("osmo", APP_IDENTIFIER);
        proto.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x08]));
        assert!(proto.paired);
        assert_eq!(proto.awaiting_unknown_status(), None);
        assert_eq!(cmds(&proto.take_outgoing()), vec![(0x53, 0x10), (0x07, 0x39), (0x07, 0x07), (0x07, 0x0E)]);
    }

    #[test]
    fn access_point_still_down_is_switched_again_before_asking_for_the_ssid() {
        // Live Pocket 4 Pro after a previous card read: 00 ff, 0x48 replies 0000, mode stays 00 ff.
        let mut proto = PairingProtocol::new("osmo", APP_IDENTIFIER);
        proto.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x08]));
        proto.take_outgoing();
        proto.on_notification(&reply(0x8039, 0x39, vec![0x00, 0xff]));
        assert_eq!(cmds(&proto.take_outgoing()), vec![(0x07, 0x48), (0x07, 0x39)]);
        proto.on_notification(&reply(0x8039, 0x39, vec![0x00, 0xff]));
        assert_eq!(cmds(&proto.take_outgoing()), vec![(0x07, 0x48), (0x07, 0x39)]);
        proto.on_notification(&reply(0x8039, 0x39, vec![0x00, 0x00]));
        assert_eq!(cmds(&proto.take_outgoing()), vec![(0x07, 0x07), (0x07, 0x0E)]);
    }

    #[test]
    fn unknown_status_9_is_asked_again_with_the_same_identity() {
        // What a live Osmo Pocket 4 Pro answered a not-yet-approved identity: [00][09].
        let mut proto = PairingProtocol::new("osmo", "0f3b6c2a-1d4e-4f5a-9b8c-7d6e5f4a");
        proto.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x09]));
        assert_eq!(proto.awaiting_unknown_status(), Some(9));
        assert!(proto.take_events().is_empty(), "9 is neither paired nor approve");
        proto.retry_pairing();
        let frame = decode(&proto.take_outgoing()[0].frame).unwrap();
        assert_eq!((frame.cmd_set(), frame.cmd_id()), (0x07, 0x45));
        assert!(frame.payload.starts_with(b"\x200f3b6c2a-1d4e-4f5a-9b8c-7d6e5f4a"));
        proto.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x02]));
        assert_eq!(proto.awaiting_unknown_status(), None);
        assert_eq!(proto.take_events(), vec![Event::Approve]);
    }

    #[test]
    fn a_camera_whose_access_point_never_comes_up_keeps_being_switched() {
        // Live Pocket 4 Pro after a previous card read: 00 ff over and over. The
        // getters it would answer with stay silent while the AP is down, so the
        // retries have to keep going for the driver's whole give-up window.
        let mut proto = PairingProtocol::new("osmo", APP_IDENTIFIER);
        proto.on_notification(&reply(0x8092, 0x45, vec![0x00, 0x08]));
        proto.take_outgoing();
        for expected in 1..=MAX_AP_SWITCH {
            proto.on_notification(&reply(0x8039, 0x39, vec![0x00, 0xff]));
            let out = cmds(&proto.take_outgoing());
            assert_eq!(out, vec![(0x07, 0x48), (0x07, 0x39)], "switch {expected}");
            assert_eq!(proto.ap_switch_attempts, expected);
            assert_eq!(proto.ssid, None, "no SSID while the access point is down");
            assert_eq!(proto.password, None);
        }
        // Eventually it answers and the getters are asked for.
        proto.on_notification(&reply(0x8039, 0x39, vec![0x00, 0x00]));
        assert_eq!(cmds(&proto.take_outgoing()), vec![(0x07, 0x07), (0x07, 0x0E)]);
    }

    #[test]
    fn wifi_modes_are_named_for_the_log_and_the_error() {
        assert_eq!(wifi_mode_label(&[0x00, 0x00]), "its own access point");
        assert_eq!(wifi_mode_label(&[0x00, 0x01]), "joined to another network");
        assert_eq!(wifi_mode_label(&[0x00, 0x06]), "access point down (00 06)");
        assert_eq!(wifi_mode_label(&[0x00, 0xff]), "access point down (00 ff)");
        assert_eq!(wifi_mode_label(&[]), "empty");
        assert_eq!(wifi_mode_label(&[0x00, 0x42]), "unknown (0042)");
    }

    #[test]
    fn install_identities_have_the_accepted_shape() {
        let id = new_install_identity();
        assert_eq!(id.len(), 32);
        assert_eq!(id.matches('-').count(), 4);
        assert_ne!(id, new_install_identity());
    }

    #[test]
    fn describe_frames() {
        assert_eq!(describe(&pairing_frame("osmo", APP_IDENTIFIER)), "0x07/0x45 request (38 bytes)");
        assert_eq!(describe(&[1, 2, 3]), "3 bytes, not DUML (010203)");
    }
}
