//! A stand-in DJI camera for the tests only (it is not part of the app):
//! datalink over UDP plus the HTTP file API, on localhost.
//!
//! It speaks just enough of the protocol for [`CameraLink`](super::datalink::CameraLink)
//! to run unchanged (handshake, heartbeats, playback status, and a media list
//! streamed as `0x00/0x27` chunks) and serves deterministic file bytes over
//! `/v2?storage=N&path=…` with Range support. The file list is the captured
//! Osmo Pocket 4 Pro manifest (`fixtures/osmosis/op4_45.bin`, compiled in);
//! file sizes are scaled down so a demo copy takes seconds.
//! Port of the Python app's `camera/simulator.py` (tag `v1.1.1-python`).

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use offload_core::camera::datalink::udp_header;
use offload_core::camera::duml::{self, Frame};
use offload_core::camera::manifest::{self, INTERNAL_QUERY_CTR};
use offload_core::camera::pairing::WifiCredentials;

pub const DEMO_MANIFEST: &[u8] = include_bytes!("../../../fixtures/osmosis/op4_45.bin");
const CHUNK: usize = 400;

/// The 0x00/0x27 frames answering one list query: start, data…, end.
fn chunk_frames(counter: u8, data: &[u8]) -> Vec<Vec<u8>> {
    let frame = |kind: u8, seq: u16, chunk: &[u8]| {
        let mut payload = vec![0x4A, kind, 0, 0, counter, 0];
        payload.extend_from_slice(&seq.to_le_bytes());
        payload.extend_from_slice(&[0, 0]);
        payload.extend_from_slice(chunk);
        Frame::new(0x0201, 0x1000 + seq, duml::make_type(0x00, 0x27, 0x00), payload).encode()
    };
    let mut frames = vec![frame(0x04, 0, &[])];
    for (i, chunk) in data.chunks(CHUNK).enumerate() {
        frames.push(frame(0x01, i as u16 + 1, chunk));
    }
    let end = frames.len() as u16;
    frames.push(frame(0x03, end, &[]));
    frames
}

struct State {
    playback: bool,
    session: u16,
    channel: u16,
    dropped: HashSet<String>,
}

/// UDP datalink + HTTP media server on localhost.
pub struct FakeCamera {
    pub udp_port: u16,
    pub http_port: u16,
    pub poke_port: u16,
    pub file_size: usize,
    /// Cut each file's first GET after this many bytes, to exercise resume.
    pub drop_after: Option<usize>,
    /// Answer every GET with the whole file, as a camera without range support would.
    pub ignore_ranges: AtomicBool,
    /// The most GETs this camera served at the same moment.
    pub most_at_once: std::sync::atomic::AtomicUsize,
    serving: std::sync::atomic::AtomicUsize,
    files: HashSet<String>,
    manifest: Vec<u8>,
    state: Mutex<State>,
    stop: AtomicBool,
    udp: UdpSocket,
}

impl FakeCamera {
    pub fn start(file_size: usize, drop_after: Option<usize>) -> std::io::Result<Arc<Self>> {
        let udp = UdpSocket::bind("127.0.0.1:0")?;
        udp.set_read_timeout(Some(Duration::from_millis(100)))?;
        let http = TcpListener::bind("127.0.0.1:0")?;
        let poke = TcpListener::bind("127.0.0.1:0")?;
        let files = manifest::decode(DEMO_MANIFEST).iter().map(|f| f.remote_path()).collect();
        let cam = Arc::new(Self {
            udp_port: udp.local_addr()?.port(),
            http_port: http.local_addr()?.port(),
            poke_port: poke.local_addr()?.port(),
            file_size,
            drop_after,
            ignore_ranges: AtomicBool::new(false),
            most_at_once: std::sync::atomic::AtomicUsize::new(0),
            serving: std::sync::atomic::AtomicUsize::new(0),
            files,
            manifest: DEMO_MANIFEST.to_vec(),
            state: Mutex::new(State { playback: false, session: 0, channel: 0x5000, dropped: HashSet::new() }),
            stop: AtomicBool::new(false),
            udp,
        });
        let c = cam.clone();
        std::thread::spawn(move || c.udp_loop());
        let c = cam.clone();
        http.set_nonblocking(true)?;
        std::thread::spawn(move || c.http_loop(http));
        poke.set_nonblocking(true)?;
        let c = cam.clone();
        std::thread::spawn(move || {
            while !c.stop.load(Ordering::SeqCst) {
                if let Ok((mut s, _)) = poke.accept() {
                    let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
                    let mut buf = [0u8; 256];
                    let _ = s.read(&mut buf);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        Ok(cam)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// The deterministic bytes of one file.
    pub fn content(&self, path: &str) -> Vec<u8> {
        let seed = Sha256::digest(path.as_bytes());
        seed.iter().copied().cycle().take(self.file_size).collect()
    }

    fn send(&self, addr: SocketAddr, pkt_type: u8, payload: &[u8]) {
        let (session, channel) = {
            let mut st = self.state.lock().unwrap();
            st.channel = st.channel.wrapping_add(8);
            (st.session, st.channel)
        };
        let mut packet = udp_header(pkt_type, payload.len(), session, channel);
        packet.extend_from_slice(payload);
        let _ = self.udp.send_to(&packet, addr);
    }

    fn status(&self, addr: SocketAddr) {
        let flags: u32 = if self.state.lock().unwrap().playback { 0x4000_0000 } else { 0 };
        let mut payload = flags.to_le_bytes().to_vec();
        payload.push(0);
        payload.extend_from_slice(&61035u32.to_le_bytes());
        payload.extend_from_slice(&40211u32.to_le_bytes());
        let mut body = vec![0u8; 12];
        body.extend(Frame::new(0x0201, 0x2000, duml::make_type(0x02, 0x80, 0x00), payload).encode());
        self.send(addr, 0x01, &body);
        let mut heartbeat = vec![0u8; 26];
        heartbeat[2..4].copy_from_slice(&0x7000u16.to_le_bytes());
        heartbeat[10..12].copy_from_slice(&0x7000u16.to_le_bytes());
        self.send(addr, 0x01, &heartbeat); // 34-byte window frame
    }

    fn reply(&self, addr: SocketAddr, frame: &Frame, payload: Vec<u8>) {
        let mut body = vec![0u8; 12];
        body.extend(frame.response(Some(payload)).encode());
        self.send(addr, 0x01, &body);
    }

    fn udp_loop(&self) {
        let mut buf = vec![0u8; 65536];
        let mut peer = None;
        let mut last_status = Instant::now() - Duration::from_secs(1);
        while !self.stop.load(Ordering::SeqCst) {
            if let Ok((n, addr)) = self.udp.recv_from(&mut buf) {
                peer = Some(addr);
                self.handle(&buf[..n].to_vec(), addr);
            }
            if let Some(addr) = peer {
                if last_status.elapsed() > Duration::from_millis(300) {
                    last_status = Instant::now();
                    self.status(addr);
                }
            }
        }
    }

    fn handle(&self, data: &[u8], addr: SocketAddr) {
        if data.len() < 8 {
            return;
        }
        let pkt_type = data[6];
        if pkt_type == 0x00 {
            {
                let mut st = self.state.lock().unwrap();
                st.session = u16::from_le_bytes([data[2], data[3]]);
                let ch = if data.len() >= 10 { u16::from_le_bytes([data[8], data[9]]) } else { 0 };
                st.channel = if ch == 0 { 0x5000 } else { ch };
            }
            self.send(addr, 0x00, &data[8.min(data.len())..]);
            return;
        }
        if pkt_type != 0x05 || data.len() <= 20 {
            return;
        }
        for frame in duml::scan(&data[20..]) {
            match (frame.cmd_set(), frame.cmd_id()) {
                (0x02, 0x0C) => {
                    self.state.lock().unwrap().playback = frame.payload.last() == Some(&1);
                    self.reply(addr, &frame, vec![0]);
                    self.status(addr);
                }
                (0x00, 0x26) if frame.payload.starts_with(&[0x4A, 0x00]) => {
                    let counter = frame.payload[4];
                    let cursor = u32::from_le_bytes([frame.payload[10], frame.payload[11], frame.payload[12], frame.payload[13]]);
                    let newest = cursor == 0x0000_0001 || cursor == 0x4000_0001;
                    let frames = if counter == INTERNAL_QUERY_CTR && newest {
                        chunk_frames(counter, &self.manifest)
                    } else {
                        let all = chunk_frames(counter, &[]);
                        vec![all[0].clone(), all[all.len() - 1].clone()]
                    };
                    for f in frames {
                        let mut body = vec![0u8; 12];
                        body.extend(f);
                        self.send(addr, 0x01, &body);
                    }
                }
                _ if frame.is_request() => self.reply(addr, &frame, vec![0]),
                _ => {}
            }
        }
    }

    fn http_loop(self: Arc<Self>, listener: TcpListener) {
        while !self.stop.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let cam = self.clone();
                    std::thread::spawn(move || {
                        let _ = cam.serve(stream);
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    }

    fn target(&self, path: &str) -> Option<String> {
        let query = path.strip_prefix("/v2?")?;
        let params: HashMap<&str, &str> = query.split('&').filter_map(|kv| kv.split_once('=')).collect();
        let file = params.get("path").copied().unwrap_or("").replace("%2F", "/");
        let storage: u8 = params.get("storage").and_then(|s| s.parse().ok()).unwrap_or(0);
        (self.files.contains(&file) && storage == 1).then_some(file)
    }

    fn serve(&self, stream: TcpStream) -> std::io::Result<()> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut reader = BufReader::new(stream.try_clone()?);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let mut parts = line.split_whitespace();
        let (method, path) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
        let mut range: Option<(usize, Option<usize>)> = None;
        loop {
            let mut h = String::new();
            if reader.read_line(&mut h)? == 0 || h.trim().is_empty() {
                break;
            }
            if let Some(v) = h.trim().strip_prefix("Range: bytes=") {
                let (first, last) = v.split_once('-').unwrap_or((v, ""));
                range = Some((first.parse().unwrap_or(0), last.parse().ok()));
            }
        }
        if self.ignore_ranges.load(Ordering::SeqCst) {
            range = None;
        }
        let mut out = stream;
        let Some(file) = self.target(&path) else {
            return out.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        };
        if method == "HEAD" {
            return out.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", self.file_size).as_bytes());
        }
        let body = self.content(&file);
        let (start, end) = match range {
            Some((first, last)) => (first.min(body.len()), last.map_or(body.len(), |l| (l + 1).min(body.len()))),
            None => (0, body.len()),
        };
        let chunk = &body[start..end.max(start)];
        let status = if range.is_some() { "206 Partial Content" } else { "200 OK" };
        let now = self.serving.fetch_add(1, Ordering::SeqCst) + 1;
        self.most_at_once.fetch_max(now, Ordering::SeqCst);
        let _served = Served(&self.serving);
        out.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n", chunk.len()).as_bytes())?;
        let cut = {
            let mut st = self.state.lock().unwrap();
            match self.drop_after {
                Some(limit) if chunk.len() > limit && st.dropped.insert(file.clone()) => Some(limit),
                _ => None,
            }
        };
        if let Some(limit) = cut {
            out.write_all(&chunk[..limit])?;
            return Ok(()); // closing mid-body: the client must resume
        }
        for piece in chunk.chunks(64 * 1024) {
            out.write_all(piece)?;
            std::thread::sleep(Duration::from_millis(4)); // camera-like pacing so progress is visible
        }
        Ok(())
    }
}

/// Counts a GET as finished however `serve` returns.
struct Served<'a>(&'a std::sync::atomic::AtomicUsize);

impl Drop for Served<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Drop for FakeCamera {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Plays the Bluetooth stage: connect, ask for approval, hand over credentials.
pub struct FakePairing {
    on_event: Arc<dyn Fn(&str) + Send + Sync>,
    approve_after: Duration,
    credentials: Arc<Mutex<Option<WifiCredentials>>>,
    closed: Arc<AtomicBool>,
}

impl FakePairing {
    pub fn new(on_event: Arc<dyn Fn(&str) + Send + Sync>, approve_after: Duration) -> Self {
        Self { on_event, approve_after, credentials: Arc::new(Mutex::new(None)), closed: Arc::new(AtomicBool::new(false)) }
    }
}

impl offload_core::camera::job::Pairing for FakePairing {
    fn start(&mut self) {
        let (on_event, after, creds, closed) = (self.on_event.clone(), self.approve_after, self.credentials.clone(), self.closed.clone());
        std::thread::spawn(move || {
            let wait = |d: Duration| {
                let end = Instant::now() + d;
                while Instant::now() < end {
                    if closed.load(Ordering::SeqCst) {
                        return false;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                true
            };
            for (delay, name) in [(Duration::from_millis(400), "connected"), (Duration::from_millis(600), "approve"), (after, "paired")] {
                if !wait(delay) {
                    return;
                }
                on_event(name);
            }
            if !wait(Duration::from_millis(800)) {
                return;
            }
            *creds.lock().unwrap() = Some(WifiCredentials { ssid: "OsmoPocket4P-DEMO".into(), password: "demo-password".into() });
            on_event("credentials");
        });
    }

    fn credentials(&self) -> Option<WifiCredentials> {
        self.credentials.lock().unwrap().clone()
    }

    fn error(&self) -> Option<String> {
        None
    }

    fn close(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

/// A complete offload environment backed by a [`FakeCamera`]: what the
/// end-to-end tests run against.
pub fn demo_environment(cam: &Arc<FakeCamera>, destination: std::path::PathBuf, sort_by_quality: bool, choose: bool, approve_after: Duration) -> offload_core::camera::job::Environment {
    use offload_core::camera::job::SortMode;
    use offload_core::camera::datalink::CameraLink;
    use offload_core::camera::job::{DjiSource, Environment};
    let (udp, poke, http) = (cam.udp_port, cam.poke_port, cam.http_port);
    Environment {
        destination,
        pairing: Box::new(move |_address, on_event, _log| Box::new(FakePairing::new(on_event, approve_after))),
        join: Box::new(|_creds, _log| true),
        reachable: Box::new(|| true),
        source: Box::new(move |model, log| {
            Box::new(DjiSource::new(model.clone(), Box::new(move |m, l| CameraLink::with_poke_port(udp, m.tcp_poke, "127.0.0.1", poke, l)), log))
        }),
        http_host: "127.0.0.1".into(),
        http_port: http,
        free_space: Box::new(|_| 1 << 40), // 1 TB: tests must not depend on this Mac's disk
        pair_timeout: Duration::from_secs(30),
        reserve_bytes: 0,
        sort_mode: if sort_by_quality { SortMode::ByQuality } else { SortMode::Flat },
        verify_checksum: false,
        cleanup_after_copy: false,
        manual_join_timeout: Duration::from_secs(5),
        choose,
        log_file: None,
        mirror: None,
        free_cap: None,
        rejoin: Box::new(|_| {}),
        parallel: offload_core::camera::job::Parallel::OFF,
    }
}
