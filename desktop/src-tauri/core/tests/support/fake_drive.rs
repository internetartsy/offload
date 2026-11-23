//! A stand-in Google Drive on localhost: the OAuth token endpoint and the
//! parts of Drive v3 that Offload uses (search, folders, resumable and
//! multipart uploads, delete, about). Switches let a test drop part of an
//! upload, expire every access token, or revoke the sign-in. Test code only;
//! the app never sees it.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use offload_core::cloud::gdrive::{Endpoints, OAuthClient};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const FOLDER: &str = "application/vnd.google-apps.folder";
pub const EMAIL: &str = "someone@example.com";

#[derive(Clone, Debug)]
pub struct File {
    pub name: String,
    pub parent: String,
    pub mime: String,
    pub data: Vec<u8>,
}

struct Session {
    /// Some when the upload replaces this file's contents.
    replace: Option<String>,
    name: String,
    parent: String,
    data: Vec<u8>,
}

#[derive(Default)]
struct Store {
    files: HashMap<String, File>,
    sessions: HashMap<String, Session>,
    /// Authorization code → PKCE challenge it was issued for.
    codes: HashMap<String, String>,
    refresh: HashSet<String>,
    access: HashSet<String>,
    next: usize,
}

impl Store {
    fn id(&mut self, prefix: &str) -> String {
        self.next += 1;
        format!("{prefix}{}", self.next)
    }
}

pub struct FakeDrive {
    pub port: u16,
    store: Mutex<Store>,
    /// Drop this many upload pieces half-way (keep half, answer 503).
    pub drop_pieces: AtomicUsize,
    pub refreshes: AtomicUsize,
    /// "How much do you have?" queries after a dropped piece.
    pub status_checks: AtomicUsize,
    pub cancelled_sessions: AtomicUsize,
    stop: AtomicBool,
}

impl FakeDrive {
    pub fn start() -> Arc<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let drive = Arc::new(Self {
            port: listener.local_addr().unwrap().port(),
            store: Mutex::new(Store::default()),
            drop_pieces: AtomicUsize::new(0),
            refreshes: AtomicUsize::new(0),
            status_checks: AtomicUsize::new(0),
            cancelled_sessions: AtomicUsize::new(0),
            stop: AtomicBool::new(false),
        });
        let d = drive.clone();
        std::thread::spawn(move || {
            while !d.stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let d = d.clone();
                        std::thread::spawn(move || {
                            let _ = d.serve(stream);
                        });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        drive
    }

    pub fn base(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn endpoints(&self) -> Endpoints {
        let b = self.base();
        Endpoints { auth: format!("{b}/auth"), token: format!("{b}/token"), api: format!("{b}/drive/v3"), upload: format!("{b}/upload/drive/v3") }
    }

    pub fn client() -> OAuthClient {
        OAuthClient { id: "test-client".into(), secret: "test-secret".into() }
    }

    /// What Google's consent page does when the person says yes: issue a
    /// code bound to this PKCE challenge.
    pub fn authorize(&self, challenge: &str) -> String {
        let mut s = self.store.lock().unwrap();
        let code = s.id("code-");
        s.codes.insert(code.clone(), challenge.to_string());
        code
    }

    /// A sign-in that already happened: a refresh token Drive accepts.
    pub fn signed_in(&self) -> String {
        let mut s = self.store.lock().unwrap();
        let token = s.id("refresh-");
        s.refresh.insert(token.clone());
        token
    }

    /// Every access token stops working, as an hour later.
    pub fn expire_access(&self) {
        self.store.lock().unwrap().access.clear();
    }

    /// The person removed Offload from their Google account.
    pub fn revoke(&self) {
        let mut s = self.store.lock().unwrap();
        s.refresh.clear();
        s.access.clear();
    }

    /// The file at `path` ("Offload/2026-10-12/clip.mp4"), walking folders by
    /// name from My Drive. None when anything on the way is missing.
    pub fn file_at(&self, path: &str) -> Option<File> {
        let s = self.store.lock().unwrap();
        let mut parent = "root".to_string();
        let parts: Vec<&str> = path.split('/').collect();
        for (i, part) in parts.iter().enumerate() {
            let last = i == parts.len() - 1;
            let (id, f) = s.files.iter().find(|(_, f)| f.parent == parent && f.name == *part && (last || f.mime == FOLDER))?;
            if last {
                return Some(f.clone());
            }
            parent = id.clone();
        }
        None
    }

    /// How many files called `name` there are, anywhere.
    pub fn count_named(&self, name: &str) -> usize {
        self.store.lock().unwrap().files.values().filter(|f| f.name == name).count()
    }

    pub fn open_sessions(&self) -> usize {
        self.store.lock().unwrap().sessions.len()
    }

    fn serve(&self, stream: TcpStream) -> std::io::Result<()> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        let mut reader = BufReader::new(stream.try_clone()?);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let mut parts = line.split_whitespace();
        let method = parts.next().unwrap_or("").to_string();
        let target = parts.next().unwrap_or("").to_string();
        let mut headers = HashMap::new();
        loop {
            let mut h = String::new();
            if reader.read_line(&mut h)? == 0 || h.trim().is_empty() {
                break;
            }
            if let Some((k, v)) = h.split_once(':') {
                headers.insert(k.trim().to_lowercase(), v.trim().to_string());
            }
        }
        let len: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
        let mut body = vec![0u8; len];
        reader.read_exact(&mut body)?;
        let url = reqwest::Url::parse(&format!("{}{target}", self.base())).unwrap();
        let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
        let reply = self.route(&method, url.path(), &query, &headers, &body);
        let mut out = stream;
        let mut head = format!("HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\nContent-Type: application/json\r\n", reply.status, reply.body.len());
        for (k, v) in &reply.headers {
            head.push_str(&format!("{k}: {v}\r\n"));
        }
        head.push_str("\r\n");
        out.write_all(head.as_bytes())?;
        out.write_all(reply.body.as_bytes())
    }

    fn route(&self, method: &str, path: &str, q: &HashMap<String, String>, h: &HashMap<String, String>, body: &[u8]) -> Reply {
        if path == "/token" && method == "POST" {
            return self.token(body);
        }
        // Everything else needs a live access token, like Drive, except an
        // upload session's own address: that address is the authorization.
        let bearer = h.get("authorization").and_then(|v| v.strip_prefix("Bearer ")).unwrap_or("");
        if !path.starts_with("/upload/session/") && !self.store.lock().unwrap().access.contains(bearer) {
            return Reply::json("401 Unauthorized", json!({"error": {"code": 401, "status": "UNAUTHENTICATED"}}));
        }
        let mut s = self.store.lock().unwrap();
        match (method, path) {
            ("GET", "/drive/v3/about") => Reply::json("200 OK", json!({"user": {"emailAddress": EMAIL}})),
            ("GET", "/drive/v3/files") => {
                let (name, parent, folder) = parse_q(q.get("q").map(String::as_str).unwrap_or(""));
                let files: Vec<Value> = s
                    .files
                    .iter()
                    .filter(|(_, f)| f.name == name && f.parent == parent && (!folder || f.mime == FOLDER))
                    .map(|(id, f)| json!({"id": id, "mimeType": f.mime, "size": f.data.len().to_string()}))
                    .collect();
                Reply::json("200 OK", json!({"files": files}))
            }
            ("POST", "/drive/v3/files") => {
                let meta: Value = serde_json::from_slice(body).unwrap_or_default();
                let id = s.id("folder-");
                let parent = meta["parents"][0].as_str().unwrap_or("root").to_string();
                s.files.insert(id.clone(), File { name: meta["name"].as_str().unwrap_or("").into(), parent, mime: meta["mimeType"].as_str().unwrap_or("").into(), data: vec![] });
                Reply::json("200 OK", json!({"id": id}))
            }
            ("DELETE", p) if p.starts_with("/drive/v3/files/") => match s.files.remove(&p["/drive/v3/files/".len()..]) {
                Some(_) => Reply::empty("204 No Content"),
                None => Reply::json("404 Not Found", json!({"error": {"code": 404}})),
            },
            ("POST", "/upload/drive/v3/files") if q.get("uploadType").map(String::as_str) == Some("multipart") => {
                let text = String::from_utf8_lossy(body);
                let meta: Value = text.find('{').and_then(|a| text[a..].find('}').map(|b| &text[a..a + b + 1])).and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default();
                let id = s.id("file-");
                s.files.insert(id.clone(), File { name: meta["name"].as_str().unwrap_or("").into(), parent: meta["parents"][0].as_str().unwrap_or("root").into(), mime: "text/plain".into(), data: b"ok".to_vec() });
                Reply::json("200 OK", json!({"id": id}))
            }
            ("POST", "/upload/drive/v3/files") => {
                let meta: Value = serde_json::from_slice(body).unwrap_or_default();
                let sid = s.id("session-");
                s.sessions.insert(sid.clone(), Session { replace: None, name: meta["name"].as_str().unwrap_or("").into(), parent: meta["parents"][0].as_str().unwrap_or("root").into(), data: vec![] });
                Reply::empty("200 OK").header("Location", format!("{}/upload/session/{sid}", self.base()))
            }
            ("PATCH", p) if p.starts_with("/upload/drive/v3/files/") => {
                let id = p["/upload/drive/v3/files/".len()..].to_string();
                let Some(f) = s.files.get(&id).cloned() else { return Reply::json("404 Not Found", json!({"error": {"code": 404}})) };
                let sid = s.id("session-");
                s.sessions.insert(sid.clone(), Session { replace: Some(id), name: f.name, parent: f.parent, data: vec![] });
                Reply::empty("200 OK").header("Location", format!("{}/upload/session/{sid}", self.base()))
            }
            ("PUT", p) if p.starts_with("/upload/session/") => {
                let sid = p["/upload/session/".len()..].to_string();
                let range = h.get("content-range").cloned().unwrap_or_default();
                self.piece(&mut s, &sid, &range, body)
            }
            ("DELETE", p) if p.starts_with("/upload/session/") => {
                s.sessions.remove(&p["/upload/session/".len()..]);
                self.cancelled_sessions.fetch_add(1, Ordering::SeqCst);
                Reply::empty("499 Client Closed Request")
            }
            _ => Reply::json("404 Not Found", json!({"error": {"code": 404}})),
        }
    }

    fn token(&self, body: &[u8]) -> Reply {
        let form: HashMap<String, String> = reqwest::Url::parse(&format!("http://x/?{}", String::from_utf8_lossy(body))).unwrap().query_pairs().into_owned().collect();
        let mut s = self.store.lock().unwrap();
        if form.get("client_id").map(String::as_str) != Some("test-client") || form.get("client_secret").map(String::as_str) != Some("test-secret") {
            return Reply::json("401 Unauthorized", json!({"error": "invalid_client"}));
        }
        match form.get("grant_type").map(String::as_str) {
            Some("authorization_code") => {
                let code = form.get("code").cloned().unwrap_or_default();
                let verifier = form.get("code_verifier").cloned().unwrap_or_default();
                let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
                if s.codes.remove(&code).as_deref() != Some(challenge.as_str()) {
                    return Reply::json("400 Bad Request", json!({"error": "invalid_grant"}));
                }
                let (refresh, access) = (s.id("refresh-"), s.id("access-"));
                s.refresh.insert(refresh.clone());
                s.access.insert(access.clone());
                Reply::json("200 OK", json!({"access_token": access, "refresh_token": refresh, "expires_in": 3599, "token_type": "Bearer"}))
            }
            Some("refresh_token") => {
                if !s.refresh.contains(form.get("refresh_token").map(String::as_str).unwrap_or("")) {
                    return Reply::json("400 Bad Request", json!({"error": "invalid_grant"}));
                }
                self.refreshes.fetch_add(1, Ordering::SeqCst);
                let access = s.id("access-");
                s.access.insert(access.clone());
                Reply::json("200 OK", json!({"access_token": access, "expires_in": 3599, "token_type": "Bearer"}))
            }
            _ => Reply::json("400 Bad Request", json!({"error": "unsupported_grant_type"})),
        }
    }

    fn piece(&self, s: &mut Store, sid: &str, range: &str, body: &[u8]) -> Reply {
        let Some(session) = s.sessions.get_mut(sid) else { return Reply::json("404 Not Found", json!({"error": {"code": 404}})) };
        // "bytes A-B/T" carries a piece; "bytes */T" asks how much is here.
        let spec = range.strip_prefix("bytes ").unwrap_or("");
        let (span, total) = spec.split_once('/').unwrap_or(("*", "0"));
        let total: usize = total.parse().unwrap_or(0);
        if span == "*" {
            self.status_checks.fetch_add(1, Ordering::SeqCst);
        } else {
            let start: usize = span.split('-').next().and_then(|a| a.parse().ok()).unwrap_or(usize::MAX);
            if start != session.data.len() {
                return Reply::json("400 Bad Request", json!({"error": {"message": "piece out of order"}}));
            }
            if self.drop_pieces.load(Ordering::SeqCst) > 0 {
                self.drop_pieces.fetch_sub(1, Ordering::SeqCst);
                // The connection "drops" part-way: Drive keeps what arrived,
                // in whole 256 KiB units.
                let kept = (body.len() / 2) / (256 * 1024) * (256 * 1024);
                session.data.extend_from_slice(&body[..kept]);
                return Reply::json("503 Service Unavailable", json!({"error": {"code": 503}}));
            }
            session.data.extend_from_slice(body);
        }
        if session.data.len() >= total && (span != "*" || total == 0 || session.data.len() == total) {
            let session = s.sessions.remove(sid).unwrap();
            let id = match session.replace {
                Some(id) => id,
                None => s.id("file-"),
            };
            let size = session.data.len();
            s.files.insert(id.clone(), File { name: session.name, parent: session.parent, mime: "video/mp4".into(), data: session.data });
            return Reply::json("200 OK", json!({"id": id, "size": size.to_string()}));
        }
        let mut reply = Reply::empty("308 Resume Incomplete");
        if !session.data.is_empty() {
            reply = reply.header("Range", format!("bytes=0-{}", session.data.len() - 1));
        }
        reply
    }
}

impl Drop for FakeDrive {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// Pull the name, parent and "folders only" out of Offload's search, e.g.
/// `name = 'clip.mp4' and 'folder-3' in parents and trashed = false`.
fn parse_q(q: &str) -> (String, String, bool) {
    let quoted = |from: &str| -> Option<(String, usize)> {
        let mut out = String::new();
        let mut chars = from.char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                '\\' => out.extend(chars.next().map(|(_, c)| c)),
                '\'' => return Some((out, i)),
                c => out.push(c),
            }
        }
        None
    };
    let name = q.find("name = '").and_then(|i| quoted(&q[i + 8..])).map(|(s, _)| s).unwrap_or_default();
    let parent = q.find("and '").and_then(|i| quoted(&q[i + 5..])).map(|(s, _)| s).unwrap_or_default();
    (name, parent, q.contains(FOLDER))
}

pub struct Reply {
    status: &'static str,
    headers: Vec<(String, String)>,
    body: String,
}

impl Reply {
    fn json(status: &'static str, v: Value) -> Self {
        Self { status, headers: vec![], body: v.to_string() }
    }
    fn empty(status: &'static str) -> Self {
        Self { status, headers: vec![], body: String::new() }
    }
    fn header(mut self, k: &str, v: String) -> Self {
        self.headers.push((k.into(), v));
        self
    }
}
