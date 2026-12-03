//! Cameras with no Bluetooth pairing: they make their own Wi-Fi network and
//! serve their card over plain HTTP, in one of the three ways `probe` knows
//! ([`Dialect`]). One source covers all three; only the listing differs.
//!
//! - **Pairing** is just the network's name and password ([`WifiPairing`]):
//!   the camera shows them on its screen, or they are its factory default.
//! - **Listing** is [`parse_novatek`], [`parse_config_cgi`] or the CCAPI walk
//!   in [`HttpCardSource`]; every file becomes a [`MediaFile`] whose `path` is
//!   the camera's own path without the leading slash, so names, the ledger and
//!   folders work as they do for DJI and GoPro.
//! - **Copying** is the job's own resumable GET: nothing brand-specific.
//!
//! Untested on hardware. Each list format is written from a probe capture or
//! published documentation, and runs end to end against
//! `tests/support/wifi_cam_sim.rs`. Nothing in the app offers these cameras
//! yet; see `desktop/CLAUDE.md` → "Wi-Fi-only cameras".

use std::time::Duration;

use super::datalink::Log;
use super::http;
use super::job::{Environment, MediaSource, Pairing, SortMode, Stop};
use super::manifest::MediaFile;
use super::models::CameraModel;
use super::pairing::WifiCredentials;
pub use super::probe::Dialect;

/// Where one camera serves its card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiCamera {
    pub dialect: Dialect,
    pub host: String,
    pub port: u16,
}

impl WifiCamera {
    /// The address seen for each interface when the camera makes its own
    /// network (`probe` reports the real one; prefer that).
    pub fn default_for(dialect: Dialect) -> Self {
        let (host, port) = match dialect {
            Dialect::Novatek => ("192.168.1.254", 80),
            Dialect::ConfigCgi => ("192.72.1.1", 80),
            // Canon has no single default when the camera is the access
            // point; the probe finds it. This is the commonest.
            Dialect::Ccapi => ("192.168.1.2", 8080),
        };
        Self { dialect, host: host.into(), port }
    }
}

/// A body with no Bluetooth: `brand` says which listing it uses.
pub fn model(name: &str, dialect: Dialect) -> CameraModel {
    let mut m = CameraModel::gopro(name);
    m.brand = match dialect {
        Dialect::Ccapi => "canon",
        Dialect::Novatek => "novatek",
        Dialect::ConfigCgi => "configcgi",
    };
    m
}

/// "Pairing" for a camera with no Bluetooth: the network details are known
/// before the job starts, so they are handed over at once.
pub struct WifiPairing {
    creds: WifiCredentials,
}

impl WifiPairing {
    pub fn new(ssid: &str, password: &str) -> Self {
        Self { creds: WifiCredentials { ssid: ssid.into(), password: password.into() } }
    }
}

impl Pairing for WifiPairing {
    fn start(&mut self) {}
    fn credentials(&self) -> Option<WifiCredentials> {
        Some(self.creds.clone())
    }
    fn error(&self) -> Option<String> {
        if self.creds.ssid.trim().is_empty() {
            Some("Enter the camera's Wi-Fi name (it is on the camera's screen when Wi-Fi is on).".into())
        } else {
            None
        }
    }
    fn close(&mut self) {}
    fn over_bluetooth(&self) -> bool {
        false
    }
}

/// Every value between `<tag>` and `</tag>`, in order (case-insensitive tag).
fn tags(s: &str, tag: &str) -> Vec<String> {
    let lower = s.to_ascii_lowercase();
    let (open, close) = (format!("<{}>", tag.to_ascii_lowercase()), format!("</{}>", tag.to_ascii_lowercase()));
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(a) = lower[from..].find(&open) {
        let start = from + a + open.len();
        let Some(b) = lower[start..].find(&close) else { break };
        out.push(s[start..start + b].trim().to_string());
        from = start + b + close.len();
    }
    out
}

/// The blocks between `<tag …>` and `</tag>`, so a file's fields stay together.
fn blocks(s: &str, tag: &str) -> Vec<String> {
    let lower = s.to_ascii_lowercase();
    let (open, close) = (format!("<{}", tag.to_ascii_lowercase()), format!("</{}>", tag.to_ascii_lowercase()));
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(a) = lower[from..].find(&open) {
        let start = from + a + open.len();
        // `<file>` but not `<filename>`: the next byte must end the tag name.
        if !matches!(lower.as_bytes().get(start), Some(b'>' | b' ' | b'/')) {
            from = start;
            continue;
        }
        let Some(b) = lower[start..].find(&close) else { break };
        out.push(s[start..start + b].to_string());
        from = start + b + close.len();
    }
    out
}

fn ext_of(path: &str) -> String {
    path.rsplit_once('.').map(|(_, e)| e.to_ascii_uppercase()).unwrap_or_default()
}

/// "2026/11/24 10:15:00" or "2026-11-24 10:15:00" (the camera's own clock,
/// no zone) as seconds since 1970, read as UTC so the date stays the date.
pub fn camera_time(s: &str) -> Option<i64> {
    let s = s.trim();
    let (date, time) = s.split_once([' ', 'T']).unwrap_or((s, "00:00:00"));
    let d: Vec<i64> = date.split(['/', '-']).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let t: Vec<i64> = time.split(':').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
    let &[y, m, day] = d.as_slice() else { return None };
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) || y < 1980 {
        return None;
    }
    let (h, mi, sec) = (t.first().copied().unwrap_or(0), t.get(1).copied().unwrap_or(0), t.get(2).copied().unwrap_or(0));
    // Days from civil (Howard Hinnant's algorithm), then the time of day.
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3600 + mi * 60 + sec)
}

/// Novatek's `cmd=3015` list: `<File><NAME>…</NAME><FPATH>A:\CARDV\MOVIE\…</FPATH>
/// <SIZE>…</SIZE><TIME>2026/11/24 10:15:00</TIME></File>`. Newest first.
pub fn parse_novatek(body: &str) -> Vec<MediaFile> {
    let mut files: Vec<MediaFile> = blocks(body, "File")
        .iter()
        .filter_map(|b| {
            let fpath = tags(b, "FPATH").into_iter().next()?;
            let path = fpath.replace('\\', "/");
            let path = path.split_once(":/").map_or(path.as_str(), |(_, rest)| rest).trim_start_matches('/').to_string();
            Some(MediaFile {
                ext: ext_of(&path),
                size: tags(b, "SIZE").first().and_then(|s| s.parse().ok()).unwrap_or(0),
                created: tags(b, "TIME").first().and_then(|t| camera_time(t)),
                path,
                ..Default::default()
            })
        })
        .collect();
    files.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.path.cmp(&a.path)));
    files
}

/// Config.cgi's `action=dir` list: `<file><name>/SD/Video/MOV_0001.MP4</name>
/// <format size="3840x2160">mp4</format><size>…</size><time>2024-01-27 00:00:45</time></file>`.
pub fn parse_config_cgi(body: &str) -> Vec<MediaFile> {
    blocks(body, "file")
        .iter()
        .filter_map(|b| {
            let path = tags(b, "name").into_iter().next()?.trim_start_matches('/').to_string();
            let ext = ext_of(&path);
            // The frame size, when the list gives one (`<format size="WxH">`).
            let resolution = b.split_once("size=\"").and_then(|(_, r)| r.split_once('"')).map(|(r, _)| r.to_string()).filter(|r| r.contains('x'));
            let mut f = MediaFile {
                size: tags(b, "size").first().and_then(|s| s.parse().ok()).unwrap_or(0),
                created: tags(b, "time").first().and_then(|t| camera_time(t)),
                ext,
                path,
                ..Default::default()
            };
            if f.is_video() {
                f.resolution = resolution;
            }
            Some(f)
        })
        .collect()
}

/// Every quoted path in a CCAPI `{"path": […]}` answer.
fn ccapi_paths(body: &str) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    v["path"].as_array().map(|a| a.iter().filter_map(|p| p.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// Spaces and the few other characters a camera path may hold, for the
/// request line. Slashes stay.
fn quote(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for b in path.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// One camera's card over HTTP, whichever of the three ways it lists it.
pub struct HttpCardSource {
    camera: WifiCamera,
    log: Log,
    /// CCAPI: `/ccapi/verNNN/contents`, learned from the root listing.
    contents: String,
    /// How long to keep asking for a list before giving up (a camera often
    /// needs a moment after its Wi-Fi comes up).
    pub list_tries: u32,
}

impl HttpCardSource {
    pub fn new(camera: WifiCamera, log: Log) -> Self {
        Self { camera, log, contents: "/ccapi/ver100/contents".into(), list_tries: 5 }
    }

    fn get(&self, path: &str) -> Result<(u16, String), String> {
        http::get_body(&self.camera.host, self.camera.port, path).map(|(s, b)| (s, String::from_utf8_lossy(&b).into_owned())).map_err(|e| e.to_string())
    }

    fn list_once(&mut self) -> Result<Vec<MediaFile>, String> {
        match self.camera.dialect {
            Dialect::Novatek => match self.get("/?custom=1&cmd=3015")? {
                (200, body) => Ok(parse_novatek(&body)),
                (s, _) => Err(format!("file list answered HTTP {s}")),
            },
            Dialect::ConfigCgi => {
                let mut files = Vec::new();
                for kind in ["Video", "Photo"] {
                    // Pages of 100 until a short one.
                    let mut from = 0;
                    loop {
                        let (status, body) = self.get(&format!("/cgi-bin/Config.cgi?action=dir&property={kind}&format=all&count=100&from={from}"))?;
                        if status != 200 {
                            return Err(format!("{kind} list answered HTTP {status}"));
                        }
                        let page = parse_config_cgi(&body);
                        let n = page.len();
                        files.extend(page);
                        if n < 100 {
                            break;
                        }
                        from += 100;
                    }
                }
                files.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.path.cmp(&a.path)));
                Ok(files)
            }
            Dialect::Ccapi => self.list_ccapi(),
        }
    }

    /// contents → storages (sd, sd2 …) → folders (100CANON …) → files, page
    /// by page (CCAPI hands out 100 per page), then each file's size and date.
    fn list_ccapi(&mut self) -> Result<Vec<MediaFile>, String> {
        if let Ok((200, root)) = self.get("/ccapi") {
            self.contents = super::probe::ccapi_contents_root(&root);
        }
        let (status, stores) = self.get(&self.contents.clone())?;
        if status != 200 {
            return Err(format!("contents answered HTTP {status} (is CCAPI activated on this camera?)"));
        }
        let mut files = Vec::new();
        for store in ccapi_paths(&stores) {
            let Ok((200, dirs)) = self.get(&store) else { continue };
            for dir in ccapi_paths(&dirs) {
                let pages = self
                    .get(&format!("{dir}?kind=number"))
                    .ok()
                    .and_then(|(s, b)| (s == 200).then_some(b))
                    .and_then(|b| serde_json::from_str::<serde_json::Value>(&b).ok())
                    .and_then(|v| v["pagenumber"].as_u64())
                    .unwrap_or(1)
                    .clamp(1, 10_000);
                for page in 1..=pages {
                    let Ok((200, list)) = self.get(&format!("{dir}?page={page}")) else { break };
                    for full in ccapi_paths(&list).into_iter().filter(|p| p.rsplit('/').next().is_some_and(|n| n.contains('.'))) {
                        let info = self
                            .get(&format!("{full}?kind=info"))
                            .ok()
                            .and_then(|(s, b)| (s == 200).then_some(b))
                            .and_then(|b| serde_json::from_str::<serde_json::Value>(&b).ok())
                            .unwrap_or_default();
                        let path = full.strip_prefix(&format!("{}/", self.contents)).unwrap_or(&full).to_string();
                        files.push(MediaFile {
                            ext: ext_of(&path),
                            size: info["filesize"].as_u64().unwrap_or(0),
                            created: info["lastmodifieddate"].as_str().and_then(camera_time_rfc),
                            path,
                            ..Default::default()
                        });
                    }
                }
            }
        }
        files.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.path.cmp(&a.path)));
        Ok(files)
    }
}

/// CCAPI dates: "Tue, 24 Nov 2026 10:15:00 GMT" (RFC 1123), or ISO.
fn camera_time_rfc(s: &str) -> Option<i64> {
    if let Some(t) = camera_time(s) {
        return Some(t);
    }
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let parts: Vec<&str> = s.split_whitespace().collect();
    let &[_, day, mon, year, time, ..] = parts.as_slice() else { return None };
    let m = MONTHS.iter().position(|x| x.eq_ignore_ascii_case(mon))? + 1;
    camera_time(&format!("{year}-{m:02}-{day} {time}"))
}

impl MediaSource for HttpCardSource {
    fn open(&mut self, check: &dyn Fn() -> Result<(), Stop>, progress: &dyn Fn(String)) -> Result<Vec<MediaFile>, Stop> {
        progress("Reading the card…".into());
        for attempt in 1..=self.list_tries.max(1) {
            check()?;
            match self.list_once() {
                Ok(files) => {
                    (self.log)(&format!("{}: listed {} files", self.camera.dialect.name(), files.len()));
                    return Ok(files);
                }
                Err(e) => (self.log)(&format!("{}: {e}", self.camera.dialect.name())),
            }
            std::thread::sleep(Duration::from_millis(300 * u64::from(attempt)));
        }
        Err(Stop::Failed(format!("The camera's card couldn't be read ({}). Is this computer still on its Wi-Fi?", self.camera.dialect.name())))
    }

    fn prepare(&mut self, _media: &mut MediaFile, _host: &str, _port: u16) {}

    fn path(&self, media: &MediaFile) -> String {
        match self.camera.dialect {
            Dialect::Ccapi => quote(&format!("{}/{}", self.contents, media.path)),
            _ => quote(&format!("/{}", media.path)),
        }
    }

    fn on_not_found(&mut self, _media: &mut MediaFile, _log: &Log) -> bool {
        false // one card, one place: nowhere else to look
    }

    fn address(&self) -> Option<(String, u16)> {
        Some((self.camera.host.clone(), self.camera.port))
    }

    fn close(&mut self) {}
}

/// Everything a real copy from one of these cameras uses: the known network,
/// the system's Wi-Fi join, and the card over HTTP at the camera's address.
pub fn environment(destination: std::path::PathBuf, sort_mode: SortMode, camera: WifiCamera, ssid: &str, password: &str) -> Environment {
    use super::wifi;
    let mut env = super::job::real_environment(destination, sort_mode, String::new());
    let (ssid, password) = (ssid.to_string(), password.to_string());
    env.pairing = Box::new(move |_address, _on_event, _log| Box::new(WifiPairing::new(&ssid, &password)));
    let (host, port) = (camera.host.clone(), camera.port);
    env.join = Box::new(move |creds, log| {
        let say = |m: &str| log(m);
        wifi::join_and_wait(&creds.ssid, &creds.password, &host, port, &say, &wifi::run)
    });
    let (host, port) = (camera.host.clone(), camera.port);
    env.reachable = Box::new(move || wifi::camera_answers(&host, port));
    env.http_host = camera.host.clone();
    env.http_port = camera.port;
    env.source = Box::new(move |_model, log| Box::new(HttpCardSource::new(camera.clone(), log)));
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn novatek_lists_become_files_with_dates_and_sizes() {
        let body = "<?xml version=\"1.0\"?><LIST><ALLFile><File><NAME>2026_1124_101500_001.MP4</NAME><FPATH>A:\\CARDV\\MOVIE\\2026_1124_101500_001.MP4</FPATH><SIZE>12345</SIZE><TIMECODE>1</TIMECODE><TIME>2026/11/24 10:15:00</TIME></File>\
            <File><NAME>2026_1123_090000_002.JPG</NAME><FPATH>A:\\CARDV\\PHOTO\\2026_1123_090000_002.JPG</FPATH><SIZE>678</SIZE><TIME>2026/11/23 09:00:00</TIME></File></ALLFile></LIST>";
        let files = parse_novatek(body);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, "CARDV/MOVIE/2026_1124_101500_001.MP4", "newest first");
        assert_eq!((files[0].ext.as_str(), files[0].size), ("MP4", 12345));
        assert_eq!(files[0].shoot_date().as_deref(), Some("2026-11-24"), "the date comes from the list's time");
        assert_eq!(files[1].shoot_date().as_deref(), Some("2026-11-23"));
    }

    #[test]
    fn config_cgi_lists_keep_the_frame_size_for_videos() {
        let body = "<?xml version=\"1.0\"?><DCIM><file><name>/SD/Video/MOV_0001.MP4</name><format size=\"3840x2160\">mp4</format><size>2048</size><attr>RW</attr><time>2024-01-27 00:00:45</time></file>\
            <file><name>/SD/Photo/IMG_0002.JPG</name><format size=\"5120x3840\">jpeg</format><size>512</size><time>2024-01-28 10:00:00</time></file></DCIM>";
        let files = parse_config_cgi(body);
        assert_eq!(files[0].path, "SD/Video/MOV_0001.MP4");
        assert_eq!(files[0].resolution.as_deref(), Some("3840x2160"));
        assert_eq!(files[1].resolution, None, "photos keep no video resolution");
        assert_eq!(files[0].shoot_date().as_deref(), Some("2024-01-27"));
    }

    #[test]
    fn camera_times_are_read_in_every_shape_seen() {
        assert_eq!(camera_time("1970/01/02 00:00:00"), None, "before 1980 is a clock that was never set");
        assert_eq!(camera_time("2026-11-24 00:00:00"), Some(1_795_478_400));
        assert_eq!(camera_time("2026/11/24 00:00:10"), Some(1_795_478_410));
        assert_eq!(camera_time_rfc("Tue, 24 Nov 2026 00:00:00 GMT"), Some(1_795_478_400));
        assert_eq!(camera_time("not a date"), None);
    }

    #[test]
    fn download_paths_are_the_cameras_own_and_quoted() {
        let s = HttpCardSource::new(WifiCamera::default_for(Dialect::Novatek), std::sync::Arc::new(|_| {}));
        let f = MediaFile { path: "CARDV/MOVIE/A B.MP4".into(), ext: "MP4".into(), ..Default::default() };
        assert_eq!(s.path(&f), "/CARDV/MOVIE/A%20B.MP4");
        let c = HttpCardSource::new(WifiCamera::default_for(Dialect::Ccapi), std::sync::Arc::new(|_| {}));
        let g = MediaFile { path: "sd/100CANON/MVI_0001.MP4".into(), ext: "MP4".into(), ..Default::default() };
        assert_eq!(c.path(&g), "/ccapi/ver100/contents/sd/100CANON/MVI_0001.MP4");
        assert_eq!(s.address(), Some(("192.168.1.254".into(), 80)));
    }

    #[test]
    fn a_missing_network_name_is_said_plainly() {
        assert!(WifiPairing::new(" ", "x").error().unwrap().contains("Wi-Fi name"));
        assert_eq!(WifiPairing::new("SJ4000_AIR", "12345678").credentials().unwrap().ssid, "SJ4000_AIR");
    }
}
