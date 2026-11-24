//! A stand-in Wi-Fi-only camera for the tests: one HTTP server that speaks
//! any of the three listings (`Dialect`) over the same small card, serves
//! the files with Range support, and can cut each file's first download
//! short (resume) or ignore Range (a fresh copy). CCAPI hands out its folder
//! two files a page, so paging is exercised. Test code only.

#![allow(dead_code)]

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use offload_core::camera::wifi_cam::Dialect;
use sha2::{Digest, Sha256};

/// (name, recorded) on the card; times are the camera's own clock.
pub const CARD: [(&str, &str); 3] = [
    ("2026_1124_101500_001.MP4", "2026-11-24 10:15:00"),
    ("2026_1124_103000_002.MP4", "2026-11-24 10:30:00"),
    ("2026_1123_090000_003.JPG", "2026-11-23 09:00:00"),
];

pub struct FakeWifiCam {
    pub port: u16,
    pub dialect: Dialect,
    pub file_size: usize,
    pub drop_after: Option<usize>,
    pub ignore_range: bool,
    dropped: Mutex<HashSet<String>>,
    /// Every request line, to check nothing but reads was sent.
    pub seen: Mutex<Vec<String>>,
    stop: AtomicBool,
}

impl FakeWifiCam {
    pub fn start(dialect: Dialect, file_size: usize, drop_after: Option<usize>, ignore_range: bool) -> Arc<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let cam = Arc::new(Self {
            port: listener.local_addr().unwrap().port(),
            dialect,
            file_size,
            drop_after,
            ignore_range,
            dropped: Mutex::new(HashSet::new()),
            seen: Mutex::new(Vec::new()),
            stop: AtomicBool::new(false),
        });
        let c = cam.clone();
        std::thread::spawn(move || {
            while !c.stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let c = c.clone();
                        std::thread::spawn(move || {
                            let _ = c.serve(stream);
                        });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        cam
    }

    /// The camera's own path for a card file, as its server serves it.
    pub fn served_path(&self, name: &str) -> String {
        let folder = if name.ends_with(".JPG") { "PHOTO" } else { "MOVIE" };
        match self.dialect {
            Dialect::Novatek => format!("/CARDV/{folder}/{name}"),
            Dialect::ConfigCgi => format!("/SD/{}/{name}", if name.ends_with(".JPG") { "Photo" } else { "Video" }),
            Dialect::Ccapi => format!("/ccapi/ver100/contents/sd/100CANON/{name}"),
        }
    }

    /// The deterministic bytes of one file.
    pub fn content(&self, name: &str) -> Vec<u8> {
        let seed = Sha256::digest(name.as_bytes());
        seed.iter().copied().cycle().take(self.file_size).collect()
    }

    fn json(out: &mut TcpStream, body: &str) -> std::io::Result<()> {
        out.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes())
    }

    fn xml(out: &mut TcpStream, body: &str) -> std::io::Result<()> {
        out.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes())
    }

    fn listing(&self, path: &str) -> Option<String> {
        let s = self.file_size;
        match self.dialect {
            Dialect::Novatek if path == "/?custom=1&cmd=3015" => {
                let files: String = CARD
                    .iter()
                    .map(|(n, t)| format!("<File><NAME>{n}</NAME><FPATH>A:{}</FPATH><SIZE>{s}</SIZE><TIME>{}</TIME></File>", self.served_path(n).replace('/', "\\"), t.replace('-', "/")))
                    .collect();
                Some(format!("<?xml version=\"1.0\"?><LIST><ALLFile>{files}</ALLFile></LIST>"))
            }
            Dialect::ConfigCgi if path.starts_with("/cgi-bin/Config.cgi?action=dir") => {
                let video = path.contains("property=Video");
                let from_zero = path.contains("from=0");
                let files: String = CARD
                    .iter()
                    .filter(|(n, _)| from_zero && n.ends_with(".JPG") != video)
                    .map(|(n, t)| format!("<file><name>{}</name><format size=\"{}\">x</format><size>{s}</size><attr>RW</attr><time>{t}</time></file>", self.served_path(n), if video { "3840x2160" } else { "5120x3840" }))
                    .collect();
                Some(format!("<?xml version=\"1.0\"?><DCIM>{files}</DCIM>"))
            }
            Dialect::Ccapi => {
                let folder = "/ccapi/ver100/contents/sd/100CANON";
                let names: Vec<String> = CARD.iter().map(|(n, _)| format!("\"{folder}/{n}\"")).collect();
                match path {
                    "/ccapi" => Some(r#"{"ver100":[{"path":"/ccapi/ver100/deviceinformation","get":true},{"path":"/ccapi/ver100/contents","get":true}]}"#.into()),
                    "/ccapi/ver100/contents" => Some(r#"{"path":["/ccapi/ver100/contents/sd"]}"#.into()),
                    "/ccapi/ver100/contents/sd" => Some(format!(r#"{{"path":["{folder}"]}}"#)),
                    p if p == format!("{folder}?kind=number") => Some(format!(r#"{{"contentsnumber":{},"pagenumber":2}}"#, CARD.len())),
                    p if p == format!("{folder}?page=1") => Some(format!(r#"{{"path":[{}]}}"#, names[..2].join(","))),
                    p if p == format!("{folder}?page=2") => Some(format!(r#"{{"path":[{}]}}"#, names[2..].join(","))),
                    p if p.ends_with("?kind=info") => {
                        let name = p.trim_end_matches("?kind=info").rsplit('/').next()?;
                        let (_, t) = CARD.iter().find(|(n, _)| *n == name)?;
                        // RFC 1123, as Canon sends it.
                        let (date, time) = t.split_once(' ')?;
                        let mut d = date.split('-');
                        let (y, m, day) = (d.next()?, d.next()?, d.next()?);
                        let mon = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][m.parse::<usize>().ok()? - 1];
                        Some(format!(r#"{{"filesize":{s},"lastmodifieddate":"Tue, {day} {mon} {y} {time} GMT"}}"#))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn serve(&self, stream: TcpStream) -> std::io::Result<()> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut reader = BufReader::new(stream.try_clone()?);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if line.trim().is_empty() {
            return Ok(()); // a bare reachability check
        }
        self.seen.lock().unwrap().push(line.trim().to_string());
        let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
        let mut start = 0usize;
        loop {
            let mut h = String::new();
            if reader.read_line(&mut h)? == 0 || h.trim().is_empty() {
                break;
            }
            if let Some(v) = h.trim().strip_prefix("Range: bytes=") {
                start = v.split('-').next().and_then(|s| s.parse().ok()).unwrap_or(0);
            }
        }
        let mut out = stream;
        if let Some(body) = self.listing(&path) {
            return if body.starts_with('{') { Self::json(&mut out, &body) } else { Self::xml(&mut out, &body) };
        }
        let Some((name, _)) = CARD.iter().find(|(n, _)| self.served_path(n) == path) else {
            return out.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        };
        let body = self.content(name);
        let start = if self.ignore_range { 0 } else { start.min(body.len()) };
        let chunk = &body[start..];
        let status = if start > 0 { "206 Partial Content" } else { "200 OK" };
        out.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n", chunk.len()).as_bytes())?;
        if let Some(limit) = self.drop_after.filter(|l| chunk.len() > *l) {
            if self.dropped.lock().unwrap().insert(name.to_string()) {
                out.write_all(&chunk[..limit])?;
                return Ok(()); // closing mid-body: the job must resume
            }
        }
        for piece in chunk.chunks(64 * 1024) {
            out.write_all(piece)?;
        }
        Ok(())
    }
}

impl Drop for FakeWifiCam {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}
