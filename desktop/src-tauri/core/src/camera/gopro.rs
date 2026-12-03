//! GoPro (HERO9 Black and newer) over Open GoPro, GoPro's published API.
//!
//! **Not tested on a GoPro yet.** Everything here follows the Open GoPro 2.0
//! spec (gopro.github.io/OpenGoPro) and runs against a stand-in camera in
//! `tests/support/gopro_sim.rs`; no GoPro is offered in the camera list until a
//! copy has run on real hardware.
//!
//! The route is the same shape as DJI's, which is why it fits `job`:
//! - Bluetooth (pairing): find the camera by its `0xFEA6` advert, bond, switch
//!   its Wi-Fi access point on (command `0x17`), read the network name and
//!   password from the access-point service. Framing is in [`command`] and
//!   [`Reassembler`]; the radio code lives in `ble`.
//! - Wi-Fi: join that network; the camera answers HTTP at `10.5.5.9:8080`.
//! - Listing: `GET /gopro/media/list` ([`parse_media_list`]); each video's
//!   frame size and rate from `GET /gopro/media/info` ([`apply_media_info`]).
//! - Download: `GET /videos/DCIM/<folder>/<file>`, resumed with a Range
//!   request (the job falls back to a fresh copy if the camera ignores it).
//! - The camera drops a client that goes quiet, so [`GoProSource`] calls
//!   `/gopro/camera/keep_alive` every few seconds while it is open.
//!
//! The source never deletes anything (the trait's default `delete` refuses).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

use super::datalink::Log;
use super::http;
use super::job::{MediaSource, Stop};
use super::manifest::MediaFile;
use super::models::{Advert, CameraModel};
use super::support::Route;

/// Where a GoPro answers HTTP once you are on its Wi-Fi.
pub const HOST: &str = "10.5.5.9";
pub const PORT: u16 = 8080;

/// Every GoPro advertises this 16-bit service; it is how a scan tells one apart.
pub const ADVERT_SERVICE: u16 = 0xFEA6;

/// Open GoPro's 128-bit UUIDs are `b5f9xxxx-aa8d-11e3-9046-0002a5d5c51b`
/// with the spec's short id (`GP-xxxx`) in place of `xxxx`.
pub fn uuid(short: u16) -> String {
    format!("b5f9{short:04x}-aa8d-11e3-9046-0002a5d5c51b")
}

/// Characteristics this app uses (spec: BLE Setup).
pub const AP_SSID: u16 = 0x0002; // read
pub const AP_PASSWORD: u16 = 0x0003; // read
pub const COMMAND: u16 = 0x0072; // write
pub const COMMAND_RESPONSE: u16 = 0x0073; // notify
pub const SETTINGS: u16 = 0x0074; // write

/// Command ids (spec: Control).
pub const CMD_SET_AP: u8 = 0x17;
pub const CMD_HARDWARE_INFO: u8 = 0x3C;

/// One TLV command in a single packet with the 5-bit general header:
/// `[length, id, (param length, param)…]`. Every command this app sends is
/// far under the 31-byte limit; a longer one would need the extended headers.
pub fn command(id: u8, params: &[&[u8]]) -> Vec<u8> {
    let mut body = vec![id];
    for p in params {
        body.push(p.len() as u8);
        body.extend_from_slice(p);
    }
    assert!(body.len() <= 0x1F, "Open GoPro command too long for one packet");
    let mut out = vec![body.len() as u8];
    out.extend(body);
    out
}

/// Turn the camera's access point on (`03 17 01 01`) or off.
pub fn set_access_point(on: bool) -> Vec<u8> {
    command(CMD_SET_AP, &[&[on as u8]])
}

/// Asked repeatedly after connecting until it answers status 0: the spec's
/// "wait for camera BLE readiness".
pub fn hardware_info() -> Vec<u8> {
    command(CMD_HARDWARE_INFO, &[])
}

/// The Bluetooth heartbeat: setting 91 set to 66, every few seconds, so the
/// camera doesn't drop the link and sleep mid-copy. This is what GoPro's own
/// Python SDK sends (`keep_alive`: `ble_setting.led.set(66)`, every 3 s),
/// written to the Settings characteristic.
pub fn keep_alive_setting() -> Vec<u8> {
    command(91, &[&[66]])
}

/// The 16-bit `0xFEA6` advert as a full Bluetooth base UUID, the way a scan reports it.
pub const ADVERT_SERVICE_UUID: &str = "0000fea6-0000-1000-8000-00805f9b34fb";

/// A scan result that is a GoPro (it advertises `0xFEA6`), or None. Named
/// after the camera's own Bluetooth name, e.g. "GoPro 1234".
pub fn classify(address: &str, name: Option<&str>, rssi: Option<i16>, services: &[String]) -> Option<Advert> {
    if !services.iter().any(|s| s.eq_ignore_ascii_case(ADVERT_SERVICE_UUID)) {
        return None;
    }
    let label = name.filter(|n| !n.trim().is_empty()).unwrap_or("GoPro").to_string();
    let label = if label.to_lowercase().starts_with("gopro") { label } else { format!("GoPro ({label})") };
    Some(Advert { address: address.into(), name: label.clone(), rssi, model: Some(CameraModel::gopro(&label)), unsupported: None, route: Route::Direct, reason: None })
}

/// Everything a real GoPro offload uses: Open GoPro pairing over Bluetooth,
/// the camera's Wi-Fi, and its HTTP API at 10.5.5.9:8080.
pub fn environment(destination: std::path::PathBuf, sort_mode: super::job::SortMode) -> super::job::Environment {
    use super::wifi;
    let mut env = super::job::real_environment(destination, sort_mode, String::new());
    env.pairing = Box::new(|address, on_event, log| Box::new(super::gopro_ble::GoProPairing::new(address, on_event, log)));
    env.join = Box::new(|creds, log| {
        let say = |m: &str| log(m);
        wifi::join_and_wait(&creds.ssid, &creds.password, HOST, PORT, &say, &wifi::run)
    });
    env.reachable = Box::new(|| wifi::camera_answers(HOST, PORT));
    env.source = Box::new(|_model, log| Box::new(GoProSource::new(HOST, PORT, log)));
    env.http_host = HOST.into();
    env.http_port = PORT;
    env
}

/// Command statuses (spec: Data Protocol).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Success,
    Error,
    InvalidParameter,
    Other(u8),
}

/// A whole response message (after [`Reassembler`]): `[id, status, …]`.
/// Returns the status if the message answers `id`.
pub fn response_status(message: &[u8], id: u8) -> Option<Status> {
    match message {
        [got, status, ..] if *got == id => Some(match status {
            0 => Status::Success,
            1 => Status::Error,
            2 => Status::InvalidParameter,
            n => Status::Other(*n),
        }),
        _ => None,
    }
}

/// Joins notification packets into messages. Header of a start packet, by its
/// top three bits: `0 00` general (5-bit length), `0 01` extended (13-bit
/// length over two bytes), `0 10` extended (16-bit length in the next two
/// bytes). `1 …` is a continuation packet (4-bit counter, then payload).
#[derive(Debug, Default)]
pub struct Reassembler {
    want: usize,
    buf: Vec<u8>,
}

impl Reassembler {
    /// Feed one packet; returns a message once it is complete.
    pub fn push(&mut self, packet: &[u8]) -> Option<Vec<u8>> {
        let (&first, rest) = packet.split_first()?;
        if first & 0x80 != 0 {
            // Continuation; ignored if no message is open.
            if self.want == 0 {
                return None;
            }
            self.buf.extend_from_slice(rest);
        } else {
            let (want, payload) = match (first >> 5) & 0b11 {
                0b00 => ((first & 0x1F) as usize, rest),
                0b01 => {
                    let (&low, payload) = rest.split_first()?;
                    ((((first & 0x1F) as usize) << 8) | low as usize, payload)
                }
                0b10 => {
                    if rest.len() < 2 {
                        return None;
                    }
                    (((rest[0] as usize) << 8) | rest[1] as usize, &rest[2..])
                }
                _ => return None, // reserved
            };
            self.want = want;
            self.buf = payload.to_vec();
        }
        if self.want > 0 && self.buf.len() >= self.want {
            let mut message = std::mem::take(&mut self.buf);
            message.truncate(self.want);
            self.want = 0;
            return Some(message);
        }
        None
    }
}

fn number(v: &Value) -> Option<i64> {
    match v {
        Value::String(s) => s.trim().parse().ok(),
        Value::Number(n) => n.as_i64(),
        _ => None,
    }
}

fn ext_of(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_uppercase()).unwrap_or_default()
}

/// The media list (`GET /gopro/media/list`) as files, newest first.
///
/// `{"id": …, "media": [{"d": "100GOPRO", "fs": [{"n", "s", "cre", …}]}]}`.
/// A grouped item (a burst, time lapse or night lapse: `"g"` present) stands
/// for the files `b`…`l` of that group, minus those listed in `m`, named
/// like the first one with the number swapped (`G0017061.JPG` → `G0017062.JPG`).
/// The list gives only the group's total size, so each member starts with an
/// even share (enough for the disk check); the download's Content-Length
/// sets the real size.
pub fn parse_media_list(body: &[u8]) -> Result<Vec<MediaFile>, String> {
    let root: Value = serde_json::from_slice(body).map_err(|e| format!("media list is not JSON: {e}"))?;
    let dirs = root.get("media").and_then(Value::as_array).ok_or("media list has no \"media\"")?;
    let mut files = Vec::new();
    for dir in dirs {
        let Some(folder) = dir.get("d").and_then(Value::as_str) else { continue };
        let Some(items) = dir.get("fs").and_then(Value::as_array) else { continue };
        for item in items {
            let Some(name) = item.get("n").and_then(Value::as_str) else { continue };
            let size = item.get("s").and_then(number).unwrap_or(0).max(0) as u64;
            let created = item.get("cre").and_then(number);
            let ext = ext_of(name);
            let one = |file: String, size: u64| MediaFile {
                path: format!("{folder}/{file}"),
                ext: ext.clone(),
                size,
                created,
                ..Default::default()
            };
            if item.get("g").is_some() {
                let (Some(first), Some(last)) = (item.get("b").and_then(number), item.get("l").and_then(number)) else {
                    continue;
                };
                let missing: Vec<i64> = item.get("m").and_then(Value::as_array).map(|m| m.iter().filter_map(number).collect()).unwrap_or_default();
                // `G001` + 4-digit member number + `.JPG`
                let (stem, _) = name.rsplit_once('.').unwrap_or((name, ""));
                if stem.len() < 4 || first > last || last - first > 10_000 {
                    continue;
                }
                let prefix = &stem[..stem.len() - 4];
                let members: Vec<i64> = (first..=last).filter(|i| !missing.contains(i)).collect();
                let share = if members.is_empty() { 0 } else { size / members.len() as u64 };
                for id in members {
                    files.push(one(format!("{prefix}{id:04}.{}", name.rsplit_once('.').map(|(_, e)| e).unwrap_or("")), share));
                }
            } else {
                files.push(one(name.to_string(), size));
            }
        }
    }
    files.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.path.cmp(&a.path)));
    Ok(files)
}

/// Frame size and rate from `GET /gopro/media/info?path=…` (`w`, `h`, `fps`,
/// `fps_denom`). Rates come as a fraction (e.g. 60000 / 1001), rounded here.
pub fn apply_media_info(file: &mut MediaFile, body: &[u8]) {
    let Ok(info) = serde_json::from_slice::<Value>(body) else { return };
    if let (Some(w), Some(h)) = (info.get("w").and_then(number), info.get("h").and_then(number)) {
        if w > 0 && h > 0 {
            file.resolution = Some(format!("{w}x{h}"));
        }
    }
    if let Some(fps) = info.get("fps").and_then(number) {
        let denom = info.get("fps_denom").and_then(number).filter(|d| *d > 0).unwrap_or(1);
        let rate = ((fps as f64) / (denom as f64)).round();
        if rate > 0.0 && rate < 2000.0 {
            file.fps = Some(rate as u32);
        }
    }
}

/// A GoPro's card over its HTTP API.
pub struct GoProSource {
    host: String,
    port: u16,
    log: Log,
    keep_alive: Option<(Arc<AtomicBool>, std::thread::JoinHandle<()>)>,
    /// How often to call keep_alive while open (spec: "periodically"; GoPro's
    /// own examples use a few seconds).
    pub keep_alive_every: Duration,
}

impl GoProSource {
    pub fn new(host: &str, port: u16, log: Log) -> Self {
        Self { host: host.into(), port, log, keep_alive: None, keep_alive_every: Duration::from_secs(3) }
    }

    fn start_keep_alive(&mut self) {
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, host, port, every) = (stop.clone(), self.host.clone(), self.port, self.keep_alive_every);
        let handle = std::thread::spawn(move || {
            while !flag.load(Ordering::Relaxed) {
                let _ = http::get_body(&host, port, "/gopro/camera/keep_alive");
                let mut slept = Duration::ZERO;
                while slept < every && !flag.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(100));
                    slept += Duration::from_millis(100);
                }
            }
        });
        self.keep_alive = Some((stop, handle));
    }
}

impl MediaSource for GoProSource {
    fn open(&mut self, check: &dyn Fn() -> Result<(), Stop>, progress: &dyn Fn(String)) -> Result<Vec<MediaFile>, Stop> {
        self.start_keep_alive();
        progress("Reading the card…".into());
        let mut attempt = 0;
        let mut files = loop {
            check()?;
            attempt += 1;
            match http::get_body(&self.host, self.port, "/gopro/media/list") {
                Ok((200, body)) => match parse_media_list(&body) {
                    Ok(files) => break files,
                    Err(e) => (self.log)(&format!("gopro: {e}")),
                },
                Ok((status, _)) => (self.log)(&format!("gopro: media list answered HTTP {status}")),
                Err(e) => (self.log)(&format!("gopro: media list: {e}")),
            }
            if attempt >= 5 {
                (self.log)("gopro: no media list after 5 tries");
                return Ok(Vec::new());
            }
            std::thread::sleep(Duration::from_millis(500 * attempt));
        };
        let videos = files.iter().filter(|f| f.is_video()).count();
        let mut done = 0;
        for f in files.iter_mut().filter(|f| f.is_video()) {
            check()?;
            done += 1;
            progress(format!("Reading clip details ({done} of {videos})…"));
            let path = format!("/gopro/media/info?path={}", f.path);
            if let Ok((200, body)) = http::get_body(&self.host, self.port, &path) {
                apply_media_info(f, &body);
            }
        }
        (self.log)(&format!("gopro: listed {} files", files.len()));
        Ok(files)
    }

    fn prepare(&mut self, _media: &mut MediaFile, _host: &str, _port: u16) {}

    fn path(&self, media: &MediaFile) -> String {
        format!("/videos/DCIM/{}", media.path)
    }

    fn on_not_found(&mut self, _media: &mut MediaFile, _log: &Log) -> bool {
        false // one store only: nowhere else to look
    }

    fn address(&self) -> Option<(String, u16)> {
        Some((self.host.clone(), self.port))
    }

    fn close(&mut self) {
        if let Some((stop, handle)) = self.keep_alive.take() {
            stop.store(true, Ordering::Relaxed);
            let _ = handle.join();
        }
    }
}

impl Drop for GoProSource {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scan_picks_gopros_out_by_their_advert() {
        let gopro = vec![ADVERT_SERVICE_UUID.to_uppercase()];
        let a = classify("id-1", Some("GoPro 1234"), Some(-50), &gopro).unwrap();
        assert_eq!(a.info().model.as_deref(), Some("GoPro 1234"));
        assert_eq!(a.info().brand, Some("gopro"));
        assert!(!a.info().verified, "never shown as tested");
        assert_eq!(classify("id-2", None, None, &gopro).unwrap().name, "GoPro");
        assert!(classify("id-3", Some("GoPro 1234"), None, &["0000fff0-0000-1000-8000-00805f9b34fb".into()]).is_none(), "a name alone is not enough");
    }

    #[test]
    fn uuids_follow_the_spec_pattern() {
        assert_eq!(uuid(AP_SSID), "b5f90002-aa8d-11e3-9046-0002a5d5c51b");
        assert_eq!(uuid(COMMAND), "b5f90072-aa8d-11e3-9046-0002a5d5c51b");
    }

    #[test]
    fn commands_match_the_spec_bytes() {
        // Spec and GoPro's own logs: AP on is 03 17 01 01, off is 03 17 01 00.
        assert_eq!(set_access_point(true), vec![0x03, 0x17, 0x01, 0x01]);
        assert_eq!(set_access_point(false), vec![0x03, 0x17, 0x01, 0x00]);
        assert_eq!(hardware_info(), vec![0x01, 0x3C]);
        assert_eq!(keep_alive_setting(), vec![0x03, 0x5B, 0x01, 0x42]);
    }

    #[test]
    fn a_short_response_is_one_packet() {
        let mut r = Reassembler::default();
        let msg = r.push(&[0x02, 0x17, 0x00]).unwrap();
        assert_eq!(response_status(&msg, CMD_SET_AP), Some(Status::Success));
        assert_eq!(response_status(&msg, CMD_HARDWARE_INFO), None, "answers another command");
    }

    #[test]
    fn a_long_response_is_joined_from_continuations() {
        // 13-bit header: 0b001_00000 | high bits, then low byte = 40 bytes.
        let body: Vec<u8> = (0..40u8).collect();
        let mut first = vec![0x20, 40];
        first.extend_from_slice(&body[..18]);
        let mut second = vec![0x80];
        second.extend_from_slice(&body[18..37]);
        let mut third = vec![0x81];
        third.extend_from_slice(&body[37..]);
        third.extend_from_slice(&[0xEE, 0xEE]); // padding past the length is dropped
        let mut r = Reassembler::default();
        assert_eq!(r.push(&first), None);
        assert_eq!(r.push(&second), None);
        assert_eq!(r.push(&third), Some(body));
        assert_eq!(r.push(&[0x82, 1, 2]), None, "a stray continuation opens nothing");
    }

    #[test]
    fn a_16_bit_header_reads_its_length_from_the_next_two_bytes() {
        let mut r = Reassembler::default();
        assert_eq!(r.push(&[0x40, 0x00, 0x03, 9, 8, 7]), Some(vec![9, 8, 7]));
    }

    const LIST: &str = r#"{
      "id": "1",
      "media": [{ "d": "100GOPRO", "fs": [
        { "n": "GX010042.MP4", "cre": "1700000100", "mod": "1700000100", "glrv": "1000", "ls": "-1", "s": "150000000" },
        { "n": "GOPR0043.JPG", "cre": "1700000200", "mod": "1700000200", "s": "4000000" },
        { "n": "G0010044.JPG", "g": "1", "b": "44", "l": "47", "m": ["46"], "t": "b", "cre": "1700000300", "mod": "1700000300", "s": "9000000" },
        { "n": "broken" }
      ]}]
    }"#;

    #[test]
    fn the_media_list_becomes_files_with_bursts_expanded() {
        let files = parse_media_list(LIST.as_bytes()).unwrap();
        let names: Vec<String> = files.iter().map(|f| f.name()).collect();
        // Newest first; the burst's 44, 45 and 47 (46 is missing on the card).
        assert_eq!(names, ["G0010047.JPG", "G0010045.JPG", "G0010044.JPG", "GOPR0043.JPG", "GX010042.MP4", "broken"]);
        let burst = &files[0];
        assert_eq!(burst.path, "100GOPRO/G0010047.JPG");
        assert_eq!(burst.size, 3_000_000, "an even share of the group's 9 MB");
        let video = files.iter().find(|f| f.name() == "GX010042.MP4").unwrap();
        assert!(video.is_video());
        assert_eq!((video.size, video.created), (150_000_000, Some(1_700_000_100)));
        assert_eq!(video.remote_path(), "100GOPRO/GX010042.MP4");
    }

    #[test]
    fn a_broken_list_is_an_error_not_a_crash() {
        assert!(parse_media_list(b"not json").is_err());
        assert!(parse_media_list(b"{}").is_err());
        assert_eq!(parse_media_list(br#"{"media": [{"d": "100GOPRO"}]}"#).unwrap(), vec![]);
    }

    #[test]
    fn media_info_gives_frame_size_and_a_rounded_rate() {
        let mut f = MediaFile { path: "100GOPRO/GX010042.MP4".into(), ext: "MP4".into(), ..Default::default() };
        apply_media_info(&mut f, br#"{"w": "3840", "h": "2160", "fps": "60000", "fps_denom": "1001"}"#);
        assert_eq!((f.resolution.as_deref(), f.fps), (Some("3840x2160"), Some(60)));
        let mut g = f.clone();
        apply_media_info(&mut g, b"garbage");
        assert_eq!(g, f, "a bad answer changes nothing");
    }

    #[test]
    fn downloads_come_from_the_dcim_path() {
        let s = GoProSource::new(HOST, PORT, Arc::new(|_: &str| {}));
        let f = MediaFile { path: "100GOPRO/GX010042.MP4".into(), ext: "MP4".into(), ..Default::default() };
        assert_eq!(s.path(&f), "/videos/DCIM/100GOPRO/GX010042.MP4");
        assert_eq!(s.address(), Some(("10.5.5.9".into(), 8080)));
    }
}
