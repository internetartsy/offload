//! App sign-in. Offload can be gated behind an account: the person signs in
//! with Google or Apple, the auth Worker (`api/auth` in internetartsy/offload-site)
//! verifies that identity and signs a **session token**, and the
//! app keeps it in `<data>/session.json` and checks it offline — the same
//! Ed25519 scheme as a license (`license.rs`), the same public key, the same
//! "no server call to keep using it" promise.
//!
//! Token: base64url(JSON payload) "." base64url(signature over the first part).
//! Payload: {v, sub, email, name, provider, expires_at, issued_at}, dates in
//! ISO 8601 UTC. `provider` is "google" or "apple"; `sub` is that provider's
//! stable user id (so the same person is one account across sign-ins).
//!
//! Offline grace is the token's own lifetime: the Worker sets `expires_at` ~30
//! days out, and the app trusts the cached token until then with no network —
//! so a camera offload in the field never needs a connection. Past that the
//! app must reach the Worker again (silent refresh or a fresh sign-in); that
//! refresh is the Worker's half and is specced there, not here.

use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::cloud::gdrive::Grant;

/// How long a session is good for offline before the app must refresh it.
/// The Worker owns the real lifetime (it sets `expires_at`); this is the
/// value the spec asks it to use, kept here so both halves agree.
pub const OFFLINE_GRACE_DAYS: i64 = 30;

/// Where a provider sign-in is exchanged for a signed session: the auth Worker
/// (`api/auth` in internetartsy/offload-site). `None` until that Worker is
/// deployed, so a real sign-in cannot complete yet — see `docs/ACCOUNT-LOGIN.md`.
/// Flip this to `Some("https://…")` once the Worker is live, the same way
/// `license::LICENSE_ENDPOINT` points at the checkout Worker.
pub const AUTH_ENDPOINT: Option<&str> = None;

/// Shown when sign-in is asked for before the Worker (or the provider client)
/// is in this build — mirrors `gdrive::NOT_IN_BUILD`.
pub const NOT_SET_UP: &str = "Signing in isn't set up in this build of Offload yet.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// The provider's stable user id (e.g. Google `sub`, Apple `sub`). Never
    /// an email — emails change, this does not.
    pub sub: String,
    pub email: String,
    #[serde(default)]
    pub name: String,
    /// "google" or "apple".
    pub provider: String,
    pub expires_at: String,
    #[serde(default)]
    pub issued_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    /// Not a token at all, or not one this app can read.
    Malformed,
    /// Not signed by the auth Worker (or changed after signing).
    BadSignature,
    /// A real session that has lapsed; carries the day (YYYY-MM-DD).
    Expired(String),
    /// Nobody signed in yet.
    Missing,
}

impl SessionError {
    pub fn message(&self) -> String {
        match self {
            SessionError::Malformed => "That sign-in couldn't be read. Please sign in again.".into(),
            SessionError::BadSignature => "That sign-in isn't valid for Offload. Please sign in again.".into(),
            SessionError::Expired(_) => "Your sign-in has expired. Please sign in again.".into(),
            SessionError::Missing => "Sign in to use Offload.".into(),
        }
    }
}

/// Check a session token: signed by `public_key_b64`, readable, and still
/// inside its lifetime at `now` (Unix seconds).
pub fn verify(token: &str, public_key_b64: &str, now: i64) -> Result<Account, SessionError> {
    let (body, sig) = token.trim().split_once('.').ok_or(SessionError::Malformed)?;
    let key_bytes: [u8; 32] = STANDARD.decode(public_key_b64).ok().and_then(|b| b.try_into().ok()).ok_or(SessionError::Malformed)?;
    let key = VerifyingKey::from_bytes(&key_bytes).map_err(|_| SessionError::Malformed)?;
    let sig_bytes: [u8; 64] = URL_SAFE_NO_PAD.decode(sig).ok().and_then(|b| b.try_into().ok()).ok_or(SessionError::Malformed)?;
    key.verify(body.as_bytes(), &Signature::from_bytes(&sig_bytes)).map_err(|_| SessionError::BadSignature)?;
    let payload = URL_SAFE_NO_PAD.decode(body).map_err(|_| SessionError::Malformed)?;
    let account: Account = serde_json::from_slice(&payload).map_err(|_| SessionError::Malformed)?;
    if account.provider != "google" && account.provider != "apple" {
        return Err(SessionError::Malformed);
    }
    let ends = crate::license::unix_seconds(&account.expires_at).ok_or(SessionError::Malformed)?;
    if ends <= now {
        return Err(SessionError::Expired(account.expires_at.chars().take(10).collect()));
    }
    Ok(account)
}

pub fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("session.json")
}

/// The saved session token, if anyone is signed in.
pub fn saved_token(data_dir: &Path) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(file(data_dir)).ok()?).ok()?;
    v["token"].as_str().map(str::to_string)
}

/// Who is signed in right now: the saved token verified at `now`. Read straight
/// from disk each time (the gate asks rarely, so no cache — unlike the license
/// check, which runs on every upload).
pub fn current(data_dir: &Path, public_key_b64: &str, now: i64) -> Result<Account, SessionError> {
    match saved_token(data_dir) {
        Some(token) => verify(&token, public_key_b64, now),
        None => Err(SessionError::Missing),
    }
}

/// Keep a session token that has just been checked.
pub fn save(data_dir: &Path, token: &str) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(&serde_json::json!({ "token": token.trim() })).map_err(|e| e.to_string())?;
    crate::cloud::config::write_atomically(&file(data_dir), &bytes)
}

const NO_ANSWER: &str = "Couldn't reach Offload to finish signing in. Check the internet connection.";
const UNREADABLE: &str = "Offload's sign-in service sent an answer the app couldn't read.";

/// Swap a finished Google sign-in for a session at the auth Worker, check it
/// and keep it. Nothing is saved unless the token verifies.
pub fn complete_sign_in(data_dir: &Path, endpoint: &str, grant: &Grant, public_key_b64: &str, now: i64) -> Result<Account, String> {
    let http = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let res = http.post(format!("{endpoint}/google")).json(grant).send().map_err(|_| NO_ANSWER.to_string())?;
    let ok = res.status().is_success();
    let body: serde_json::Value = res.json().map_err(|_| UNREADABLE.to_string())?;
    if !ok {
        return Err(body["error"].as_str().unwrap_or(UNREADABLE).to_string());
    }
    let token = body["token"].as_str().ok_or(UNREADABLE)?;
    let account = verify(token, public_key_b64, now).map_err(|e| e.message())?;
    save(data_dir, token)?;
    Ok(account)
}

/// Sign out: forget the saved session. Leaves everything else (license,
/// settings, cloud destinations) untouched.
pub fn sign_out(data_dir: &Path) -> Result<(), String> {
    match std::fs::remove_file(file(data_dir)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    const JAN_1_2026: i64 = 1_767_225_600; // 2026-01-01T00:00:00Z

    /// A throwaway signing key, fixed so tests are deterministic. Stands in for
    /// the auth Worker's key; the real `license::PUBLIC_KEY` is a different key,
    /// so a token signed here must be refused by the built-in one.
    fn test_keys() -> (SigningKey, String) {
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let public = STANDARD.encode(signing.verifying_key().to_bytes());
        (signing, public)
    }

    /// Sign a payload the way the Worker will: base64url(json).base64url(sig).
    fn mint(signing: &SigningKey, payload: serde_json::Value) -> String {
        let body = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).unwrap());
        let sig = URL_SAFE_NO_PAD.encode(signing.sign(body.as_bytes()).to_bytes());
        format!("{body}.{sig}")
    }

    fn session(provider: &str, expires_at: &str) -> serde_json::Value {
        serde_json::json!({
            "v": 1,
            "sub": "provider-user-123",
            "email": "shooter@example.com",
            "name": "Sam Shooter",
            "provider": provider,
            "expires_at": expires_at,
            "issued_at": "2026-01-01T00:00:00Z",
        })
    }

    #[test]
    fn a_session_from_the_worker_verifies_offline() {
        let (signing, public) = test_keys();
        let token = mint(&signing, session("google", "2026-01-31T00:00:00Z"));
        let account = verify(&token, &public, JAN_1_2026).unwrap();
        assert_eq!(account.provider, "google");
        assert_eq!(account.email, "shooter@example.com");
        assert_eq!(account.sub, "provider-user-123");
        assert_eq!(account.name, "Sam Shooter");
    }

    #[test]
    fn apple_sessions_verify_too() {
        let (signing, public) = test_keys();
        let token = mint(&signing, session("apple", "2026-01-31T00:00:00Z"));
        assert_eq!(verify(&token, &public, JAN_1_2026).unwrap().provider, "apple");
    }

    #[test]
    fn expired_tampered_foreign_and_unknown_provider_are_refused() {
        let (signing, public) = test_keys();

        // Lapsed: expired the day before `now`.
        let expired = mint(&signing, session("google", "2025-12-31T00:00:00Z"));
        assert_eq!(verify(&expired, &public, JAN_1_2026), Err(SessionError::Expired("2025-12-31".into())));

        // Tampered: flip the body after signing.
        let good = mint(&signing, session("google", "2026-01-31T00:00:00Z"));
        let (_body, sig) = good.split_once('.').unwrap();
        let other = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&session("google", "2099-01-01T00:00:00Z")).unwrap());
        assert_eq!(verify(&format!("{other}.{sig}"), &public, JAN_1_2026), Err(SessionError::BadSignature));

        // Signed by the test key, so the real built-in key refuses it.
        assert_eq!(verify(&good, crate::license::PUBLIC_KEY, JAN_1_2026), Err(SessionError::BadSignature));

        // A provider we don't support.
        let weird = mint(&signing, session("myspace", "2026-01-31T00:00:00Z"));
        assert_eq!(verify(&weird, &public, JAN_1_2026), Err(SessionError::Malformed));

        // Not a token at all.
        assert_eq!(verify("not-a-token", &public, JAN_1_2026), Err(SessionError::Malformed));
    }

    /// A stand-in auth Worker that answers one request; hands back what it got.
    fn worker(status: &'static str, body: String) -> (String, std::thread::JoinHandle<String>) {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/auth", listener.local_addr().unwrap());
        let served = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream);
            let (mut head, mut length) = (String::new(), 0);
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
                if line == "\r\n" {
                    break;
                }
                head.push_str(&line);
            }
            let mut sent = vec![0; length];
            reader.read_exact(&mut sent).unwrap();
            let reply = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            reader.into_inner().write_all(reply.as_bytes()).unwrap();
            head + &String::from_utf8(sent).unwrap()
        });
        (endpoint, served)
    }

    fn grant() -> Grant {
        Grant { code: "code-1".into(), code_verifier: "verifier-1".into(), redirect_uri: "http://127.0.0.1:5000".into() }
    }

    fn empty_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("offload-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_google_sign_in_is_swapped_checked_and_kept() {
        let (signing, public) = test_keys();
        let token = mint(&signing, session("google", "2026-01-31T00:00:00Z"));
        let (endpoint, served) = worker("200 OK", serde_json::json!({ "token": token }).to_string());
        let dir = empty_dir("signin");

        let account = complete_sign_in(&dir, &endpoint, &grant(), &public, JAN_1_2026).unwrap();
        assert_eq!(account.email, "shooter@example.com");
        assert_eq!(current(&dir, &public, JAN_1_2026).unwrap(), account);

        let request = served.join().unwrap();
        assert!(request.starts_with("POST /auth/google "), "{request}");
        let sent: serde_json::Value = serde_json::from_str(&request[request.find('{').unwrap()..]).unwrap();
        assert_eq!(sent, serde_json::json!({"code": "code-1", "code_verifier": "verifier-1", "redirect_uri": "http://127.0.0.1:5000"}));
    }

    #[test]
    fn a_refused_or_forged_answer_signs_nobody_in() {
        let (signing, public) = test_keys();
        let dir = empty_dir("refused");

        let (endpoint, _served) = worker("403 Forbidden", r#"{"error":"Verify your Google email address, then sign in again."}"#.into());
        assert_eq!(complete_sign_in(&dir, &endpoint, &grant(), &public, JAN_1_2026).unwrap_err(), "Verify your Google email address, then sign in again.");

        // Signed by a key the app doesn't trust.
        let token = mint(&signing, session("google", "2026-01-31T00:00:00Z"));
        let (endpoint, _served) = worker("200 OK", serde_json::json!({ "token": token }).to_string());
        assert_eq!(complete_sign_in(&dir, &endpoint, &grant(), crate::license::PUBLIC_KEY, JAN_1_2026).unwrap_err(), SessionError::BadSignature.message());

        let (endpoint, _served) = worker("502 Bad Gateway", "<html>".into());
        assert_eq!(complete_sign_in(&dir, &endpoint, &grant(), &public, JAN_1_2026).unwrap_err(), UNREADABLE);

        assert_eq!(current(&dir, &public, JAN_1_2026), Err(SessionError::Missing));
    }

    #[test]
    fn save_current_and_sign_out_round_trip() {
        let (signing, public) = test_keys();
        let dir = std::env::temp_dir().join(format!("offload-session-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        assert_eq!(current(&dir, &public, JAN_1_2026), Err(SessionError::Missing));

        let token = mint(&signing, session("google", "2026-01-31T00:00:00Z"));
        save(&dir, &token).unwrap();
        assert_eq!(current(&dir, &public, JAN_1_2026).unwrap().email, "shooter@example.com");

        sign_out(&dir).unwrap();
        assert_eq!(current(&dir, &public, JAN_1_2026), Err(SessionError::Missing));
        // Signing out again is fine (nothing to remove).
        sign_out(&dir).unwrap();

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_token_lifetime_matches_the_grace_we_ask_the_worker_for() {
        // Documents the contract: issued → issued + OFFLINE_GRACE_DAYS.
        let issued = crate::license::unix_seconds("2026-01-01T00:00:00Z").unwrap();
        let expires = crate::license::unix_seconds("2026-01-31T00:00:00Z").unwrap();
        assert_eq!((expires - issued) / 86_400, OFFLINE_GRACE_DAYS);
    }
}
