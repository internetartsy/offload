//! The camera's UDP "datalink": handshake, registration, playback mode, media list.
//!
//! Once the computer is on the camera's Wi-Fi, the camera listens on UDP
//! (`9004` on most bodies) at `192.168.2.1`. Each packet is
//! `[8B transport header][12B routing header][DUML frame]`.
//!
//! It is a sliding-window transport. The details that matter, all from the
//! Osmosis notes (`DumlTransport.kt` / `CameraSession.kt`, MIT):
//!
//! * the handshake proposes a random, 8-aligned base sequence;
//! * our send sequence advances by 8 per packet and restarts at the camera's
//!   channel + 8 once its heartbeats have been drained;
//! * every command's routing header carries our *own* previous sequence as
//!   the ack — never the camera's — or writes are silently dropped;
//! * the camera will not keep streaming a window it does not see
//!   acknowledged, so the ACK echoes its download cursor back.
//!
//! Only reads are used (list + keep-alive); nothing on the card is changed.
//! Port of `desktop/camera/datalink.py`.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rand::Rng;

use super::duml::{self, Frame};
use super::manifest::{self, MediaFile, INTERNAL_QUERY_CTR, INTERNAL_STORE, SD_QUERY_CTR, SD_STORE};
use super::pairing::{app_device_info, pairing_frame, APP_IDENTIFIER};

pub const CAMERA_IP: &str = "192.168.2.1";
pub const PAGE_SIZE: u8 = 45;
pub const NEWEST_SD: u32 = 0x0000_0001;
pub const NEWEST_INTERNAL: u32 = 0x4000_0001;
pub const MAX_PAGES: usize = 200;

pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn handshake_template() -> Vec<u8> {
    unhex("000064006400c005140000640000019001c005140000640014006400c00514000064000101040102")
}
fn app_presence() -> Vec<u8> {
    unhex("170046237c415050000000000002")
}
fn list_template() -> Vec<u8> {
    unhex("4a002a10010000000000010000002d000d0100ffffffffffffffff000100000000000000000000000000")
}
fn list_trigger() -> Vec<u8> {
    unhex("4a040e1001000000000001000000")
}

pub fn udp_header(pkt_type: u8, payload_len: usize, session_id: u16, seq: u16) -> Vec<u8> {
    let total = 8 + payload_len;
    let w0: u16 = 0x8000 | (total as u16 & 0x3FFF);
    let mut head = Vec::with_capacity(8);
    head.extend_from_slice(&w0.to_le_bytes());
    head.extend_from_slice(&session_id.to_le_bytes());
    head.extend_from_slice(&seq.to_le_bytes());
    head.push(pkt_type);
    let xor = head.iter().fold(0u8, |a, b| a ^ b);
    head.push(xor);
    head
}

pub fn routing_header(seq: u16, counter: u32) -> Vec<u8> {
    let ack = seq.wrapping_sub(8);
    let mut out = Vec::with_capacity(12);
    out.extend_from_slice(&ack.to_le_bytes());
    out.extend_from_slice(&seq.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&[(counter & 0xFF) as u8, 0x01, 0x00, 0x00]);
    out
}

pub fn list_command(counter: u8, cursor: u32, page_size: u8) -> Vec<u8> {
    let mut cmd = list_template();
    cmd[4] = counter;
    cmd[10..14].copy_from_slice(&cursor.to_le_bytes());
    cmd[14] = page_size;
    cmd
}

/// How much the camera may send before this computer reads it (4 MB). The
/// default (often 200 KB or less) drops part of a burst while the thread is
/// busy writing to disk; the OS may round this down to its own limit.
pub const RECEIVE_BUFFER: usize = 4 << 20;

/// The UDP socket for the camera's link, with a bigger receive buffer. A
/// buffer the OS won't grant is not an error: the link still works.
pub fn camera_socket() -> std::io::Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    let _ = sock.set_recv_buffer_size(RECEIVE_BUFFER);
    sock.bind(&SocketAddr::from(([0, 0, 0, 0], 0)).into())?;
    Ok(sock.into())
}

/// Socket, session id and sequencing. Blocking; one thread at a time.
pub struct Transport {
    addr: SocketAddr,
    sock: UdpSocket,
    pub session_id: u16,
    pub base_seq: u16,
    pub cam_channel: u16,
    pub udp_seq: u16,
    duml_seq: u16,
    counter: u32,
    peer_cursor: u16,
    peer_download_cursor: u16,
}

impl Transport {
    pub fn new(ip: &str, port: u16) -> std::io::Result<Self> {
        let addr: SocketAddr = format!("{ip}:{port}").parse().map_err(|e| std::io::Error::other(format!("{e}")))?;
        let sock = camera_socket()?;
        sock.set_read_timeout(Some(Duration::from_millis(200)))?;
        let mut rng = rand::thread_rng();
        let base_seq = rng.gen_range(0x1000u16..=0xF000) & 0xFFF8;
        Ok(Self {
            addr,
            sock,
            session_id: rng.gen_range(0x1000u16..=0xFFFE),
            base_seq,
            cam_channel: base_seq,
            udp_seq: 0,
            duml_seq: 0xA000,
            counter: 0,
            peer_cursor: 0,
            peer_download_cursor: 0,
        })
    }

    fn send(&self, packet: &[u8]) -> bool {
        // An access point going away mid-session must not crash the caller.
        self.sock.send_to(packet, self.addr).is_ok()
    }

    fn advance(&mut self) {
        self.udp_seq = self.udp_seq.wrapping_add(8);
    }

    pub fn send_raw(&mut self, pkt_type: u8, payload: &[u8]) {
        let mut packet = udp_header(pkt_type, payload.len(), self.session_id, self.udp_seq);
        packet.extend_from_slice(payload);
        if self.send(&packet) {
            self.advance();
        }
    }

    pub fn send_ack(&self) {
        let group = |v: u16| {
            let mut g = Vec::with_capacity(8);
            g.extend_from_slice(&v.to_le_bytes());
            g.extend_from_slice(&v.to_le_bytes());
            g.extend_from_slice(&[0, 0, 0, 0]);
            g
        };
        let mut payload = group(self.peer_cursor);
        payload.extend(group(self.peer_download_cursor));
        payload.extend(group(self.base_seq));
        payload.extend_from_slice(&[0, 0]);
        let mut packet = udp_header(0x04, payload.len(), self.session_id, 0);
        packet.extend(payload);
        self.send(&packet);
    }

    pub fn send_duml(&mut self, cmd_set: u8, cmd_id: u8, payload: &[u8], receiver_type: u8, receiver_id: u8, cmd_type: u8) {
        self.counter += 1;
        let mut body = routing_header(self.udp_seq, self.counter);
        let kind = ((cmd_type as u32) << 5) | (cmd_set as u32) << 8 | (cmd_id as u32) << 16;
        body.extend(Frame::new(duml::address(receiver_type, receiver_id), self.duml_seq, kind, payload.to_vec()).encode());
        self.duml_seq = self.duml_seq.wrapping_add(1);
        let mut packet = udp_header(0x05, body.len(), self.session_id, self.udp_seq);
        packet.extend(body);
        if self.send(&packet) {
            self.advance();
        }
    }

    pub fn recv_all(&mut self, seconds: f64) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        let deadline = Instant::now() + Duration::from_secs_f64(seconds);
        let mut buf = vec![0u8; 65536];
        while Instant::now() < deadline {
            match self.sock.recv_from(&mut buf) {
                Ok((n, _)) => {
                    let data = buf[..n].to_vec();
                    if n >= 10 {
                        let channel = data[8] as u16 | (data[9] as u16) << 8;
                        if channel != 0 {
                            self.cam_channel = channel;
                        }
                    }
                    if n == 34 && data[6] == 0x01 {
                        self.peer_cursor = data[10] as u16 | (data[11] as u16) << 8;
                        self.peer_download_cursor = data[18] as u16 | (data[19] as u16) << 8;
                    }
                    out.push(data);
                }
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => continue,
                // Windows reports an ICMP "port unreachable" for an earlier send as
                // a reset on the next receive; the session itself is fine.
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => continue,
                Err(_) => break,
            }
        }
        out
    }

    pub fn handshake(&mut self, attempts: usize) -> Option<Vec<u8>> {
        let mut frame = handshake_template();
        frame[0..2].copy_from_slice(&self.base_seq.to_le_bytes());
        for _ in 0..attempts {
            self.send_raw(0x00, &frame);
            if let Some(reply) = self.recv_all(0.35).into_iter().find(|r| r.len() >= 8 && r[6] == 0x00) {
                return Some(reply);
            }
        }
        None
    }

    pub fn sync_to_peer(&mut self) {
        self.udp_seq = self.cam_channel.wrapping_add(8);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CameraStatus {
    pub playback: Option<bool>,
    pub storage_total_mb: Option<u32>,
    pub storage_free_mb: Option<u32>,
    pub battery_percent: Option<u8>,
}

struct Shared {
    tx: Option<Transport>,
    status: CameraStatus,
}

/// A media session with a DJI camera over its Wi-Fi.
pub struct CameraLink {
    pub ip: String,
    pub port: u16,
    pub tcp_poke: bool,
    pub poke_port: u16,
    /// The pairing identity the TCP poke presents; must match the Bluetooth one.
    pub identity: String,
    log: Log,
    shared: Arc<Mutex<Shared>>,
    keepalive_on: Arc<AtomicBool>,
    release: Arc<AtomicBool>,
    keepalive: Option<JoinHandle<()>>,
}

fn u32_le(p: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([p[at], p[at + 1], p[at + 2], p[at + 3]])
}

fn parse_status(status: &mut CameraStatus, datagrams: &[Vec<u8>], log: &Log) {
    for datagram in datagrams {
        for frame in duml::scan(datagram) {
            let p = &frame.payload;
            if frame.cmd_set() == 0x02 && frame.cmd_id() == 0x80 && p.len() >= 13 {
                let playback = u32_le(p, 0) & 0x4000_0000 != 0;
                if Some(playback) != status.playback {
                    log(&format!("datalink: camera reports playback={}", if playback { "yes" } else { "no" }));
                }
                status.playback = Some(playback);
                let (total, free) = (u32_le(p, 5), u32_le(p, 9));
                if total > 0 && total < 50_000_000 {
                    status.storage_total_mb = Some(total);
                }
                if free < 50_000_000 {
                    status.storage_free_mb = Some(free);
                }
            } else if frame.cmd_set() == 0x0D && frame.cmd_id() == 0x02 && p.len() >= 21 && p[20] <= 100 {
                status.battery_percent = Some(p[20]);
            }
        }
    }
}

impl CameraLink {
    pub fn new(port: u16, tcp_poke: bool, ip: &str, log: Log) -> Self {
        Self::with_poke_port(port, tcp_poke, ip, 7001, log)
    }

    pub fn with_poke_port(port: u16, tcp_poke: bool, ip: &str, poke_port: u16, log: Log) -> Self {
        Self {
            ip: ip.into(),
            port,
            tcp_poke,
            poke_port,
            identity: APP_IDENTIFIER.into(),
            log,
            shared: Arc::new(Mutex::new(Shared { tx: None, status: CameraStatus::default() })),
            keepalive_on: Arc::new(AtomicBool::new(false)),
            release: Arc::new(AtomicBool::new(false)),
            keepalive: None,
        }
    }

    pub fn status(&self) -> CameraStatus {
        self.shared.lock().unwrap().status.clone()
    }

    fn drain(&self, tx: &mut Transport, status: &mut CameraStatus, seconds: f64) -> Vec<Vec<u8>> {
        let got = tx.recv_all(seconds);
        parse_status(status, &got, &self.log);
        tx.send_ack();
        got
    }

    /// Handshake and register. Returns false when the camera never answers.
    pub fn open(&mut self) -> bool {
        self.close();
        let mut status = CameraStatus::default();
        if self.tcp_poke {
            let addr: Option<SocketAddr> = format!("{}:{}", self.ip, self.poke_port).parse().ok();
            match addr.map(|a| TcpStream::connect_timeout(&a, Duration::from_millis(1200))) {
                Some(Ok(mut s)) => {
                    let _ = s.write_all(&pairing_frame("osmo", &self.identity));
                    std::thread::sleep(Duration::from_millis(400));
                }
                Some(Err(e)) => (self.log)(&format!("datalink: TCP {} poke skipped ({e})", self.poke_port)),
                None => {}
            }
        }
        let mut tx = match Transport::new(&self.ip, self.port) {
            Ok(tx) => tx,
            Err(e) => {
                (self.log)(&format!("datalink: no socket ({e})"));
                return false;
            }
        };
        if tx.handshake(20).is_none() {
            (self.log)(&format!("datalink: no handshake reply on udp/{}", self.port));
            return false;
        }
        for _ in 0..5 {
            let got = tx.recv_all(0.4);
            parse_status(&mut status, &got, &self.log);
            tx.send_ack();
        }
        tx.sync_to_peer();
        (self.log)(&format!(
            "datalink: up on udp/{} session=0x{:04x} channel=0x{:04x}",
            self.port, tx.session_id, tx.cam_channel
        ));
        tx.send_duml(0x00, 0x81, &app_device_info(), 0x08, 2, 4);
        self.drain(&mut tx, &mut status, 0.4);
        tx.send_duml(0x00, 0x88, &app_presence(), 0x08, 1, 2);
        self.drain(&mut tx, &mut status, 0.4);
        tx.send_duml(0x03, 0xDA, &unhex("05ffffffff"), 0x03, 0, 2);
        self.drain(&mut tx, &mut status, 0.4);
        let mut shared = self.shared.lock().unwrap();
        shared.tx = Some(tx);
        shared.status = status;
        true
    }

    pub fn close(&mut self) {
        self.stop_keepalive(true);
        self.shared.lock().unwrap().tx = None;
    }

    /// Put the camera in playback (it stops filming, and lists completely).
    /// The reply to 0x02/0x0C only means "received"; bit 30 of the camera's
    /// own 0x02/0x80 status is the real answer. Bodies that refuse it get the
    /// Pocket 3's 0x01/0x01 route.
    pub fn enter_playback(&mut self) -> bool {
        let log = self.log.clone();
        let mut guard = self.shared.lock().unwrap();
        let Shared { tx, status } = &mut *guard;
        let Some(tx) = tx.as_mut() else { return false };
        let got = tx.recv_all(0.12);
        parse_status(status, &got, &log);
        if status.playback == Some(true) {
            return true;
        }
        for _ in 0..3 {
            tx.send_duml(0x02, 0x0C, &unhex("01010001"), 0x01, 0, 2);
            let deadline = Instant::now() + Duration::from_millis(900);
            while Instant::now() < deadline {
                let got = tx.recv_all(0.1);
                parse_status(status, &got, &log);
                if status.playback == Some(true) {
                    return true;
                }
                let slices: Vec<&[u8]> = got.iter().map(Vec::as_slice).collect();
                if duml::find_reply(slices, 0x02, 0x0C).is_some_and(|r| r[0] != 0x00) {
                    return Self::playback_via_control(tx, status, &log);
                }
                tx.send_ack();
            }
        }
        Self::playback_via_control(tx, status, &log)
    }

    fn playback_via_control(tx: &mut Transport, status: &mut CameraStatus, log: &Log) -> bool {
        let prelude = unhex("0300000000040000000701");
        let enter = unhex("0000000000040000000401");
        let deadline = Instant::now() + Duration::from_millis(2500);
        let (mut sent, mut silent) = (0, 0);
        while Instant::now() < deadline {
            tx.send_duml(0x01, 0x01, if sent < 6 { &prelude } else { &enter }, 0x01, 0, 0);
            sent += 1;
            let got = tx.recv_all(0.05);
            parse_status(status, &got, log);
            if status.playback == Some(true) {
                return true;
            }
            silent = if got.is_empty() { silent + 1 } else { 0 };
            if silent >= 8 {
                break;
            }
        }
        log("datalink: playback not confirmed; listing anyway");
        false
    }

    fn collect_page(&self, sd_cursor: u32, internal_cursor: u32, batches: usize, older: bool) -> Vec<u8> {
        let mut guard = self.shared.lock().unwrap();
        let Shared { tx, status } = &mut *guard;
        let Some(tx) = tx.as_mut() else { return Vec::new() };
        tx.send_duml(0x00, 0x26, &list_command(SD_QUERY_CTR, sd_cursor, PAGE_SIZE), 0x01, 0, 2);
        let mut blob = Vec::new();
        let (mut last, mut stable) = (usize::MAX, 0);
        for batch in 0..batches {
            for datagram in tx.recv_all(0.8) {
                blob.extend(datagram);
            }
            tx.send_ack();
            tx.send_duml(0x00, 0x88, &app_presence(), 0x08, 1, 2); // hold playback
            if batch == 1 {
                tx.send_duml(0x00, 0x26, &list_trigger(), 0x01, 0, 2);
            }
            if batch == 2 {
                tx.send_duml(0x00, 0x26, &list_command(INTERNAL_QUERY_CTR, internal_cursor, PAGE_SIZE), 0x01, 0, 2);
            }
            let count = manifest::count_paths(&manifest::reassemble(&blob, None));
            if batch >= 3 && manifest::streams_ended(&blob, &[SD_QUERY_CTR, INTERNAL_QUERY_CTR], older) {
                break;
            }
            if batch >= 4 && count > 0 && count == last {
                stable += 1;
                if stable >= 2 {
                    break;
                }
            } else {
                stable = 0;
            }
            last = count;
        }
        let _ = status;
        blob
    }

    /// The raw bytes of the first media-list page, exactly as the camera sent
    /// them: what a capture in `fixtures/osmosis/` holds. For recording a new
    /// body's capture (`probe_camera --save`); the app itself uses `list_media`.
    pub fn capture_first_page(&self) -> Vec<u8> {
        self.collect_page(NEWEST_SD, NEWEST_INTERNAL, 15, false)
    }

    /// Every file on the camera, newest first, walking older pages per store.
    pub fn list_media(&self, on_progress: &dyn Fn(usize)) -> Vec<MediaFile> {
        let (mut files, mut slices) = manifest::collect(&self.collect_page(NEWEST_SD, NEWEST_INTERNAL, 15, false));
        if slices[&SD_STORE].files.is_empty() {
            // The card may not be mounted the moment playback starts; ask once more.
            let (retry, retry_slices) = manifest::collect(&self.collect_page(NEWEST_SD, NEWEST_INTERNAL, 8, false));
            if retry.len() > files.len() {
                files = retry;
                slices = retry_slices;
            }
        }
        let mut seen: HashSet<(Option<u8>, String)> = files.iter().map(|f| (f.storage, f.path.clone())).collect();
        on_progress(files.len());
        let mut cursors: HashMap<u8, Option<u32>> = [SD_STORE, INTERNAL_STORE]
            .into_iter()
            .map(|s| (s, manifest::oldest_handle(&files, s, u32::MAX)))
            .collect();
        let mut full: HashMap<u8, bool> = slices.iter().map(|(s, sl)| (*s, sl.files.len() >= PAGE_SIZE as usize)).collect();
        let mut pages = 1;
        let wants_more = |full: &HashMap<u8, bool>, cursors: &HashMap<u8, Option<u32>>| {
            cursors.iter().any(|(s, c)| full.get(s).copied().unwrap_or(false) && c.is_some())
        };
        while pages < MAX_PAGES && wants_more(&full, &cursors) {
            let pick = |store: u8, newest: u32| match (full[&store], cursors[&store]) {
                (true, Some(c)) => c,
                _ => newest,
            };
            let (page, page_slices) = manifest::collect(&self.collect_page(pick(SD_STORE, NEWEST_SD), pick(INTERNAL_STORE, NEWEST_INTERNAL), 15, true));
            pages += 1;
            let fresh: Vec<MediaFile> = page.iter().filter(|f| !seen.contains(&(f.storage, f.path.clone()))).cloned().collect();
            if fresh.is_empty() {
                break;
            }
            for f in &fresh {
                seen.insert((f.storage, f.path.clone()));
            }
            files.extend(fresh);
            on_progress(files.len());
            for store in [SD_STORE, INTERNAL_STORE] {
                let below = cursors[&store].unwrap_or(u32::MAX);
                let next = manifest::oldest_handle(&page, store, below);
                full.insert(store, next.is_some() && page_slices[&store].files.len() >= PAGE_SIZE as usize);
                if next.is_some() {
                    cursors.insert(store, next);
                }
            }
        }
        (self.log)(&format!("datalink: listed {} files over {pages} page(s)", files.len()));
        files
    }

    /// ACK, beat and hold playback ~1 Hz so the camera keeps its Wi-Fi up.
    pub fn start_keepalive(&mut self) {
        if self.keepalive_on.swap(true, Ordering::SeqCst) {
            return;
        }
        self.release.store(false, Ordering::SeqCst);
        let (shared, on, release, log) = (self.shared.clone(), self.keepalive_on.clone(), self.release.clone(), self.log.clone());
        self.keepalive = Some(std::thread::spawn(move || {
            let mut tick: u64 = 0;
            while on.load(Ordering::SeqCst) {
                {
                    let mut guard = shared.lock().unwrap();
                    let Shared { tx, status } = &mut *guard;
                    let Some(tx) = tx.as_mut() else { break };
                    let got = tx.recv_all(0.2);
                    parse_status(status, &got, &log);
                    tx.send_ack();
                    if tick % 3 == 0 {
                        tx.send_duml(0x00, 0x88, &app_presence(), 0x08, 1, 2);
                    }
                    if tick % 33 == 0 && status.playback == Some(true) {
                        tx.send_duml(0x02, 0x0C, &unhex("01010001"), 0x01, 0, 2);
                    }
                }
                std::thread::sleep(Duration::from_millis(300));
                tick += 1;
            }
            if release.load(Ordering::SeqCst) {
                let mut guard = shared.lock().unwrap();
                if let Some(tx) = guard.tx.as_mut() {
                    tx.send_duml(0x02, 0x0C, &unhex("01010000"), 0x01, 0, 2);
                    tx.recv_all(0.15);
                }
            }
        }));
    }

    pub fn stop_keepalive(&mut self, release: bool) {
        if !self.keepalive_on.load(Ordering::SeqCst) {
            return;
        }
        self.release.store(release, Ordering::SeqCst);
        self.keepalive_on.store(false, Ordering::SeqCst);
        if let Some(handle) = self.keepalive.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for CameraLink {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_socket_asks_for_a_bigger_receive_buffer() {
        let sock = socket2::SockRef::from(&camera_socket().unwrap()).recv_buffer_size().unwrap();
        let default = socket2::SockRef::from(&UdpSocket::bind("127.0.0.1:0").unwrap()).recv_buffer_size().unwrap();
        assert!(sock > default, "asked for {RECEIVE_BUFFER}, got {sock} (a plain socket gets {default})");
    }

    #[test]
    fn transport_headers_match_python() {
        // Values printed by the Python datalink for the same inputs.
        assert_eq!(duml::hex(&udp_header(0x05, 20, 0x1234, 0x0010)), "1c803412100005af");
        assert_eq!(duml::hex(&routing_header(0x0010, 3)), "080010000000000003010000");
    }

    #[test]
    fn list_command_sets_counter_cursor_and_page() {
        let cmd = list_command(2, 0x4010_1E80, 45);
        assert_eq!(cmd[4], 2);
        assert_eq!(&cmd[10..14], &0x4010_1E80u32.to_le_bytes());
        assert_eq!(cmd[14], 45);
    }
}
