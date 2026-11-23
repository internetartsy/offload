//! A stand-in GoPro for the tests: the Open GoPro HTTP API on localhost.
//!
//! Serves `/gopro/media/list` (one folder, a video, a photo and a burst with a
//! missing member), `/gopro/media/info`, `/gopro/camera/keep_alive` and
//! `/videos/DCIM/…` with Range support. Behaviour switches let a test make it
//! cut the first download short (resume), ignore Range (fresh copy) or count
//! keep-alive calls. Test code only; the app never sees it.

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sha2::{Digest, Sha256};

pub struct FakeGoPro {
    pub port: u16,
    pub file_size: usize,
    /// Cut each file's first GET after this many bytes.
    pub drop_after: Option<usize>,
    /// Answer a Range request with the whole file (200), as some servers do.
    pub ignore_range: bool,
    pub keep_alives: AtomicUsize,
    dropped: Mutex<HashSet<String>>,
    stop: AtomicBool,
}

/// What's on the stand-in card: (folder/file, created) for the files a client
/// should end up with, burst expanded (G0010046 is listed as missing).
pub const CARD: [(&str, i64); 5] = [
    ("100GOPRO/G0010047.JPG", 1_700_000_300),
    ("100GOPRO/G0010045.JPG", 1_700_000_300),
    ("100GOPRO/G0010044.JPG", 1_700_000_300),
    ("100GOPRO/GOPR0043.JPG", 1_700_000_200),
    ("100GOPRO/GX010042.MP4", 1_700_000_100),
];

impl FakeGoPro {
    pub fn start(file_size: usize, drop_after: Option<usize>, ignore_range: bool) -> std::io::Result<Arc<Self>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let cam = Arc::new(Self {
            port: listener.local_addr()?.port(),
            file_size,
            drop_after,
            ignore_range,
            keep_alives: AtomicUsize::new(0),
            dropped: Mutex::new(HashSet::new()),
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
                    Err(_) => std::thread::sleep(Duration::from_millis(10)),
                }
            }
        });
        Ok(cam)
    }

    /// The deterministic bytes of one file.
    pub fn content(&self, path: &str) -> Vec<u8> {
        let seed = Sha256::digest(path.as_bytes());
        seed.iter().copied().cycle().take(self.file_size).collect()
    }

    fn list(&self) -> String {
        let s = self.file_size;
        format!(
            r#"{{"id":"42","media":[{{"d":"100GOPRO","fs":[
              {{"n":"GX010042.MP4","cre":"1700000100","mod":"1700000100","glrv":"100","ls":"-1","s":"{s}"}},
              {{"n":"GOPR0043.JPG","cre":"1700000200","mod":"1700000200","s":"{s}"}},
              {{"n":"G0010044.JPG","g":"1","b":"44","l":"47","m":["46"],"t":"b","cre":"1700000300","mod":"1700000300","s":"{}"}}
            ]}}]}}"#,
            s * 3
        )
    }

    fn serve(&self, stream: TcpStream) -> std::io::Result<()> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut reader = BufReader::new(stream.try_clone()?);
        let mut line = String::new();
        reader.read_line(&mut line)?;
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
        let json = |out: &mut TcpStream, body: &str| out.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes());
        if path == "/gopro/media/list" {
            return json(&mut out, &self.list());
        }
        if path == "/gopro/camera/keep_alive" {
            self.keep_alives.fetch_add(1, Ordering::SeqCst);
            return json(&mut out, "{}");
        }
        if let Some(file) = path.strip_prefix("/gopro/media/info?path=") {
            if file.ends_with(".MP4") {
                return json(&mut out, r#"{"w":"3840","h":"2160","fps":"60000","fps_denom":"1001","ao":"auto"}"#);
            }
            return json(&mut out, r#"{"w":"5568","h":"4176"}"#);
        }
        let Some(file) = path.strip_prefix("/videos/DCIM/") else {
            return out.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        };
        if !CARD.iter().any(|(p, _)| *p == file) {
            return out.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        }
        let body = self.content(file);
        let start = if self.ignore_range { 0 } else { start.min(body.len()) };
        let chunk = &body[start..];
        let status = if start > 0 { "206 Partial Content" } else { "200 OK" };
        out.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n", chunk.len()).as_bytes())?;
        let cut = match self.drop_after {
            Some(limit) if chunk.len() > limit && self.dropped.lock().unwrap().insert(file.to_string()) => Some(limit),
            _ => None,
        };
        if let Some(limit) = cut {
            out.write_all(&chunk[..limit])?;
            return Ok(()); // closing mid-body: the client must resume
        }
        for piece in chunk.chunks(64 * 1024) {
            out.write_all(piece)?;
        }
        Ok(())
    }
}

impl Drop for FakeGoPro {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}
