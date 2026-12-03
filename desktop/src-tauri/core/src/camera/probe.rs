//! Find out what a Wi-Fi-only camera speaks, before anyone writes a driver.
//!
//! Run while this computer is on the camera's own Wi-Fi (joined by hand). For
//! each likely address it checks which ports answer, then asks the questions
//! of the three file-server interfaces seen on budget and compact cameras:
//!
//! - [`Dialect::Ccapi`] — Canon's documented Camera Control API (JSON on 8080).
//! - [`Dialect::Novatek`] — `/?custom=1&cmd=…` on port 80 (SJCAM SJ4000 WiFi
//!   and many rebadged action cameras), XML file list from `cmd=3015`.
//! - [`Dialect::ConfigCgi`] — `/cgi-bin/Config.cgi?action=dir…` (the AKASO
//!   EK7000 and other AKASO GO cameras), XML file list.
//!
//! **Read-only.** Every request is a GET that lists or describes; nothing is
//! downloaded, recorded, deleted or changed. The one file request is a
//! `Range: bytes=0-0` on the first listed file, to learn whether downloads can
//! resume, and it reads a single byte. Every answer is kept, so a capture can
//! become a test fixture and a stand-in camera for the driver that follows.
//!
//! The command-line front end is `examples/probe_wifi_camera.rs`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

/// Where these cameras usually put themselves when they make their own
/// network. The computer's gateway (the camera, on its own Wi-Fi) goes first.
pub const KNOWN_HOSTS: [&str; 8] = ["192.168.1.254", "192.72.1.1", "192.168.169.1", "192.168.1.1", "192.168.1.2", "192.168.0.1", "192.168.42.1", "192.168.25.1"];

/// Ports worth knowing about, and what an open one suggests.
pub const PORTS: [(u16, &str); 7] = [
    (80, "HTTP (Novatek / Config.cgi file servers)"),
    (8080, "HTTP, alternate (Canon CCAPI)"),
    (443, "HTTPS (CCAPI over TLS on some Canon bodies)"),
    (554, "RTSP (live view)"),
    (8192, "Novatek live view"),
    (15740, "PTP/IP (iCatch chips, older Canon/Nikon Wi-Fi): not HTTP, needs its own driver"),
    (3333, "Novatek command socket"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Ccapi,
    Novatek,
    ConfigCgi,
}

impl Dialect {
    pub fn name(self) -> &'static str {
        match self {
            Dialect::Ccapi => "Canon CCAPI",
            Dialect::Novatek => "Novatek (?custom=1&cmd=)",
            Dialect::ConfigCgi => "Config.cgi (AKASO GO family)",
        }
    }
}

/// Which ports to use for each interface. The real ones by default; tests
/// point them at stand-in cameras on localhost.
#[derive(Debug, Clone)]
pub struct Options {
    pub http_port: u16,
    pub ccapi_port: u16,
    pub scan_ports: Vec<u16>,
    pub timeout: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Self { http_port: 80, ccapi_port: 8080, scan_ports: PORTS.iter().map(|(p, _)| *p).collect(), timeout: Duration::from_secs(2) }
    }
}

/// One answer, kept whole so it can be read later or become a fixture.
#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// One question asked, and what came back.
#[derive(Debug, Clone)]
pub struct Attempt {
    pub label: String,
    pub host: String,
    pub port: u16,
    pub path: String,
    pub reply: Result<Reply, String>,
}

/// An interface that answered like itself.
#[derive(Debug, Clone)]
pub struct Finding {
    pub dialect: Dialect,
    pub host: String,
    pub port: u16,
    /// Paths of the first files listed, as the camera serves them.
    pub files: Vec<String>,
    /// Some(true) when a `Range` request got 206: downloads can resume.
    pub resumes: Option<bool>,
}

#[derive(Debug, Default)]
pub struct Report {
    pub open_ports: Vec<(String, u16)>,
    pub attempts: Vec<Attempt>,
    pub findings: Vec<Finding>,
}

/// GET with a short timeout and a body cap; `range` asks for one byte at an
/// offset and stops reading after it.
pub fn fetch(host: &str, port: u16, path: &str, timeout: Duration, range: Option<u64>) -> Result<Reply, String> {
    let addr: SocketAddr = format!("{host}:{port}").parse().map_err(|e| format!("{e}"))?;
    let mut stream = TcpStream::connect_timeout(&addr, timeout).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(timeout * 3)).map_err(|e| e.to_string())?;
    stream.set_write_timeout(Some(timeout)).map_err(|e| e.to_string())?;
    let mut head = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nUser-Agent: Offload-probe\r\n");
    if let Some(at) = range {
        head.push_str(&format!("Range: bytes={at}-{at}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    let status = line.split_whitespace().nth(1).and_then(|s| s.parse().ok()).ok_or_else(|| format!("not HTTP: {}", line.trim()))?;
    let mut headers = Vec::new();
    for _ in 0..128 {
        line.clear();
        if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 || line.trim_end().is_empty() {
            break;
        }
        if let Some((k, v)) = line.trim_end().split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let length: Option<usize> = headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("content-length")).and_then(|(_, v)| v.parse().ok());
    // A listing is small; a file is not. Never read more than the cap, and
    // only one byte when a range was asked for.
    let cap = if range.is_some() { 1 } else { 4 * 1024 * 1024 };
    let want = length.map_or(cap, |n| n.min(cap));
    let mut body = Vec::new();
    let _ = reader.take(want as u64).read_to_end(&mut body);
    Ok(Reply { status, headers, body })
}

/// Is anything listening there? A plain connect, no data sent.
pub fn port_open(host: &str, port: u16, timeout: Duration) -> bool {
    format!("{host}:{port}").parse::<SocketAddr>().is_ok_and(|addr| TcpStream::connect_timeout(&addr, timeout).is_ok())
}

/// The addresses to try, in order: any the person named, the gateway, then
/// the usual defaults. No repeats.
pub fn candidate_hosts(named: &[String], gateway: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for h in named.iter().map(String::as_str).chain(gateway).chain(KNOWN_HOSTS) {
        if !h.is_empty() && !out.iter().any(|o| o == h) {
            out.push(h.to_string());
        }
    }
    out
}

/// Does this answer look like that interface? Pure, so it is tested on the
/// captured bodies directly.
pub fn recognise(dialect: Dialect, reply: &Reply) -> bool {
    if reply.status != 200 {
        return false;
    }
    let body = reply.text();
    match dialect {
        // The CCAPI root lists its API versions: {"ver100":[{"path":"/ccapi/ver100/…"}]}
        Dialect::Ccapi => body.contains("\"ver1") && body.contains("/ccapi/"),
        Dialect::Novatek => {
            let b = body.to_ascii_uppercase();
            b.contains("<FUNCTION>") || b.contains("<LIST>") || b.contains("<ALLFILE>")
        }
        Dialect::ConfigCgi => body.contains("<file>") && body.contains("<name>"),
    }
}

/// The file paths in a listing, as the camera serves them for download.
pub fn files_in(dialect: Dialect, body: &str) -> Vec<String> {
    match dialect {
        // {"path":["/ccapi/ver100/contents/sd/100CANON/IMG_0001.JPG", …]}
        Dialect::Ccapi => quoted_after(body, "\"path\"").into_iter().filter(|p| p.contains('.')).collect(),
        // <FPATH>A:\CARDV\MOVIE\2024_0101_000000_001.MP4</FPATH> → /CARDV/MOVIE/…
        Dialect::Novatek => between_all(body, "<FPATH>", "</FPATH>")
            .into_iter()
            .map(|p| {
                let p = p.trim().replace('\\', "/");
                let p = p.split_once(":/").map_or(p.as_str(), |(_, rest)| rest).to_string();
                if p.starts_with('/') { p } else { format!("/{p}") }
            })
            .collect(),
        // <file><name>/SD/Video/MOV_0001.MP4</name>…
        Dialect::ConfigCgi => between_all(body, "<name>", "</name>").into_iter().map(|p| p.trim().to_string()).collect(),
    }
}

/// CCAPI's folder entries in a contents listing (paths with no dot).
pub fn ccapi_folders(body: &str) -> Vec<String> {
    quoted_after(body, "\"path\"").into_iter().filter(|p| !p.rsplit('/').next().unwrap_or("").contains('.')).collect()
}

/// The newest CCAPI version that offers `contents`, from the root listing.
pub fn ccapi_contents_root(root_body: &str) -> String {
    let mut best: Option<String> = None;
    for p in quoted_after(root_body, "\"path\"") {
        if let Some(rest) = p.strip_prefix("/ccapi/") {
            if let Some((ver, tail)) = rest.split_once('/') {
                if tail.starts_with("contents") && best.as_deref().is_none_or(|b| ver > b) {
                    best = Some(ver.to_string());
                }
            }
        }
    }
    format!("/ccapi/{}/contents", best.unwrap_or_else(|| "ver100".into()))
}

fn between_all(s: &str, open: &str, close: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(a) = rest.find(open) {
        let after = &rest[a + open.len()..];
        let Some(b) = after.find(close) else { break };
        out.push(after[..b].to_string());
        rest = &after[b + close.len()..];
    }
    out
}

/// Every quoted string in the JSON array or value that follows `key`, across
/// the whole body (enough for CCAPI's flat listings; no JSON parser needed).
fn quoted_after(s: &str, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(k) = rest.find(key) {
        let after = &rest[k + key.len()..];
        let end = after.find(['}', ']']).map_or(after.len(), |e| e + 1);
        let mut seg = &after[..end];
        while let Some(a) = seg.find('"') {
            let tail = &seg[a + 1..];
            let Some(b) = tail.find('"') else { break };
            let value = tail[..b].replace("\\/", "/");
            if value.starts_with('/') {
                out.push(value);
            }
            seg = &tail[b + 1..];
        }
        rest = &after[end.min(after.len())..];
    }
    out
}

/// Ask every likely address. `log` hears each step as it happens.
pub fn probe(hosts: &[String], opts: &Options, log: &dyn Fn(&str)) -> Report {
    let mut report = Report::default();
    for host in hosts {
        let open: Vec<u16> = opts.scan_ports.iter().copied().filter(|p| port_open(host, *p, opts.timeout)).collect();
        if open.is_empty() {
            log(&format!("{host}: nothing answers"));
            continue;
        }
        log(&format!("{host}: open ports {open:?}"));
        report.open_ports.extend(open.iter().map(|p| (host.clone(), *p)));
        let ask = |report: &mut Report, label: &str, port: u16, path: &str| -> Option<Reply> {
            let reply = fetch(host, port, path, opts.timeout, None);
            log(&format!("  {label}: {}", match &reply { Ok(r) => format!("{} ({} bytes)", r.status, r.body.len()), Err(e) => e.clone() }));
            report.attempts.push(Attempt { label: label.into(), host: host.clone(), port, path: path.into(), reply: reply.clone() });
            reply.ok()
        };

        if open.contains(&opts.http_port) {
            ask(&mut report, "index", opts.http_port, "/");
            ask(&mut report, "novatek-version", opts.http_port, "/?custom=1&cmd=3012");
            if let Some(r) = ask(&mut report, "novatek-list", opts.http_port, "/?custom=1&cmd=3015") {
                if recognise(Dialect::Novatek, &r) {
                    let files = files_in(Dialect::Novatek, &r.text());
                    report.findings.push(Finding { dialect: Dialect::Novatek, host: host.clone(), port: opts.http_port, files, resumes: None });
                }
            }
            let mut cgi_files = Vec::new();
            let mut cgi_seen = false;
            for kind in ["Video", "Photo"] {
                let path = format!("/cgi-bin/Config.cgi?action=dir&property={kind}&format=all&count=20&from=0");
                if let Some(r) = ask(&mut report, &format!("configcgi-{}", kind.to_lowercase()), opts.http_port, &path) {
                    if recognise(Dialect::ConfigCgi, &r) {
                        cgi_seen = true;
                        cgi_files.extend(files_in(Dialect::ConfigCgi, &r.text()));
                    }
                }
            }
            if cgi_seen {
                report.findings.push(Finding { dialect: Dialect::ConfigCgi, host: host.clone(), port: opts.http_port, files: cgi_files, resumes: None });
            }
        }

        if open.contains(&opts.ccapi_port) {
            if let Some(root) = ask(&mut report, "ccapi-root", opts.ccapi_port, "/ccapi") {
                if recognise(Dialect::Ccapi, &root) {
                    let contents = ccapi_contents_root(&root.text());
                    ask(&mut report, "ccapi-deviceinformation", opts.ccapi_port, &contents.replace("/contents", "/deviceinformation"));
                    let mut files = Vec::new();
                    if let Some(stores) = ask(&mut report, "ccapi-contents", opts.ccapi_port, &contents) {
                        // contents → storage (sd) → folder (100CANON) → files
                        'walk: for store in ccapi_folders(&stores.text()).into_iter().take(2) {
                            let Some(dirs) = ask(&mut report, "ccapi-storage", opts.ccapi_port, &store) else { continue };
                            for dir in ccapi_folders(&dirs.text()).into_iter().take(2) {
                                if let Some(list) = ask(&mut report, "ccapi-folder", opts.ccapi_port, &dir) {
                                    files.extend(files_in(Dialect::Ccapi, &list.text()));
                                    if !files.is_empty() {
                                        break 'walk;
                                    }
                                }
                            }
                        }
                    }
                    report.findings.push(Finding { dialect: Dialect::Ccapi, host: host.clone(), port: opts.ccapi_port, files, resumes: None });
                }
            }
        }
    }

    // Can a dropped download carry on? One byte from the first file of each.
    for f in &mut report.findings {
        let Some(path) = f.files.first() else { continue };
        let reply = fetch(&f.host, f.port, path, opts.timeout, Some(0));
        f.resumes = reply.as_ref().ok().map(|r| r.status == 206);
        log(&format!("{} range check on {path}: {}", f.dialect.name(), match &reply { Ok(r) => r.status.to_string(), Err(e) => e.clone() }));
        report.attempts.push(Attempt { label: "range-check".into(), host: f.host.clone(), port: f.port, path: path.clone(), reply });
    }
    report
}

impl Report {
    /// Plain words: what answered, and what that means for a driver.
    pub fn summary(&self) -> String {
        let mut s = String::new();
        if self.open_ports.is_empty() {
            s.push_str("Nothing answered on any address. Is this computer on the camera's Wi-Fi?\n");
            return s;
        }
        s.push_str("Open ports:\n");
        for (host, port) in &self.open_ports {
            let what = PORTS.iter().find(|(p, _)| p == port).map_or("", |(_, w)| w);
            s.push_str(&format!("  {host}:{port}  {what}\n"));
        }
        s.push('\n');
        if self.findings.is_empty() {
            s.push_str("No known file-server interface answered. Keep this folder: the saved answers show what the camera does serve.\n");
            if self.open_ports.iter().any(|(_, p)| *p == 15740) {
                s.push_str("Port 15740 is open: likely PTP/IP (an iCatch chip, as in iSmart DV cameras). That is not HTTP; it needs its own driver.\n");
            }
        }
        for f in &self.findings {
            s.push_str(&format!("{} at {}:{}\n", f.dialect.name(), f.host, f.port));
            s.push_str(&format!("  files listed: {}\n", f.files.len()));
            for p in f.files.iter().take(5) {
                s.push_str(&format!("    {p}\n"));
            }
            s.push_str(&format!(
                "  resumable downloads: {}\n",
                match f.resumes {
                    Some(true) => "yes (206 on a Range request)",
                    Some(false) => "no (Range ignored)",
                    None if f.files.is_empty() => "not checked (no files on the card)",
                    None => "not checked",
                }
            ));
        }
        s
    }

    /// Write every answer, byte for byte, and the summary, into `dir`.
    /// Never overwrites: refuses a folder that already has a summary.
    pub fn save(&self, dir: &Path, camera: &str) -> std::io::Result<()> {
        if dir.join("summary.txt").exists() {
            return Err(std::io::Error::other(format!("{} already holds a probe; pick another folder", dir.display())));
        }
        std::fs::create_dir_all(dir)?;
        let mut head = format!("Wi-Fi camera probe: {camera}\n\n");
        head.push_str(&self.summary());
        head.push_str("\nAnswers (one file each, NN-label):\n");
        for (i, a) in self.attempts.iter().enumerate() {
            let stem = format!("{:02}-{}", i + 1, a.label);
            let mut meta = format!("GET http://{}:{}{}\n", a.host, a.port, a.path);
            match &a.reply {
                Ok(r) => {
                    meta.push_str(&format!("status {}\n", r.status));
                    for (k, v) in &r.headers {
                        meta.push_str(&format!("{k}: {v}\n"));
                    }
                    std::fs::write(dir.join(format!("{stem}.body")), &r.body)?;
                }
                Err(e) => meta.push_str(&format!("no answer: {e}\n")),
            }
            std::fs::write(dir.join(format!("{stem}.txt")), &meta)?;
            head.push_str(&format!("  {stem}  {} {}\n", a.port, a.path));
        }
        std::fs::write(dir.join("summary.txt"), head)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(body: &str) -> Reply {
        Reply { status: 200, headers: vec![], body: body.as_bytes().to_vec() }
    }

    #[test]
    fn each_interface_is_told_apart() {
        let novatek = ok("<?xml version=\"1.0\"?><LIST><ALLFile><File><NAME>2024_0101_000000_001.MP4</NAME><FPATH>A:\\CARDV\\MOVIE\\2024_0101_000000_001.MP4</FPATH></File></ALLFile></LIST>");
        let cgi = ok("<?xml version=\"1.0\"?><DCIM><file><name>/SD/Video/MOV_0001.MP4</name><size>1024</size></file></DCIM>");
        let ccapi = ok(r#"{"ver100":[{"path":"/ccapi/ver100/contents","get":true}]}"#);
        for (reply, want) in [(&novatek, Dialect::Novatek), (&cgi, Dialect::ConfigCgi), (&ccapi, Dialect::Ccapi)] {
            for d in [Dialect::Novatek, Dialect::ConfigCgi, Dialect::Ccapi] {
                assert_eq!(recognise(d, reply), d == want, "{d:?} on {want:?}");
            }
        }
        assert!(!recognise(Dialect::Ccapi, &Reply { status: 404, ..ccapi }));
    }

    #[test]
    fn file_paths_come_out_as_the_camera_serves_them() {
        let novatek = "<File><FPATH>A:\\CARDV\\MOVIE\\A.MP4</FPATH></File><File><FPATH>A:\\CARDV\\PHOTO\\B.JPG</FPATH></File>";
        assert_eq!(files_in(Dialect::Novatek, novatek), vec!["/CARDV/MOVIE/A.MP4", "/CARDV/PHOTO/B.JPG"]);
        assert_eq!(files_in(Dialect::ConfigCgi, "<file><name>/SD/Photo/IMG1.JPG</name></file>"), vec!["/SD/Photo/IMG1.JPG"]);
        let ccapi = r#"{"path":["\/ccapi\/ver100\/contents\/sd\/100CANON\/IMG_0001.JPG","/ccapi/ver100/contents/sd/100CANON/MVI_0002.MP4"]}"#;
        assert_eq!(files_in(Dialect::Ccapi, ccapi), vec!["/ccapi/ver100/contents/sd/100CANON/IMG_0001.JPG", "/ccapi/ver100/contents/sd/100CANON/MVI_0002.MP4"]);
        assert_eq!(ccapi_folders(r#"{"path":["/ccapi/ver100/contents/sd"]}"#), vec!["/ccapi/ver100/contents/sd"]);
    }

    #[test]
    fn the_newest_ccapi_contents_version_is_used() {
        let root = r#"{"ver100":[{"path":"/ccapi/ver100/contents"}],"ver110":[{"path":"/ccapi/ver110/contents"},{"path":"/ccapi/ver110/shooting/control"}]}"#;
        assert_eq!(ccapi_contents_root(root), "/ccapi/ver110/contents");
        assert_eq!(ccapi_contents_root("{}"), "/ccapi/ver100/contents");
    }

    #[test]
    fn hosts_are_tried_named_first_then_gateway_then_defaults() {
        let hosts = candidate_hosts(&["10.0.0.9".into()], Some("192.72.1.1"));
        assert_eq!(&hosts[..3], ["10.0.0.9", "192.72.1.1", "192.168.1.254"]);
        assert_eq!(hosts.iter().filter(|h| *h == "192.72.1.1").count(), 1, "no repeats");
    }
}
