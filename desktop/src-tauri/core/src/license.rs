//! Paid-plan licenses. A licence key is turned on for this computer at the
//! website's licence API (`/api/licence/*` in internetartsy/offload-site, on
//! Postgres), which hands back a signed token; the app keeps it in
//! `<data>/license.json` and checks it offline: the Ed25519 signature against
//! the public key below, the end date, that it was made for this computer,
//! and that it has been checked with the site recently enough. No account, no
//! sign-in. When the site can't answer for a key (not reachable, key not
//! known there, not set up), the checkout Worker's older route is used, as
//! before.
//!
//! Token: base64url(JSON payload) "." base64url(signature over the first part)
//! Payload v1 (checkout Worker): {v, key, email, plan, expires_at, issued_at}.
//! Payload v2 (site licence API): the same plus {kid, recheck_by, device}.
//! Dates in ISO 8601 UTC.

use std::path::{Path, PathBuf};

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

/// The checkout Worker's public key (its private half is the Worker secret
/// `LICENSE_SIGNING_KEY`).
pub const PUBLIC_KEY: &str = "BVOs4hxr5YT3B246830ezFq0jmgXO/4c6T6xXtN5/EY=";

/// Where a license key is swapped for a token: the checkout Worker's
/// license route (`api/checkout` in the offload-site repo, on its custom
/// domain). A token can still be pasted directly.
pub const LICENSE_ENDPOINT: Option<&str> = Some("https://pay.offload.live/licence");

/// The website's licence API (`src/routes/api/licence` in offload-site):
/// `{base}/activate`, `{base}/refresh`, `{base}/deactivate`. Postgres there is
/// the record of which computers a licence is on.
pub const SITE_LICENCE_API: Option<&str> = Some("https://offload.live/api/licence");

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct License {
    pub key: String,
    pub email: String,
    pub plan: String,
    pub expires_at: String,
    #[serde(default)]
    pub issued_at: String,
    /// 1 for the checkout Worker's token, 2 for the site licence API's.
    #[serde(default)]
    pub v: u32,
    /// v2: when the app has to check with the site again; past it, the paid
    /// features wait until it has.
    #[serde(default)]
    pub recheck_by: Option<String>,
    /// v2: the hash of the computer the token was made for ([`device_hash`]).
    #[serde(default)]
    pub device: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LicenseError {
    /// Not a token at all, or not one this app can read.
    #[error("That doesn't look like an Offload license.")]
    Malformed,
    /// Not signed by the checkout Worker (or changed after signing).
    #[error("That license isn't valid for Offload.")]
    BadSignature,
    /// A real license that has ended; carries the end date (YYYY-MM-DD).
    #[error("Your plan ended on {0}. Renew it to keep using cloud backup.")]
    Expired(String),
    /// Nothing saved yet.
    #[error("Cloud backup is part of the paid plans.")]
    Missing,
    /// A v2 token past its `recheck_by` (YYYY-MM-DD): the plan still runs,
    /// but this computer has been offline too long to know that.
    #[error("Offload last checked your plan on {0}. Connect to the internet and it will check again.")]
    CheckNeeded(String),
    /// A v2 token made for another computer (a copied `license.json`).
    #[error("This licence was turned on for another computer. Enter your licence key to use it here.")]
    OtherComputer,
}

impl LicenseError {
    /// The sentence the window shows; the same as `Display`.
    pub fn message(&self) -> String {
        self.to_string()
    }
}

/// Check a token: signed by `public_key_b64`, readable, still running at
/// `now` (Unix seconds) and, for a v2 token, made for this computer and
/// checked recently enough.
pub fn verify(token: &str, public_key_b64: &str, now: i64) -> Result<License, LicenseError> {
    verify_on(token, public_key_b64, now, this_device())
}

/// [`verify`] for the computer whose hash is `device`. With `None` the
/// device isn't compared (no hash known yet, or reading the key back).
pub fn verify_on(token: &str, public_key_b64: &str, now: i64, device: Option<&str>) -> Result<License, LicenseError> {
    let (body, sig) = token.trim().split_once('.').ok_or(LicenseError::Malformed)?;
    let key_bytes: [u8; 32] = STANDARD.decode(public_key_b64).ok().and_then(|b| b.try_into().ok()).ok_or(LicenseError::Malformed)?;
    let key = VerifyingKey::from_bytes(&key_bytes).map_err(|_| LicenseError::Malformed)?;
    let sig_bytes: [u8; 64] = URL_SAFE_NO_PAD.decode(sig).ok().and_then(|b| b.try_into().ok()).ok_or(LicenseError::Malformed)?;
    key.verify(body.as_bytes(), &Signature::from_bytes(&sig_bytes)).map_err(|_| LicenseError::BadSignature)?;
    let payload = URL_SAFE_NO_PAD.decode(body).map_err(|_| LicenseError::Malformed)?;
    let license: License = serde_json::from_slice(&payload).map_err(|_| LicenseError::Malformed)?;
    let ends = unix_seconds(&license.expires_at).ok_or(LicenseError::Malformed)?;
    if ends <= now {
        return Err(LicenseError::Expired(license.expires_at.chars().take(10).collect()));
    }
    if license.v >= 2 {
        if let (Some(mine), Some(theirs)) = (device, license.device.as_deref()) {
            if !mine.eq_ignore_ascii_case(theirs) {
                return Err(LicenseError::OtherComputer);
            }
        }
        let recheck = license.recheck_by.as_deref().ok_or(LicenseError::Malformed)?;
        let by = unix_seconds(recheck).ok_or(LicenseError::Malformed)?;
        if by <= now {
            return Err(LicenseError::CheckNeeded(license.issued_at.chars().take(10).collect()));
        }
    }
    Ok(license)
}

/// The latest moment a verified licence stays good without a new check: its
/// end date, or for v2 its `recheck_by` when that comes first.
fn good_until(license: &License) -> Option<i64> {
    let end = unix_seconds(&license.expires_at)?;
    match license.recheck_by.as_deref().and_then(unix_seconds) {
        Some(by) if license.v >= 2 => Some(end.min(by)),
        _ => Some(end),
    }
}

static DEVICE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Set this computer's hash once at start-up ([`device_hash`] of
/// [`machine_id`], or of the install id where there is none).
pub fn set_device(hash: String) {
    let _ = DEVICE.set(hash);
}

/// This computer's hash, once [`set_device`] has run.
pub fn this_device() -> Option<&'static str> {
    DEVICE.get().map(String::as_str)
}

/// The hash the site licence API keys a seat by: SHA-256 of the machine id,
/// so the id itself never leaves the computer.
pub fn device_hash(machine_id: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(format!("offload-device:{}", machine_id.trim().to_lowercase()).as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// The operating system's own id for this computer, which stays the same
/// across reinstalls of the app: IOPlatformUUID on macOS, MachineGuid on
/// Windows, /etc/machine-id on Linux. None when it can't be read.
pub fn machine_id() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("/usr/sbin/ioreg").args(["-rd1", "-c", "IOPlatformExpertDevice"]).output().ok()?;
        parse_ioreg(&String::from_utf8_lossy(&out.stdout))
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("reg")
            .args(["query", r"HKLM\SOFTWARE\Microsoft\Cryptography", "/v", "MachineGuid"])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .output()
            .ok()?;
        parse_reg(&String::from_utf8_lossy(&out.stdout))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        ["/etc/machine-id", "/var/lib/dbus/machine-id"]
            .iter()
            .find_map(|p| std::fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
    }
}

/// The IOPlatformUUID in `ioreg -rd1 -c IOPlatformExpertDevice` output.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn parse_ioreg(out: &str) -> Option<String> {
    let line = out.lines().find(|l| l.contains("\"IOPlatformUUID\""))?;
    let value = line.rsplit('=').next()?.trim().trim_matches('"');
    (!value.is_empty()).then(|| value.to_string())
}

/// The MachineGuid in `reg query … /v MachineGuid` output.
#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
fn parse_reg(out: &str) -> Option<String> {
    let line = out.lines().find(|l| l.trim_start().starts_with("MachineGuid"))?;
    line.split_whitespace().last().filter(|v| v.len() >= 8).map(str::to_string)
}

/// Seconds since 1970 for `YYYY-MM-DDTHH:MM:SS[.fff]Z` (what the Worker writes).
pub fn unix_seconds(iso: &str) -> Option<i64> {
    let b = iso.as_bytes();
    if b.len() < 20 || !iso.ends_with('Z') || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| iso.get(r)?.parse::<i64>().ok();
    let (y, m, d, hh, mm, ss) = (n(0..4)?, n(5..7)?, n(8..10)?, n(11..13)?, n(14..16)?, n(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    // Days from the civil date (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3_600 + mm * 60 + ss)
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("license.json")
}

/// The saved token, if any. (A legacy `{"plan": "paid"}` file has no token
/// and counts as nothing saved.)
pub fn saved_token(data_dir: &Path) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(file(data_dir)).ok()?).ok()?;
    v["token"].as_str().map(str::to_string)
}

/// The license this install holds right now. Verified once and kept in
/// memory; checked again only when `license.json` changes (size or time) or
/// the plan reaches its end date.
pub fn current(data_dir: &Path, public_key_b64: &str, now: i64) -> Result<License, LicenseError> {
    let path = file(data_dir);
    let stamp = std::fs::metadata(&path).ok().map(|m| (m.len(), m.modified().ok()));
    let cache_key = (path.clone(), public_key_b64.to_string());
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(hit) = cache.get(&cache_key).filter(|c| c.stamp == stamp && c.fresh_at(now)) {
        return hit.result.clone();
    }
    let result = match saved_token(data_dir) {
        Some(token) => verify(&token, public_key_b64, now),
        None => Err(LicenseError::Missing),
    };
    cache.insert(cache_key, Cached { stamp, result: result.clone() });
    result
}

/// A feature a paid plan unlocks. The free plan has none of these, apart from
/// its first month: copying is unlimited for [`crate::usage::TRIAL_DAYS`] days
/// from the first offload, then up to [`crate::usage::FREE_CLIPS_PER_MONTH`]
/// clips a month, sorted, with pause and resume. When a paid licence reaches
/// its end date it stops unlocking these by itself, offline, and the install
/// is back on the free plan. (See `DECISIONS.md`, the pricing entries.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    /// Copy without the free monthly cap (also true during the free trial,
    /// which `usage` decides, not the licence).
    UnlimitedCopy,
    /// Read each saved clip back and checksum it ("Check each copy").
    Verify,
    /// Delete a clip from the card after a verified copy ("card cleanup").
    Cleanup,
    /// Cloud backup.
    Cloud,
}

/// Whether a license-check result unlocks `feature`. Every paid feature
/// unlocks together with any running licence (signed by the Worker and not yet
/// expired); a missing or expired one unlocks none. This only reads the yes/no
/// of the offline Ed25519 check in [`verify`]/[`current`]; it does not weaken it.
pub fn plan_allows(license: &Result<License, LicenseError>, feature: Feature) -> bool {
    let paid = license.is_ok();
    match feature {
        Feature::UnlimitedCopy | Feature::Verify | Feature::Cleanup | Feature::Cloud => paid,
    }
}

/// Does this install allow `feature` right now? Development builds allow
/// everything, so the paid features can be built and tested without a token
/// (the same door `cloud::plan` opens); release builds require a running
/// licence from [`current`].
pub fn allows(data_dir: &Path, feature: Feature) -> bool {
    cfg!(debug_assertions) || plan_allows(&current(data_dir, PUBLIC_KEY, now()), feature)
}

type Stamp = Option<(u64, Option<std::time::SystemTime>)>;

struct Cached {
    stamp: Stamp,
    result: Result<License, LicenseError>,
}

impl Cached {
    /// A running license stops being good at its end date; everything else
    /// only changes when the file does.
    fn fresh_at(&self, now: i64) -> bool {
        match &self.result {
            Ok(l) => good_until(l).is_some_and(|end| end > now),
            Err(_) => true,
        }
    }
}

static CACHE: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<(PathBuf, String), Cached>>> =
    std::sync::LazyLock::new(Default::default);

/// Keep a token that has just been checked (the next `current` re-reads it).
pub fn save(data_dir: &Path, token: &str) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(&serde_json::json!({ "token": token.trim() })).map_err(|e| e.to_string())?;
    crate::cloud::config::write_atomically(&file(data_dir), &bytes)?;
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).retain(|(path, _), _| path != &file(data_dir));
    Ok(())
}

/// Swap a license key (`OFFL-…`) for a token at the checkout Worker.
pub async fn fetch_token(endpoint: &str, key: &str) -> Result<String, String> {
    let body = serde_json::json!({ "key": key.trim().to_uppercase() }).to_string();
    let res = reqwest::Client::new()
        .post(endpoint)
        .header("Content-Type", "application/json")
        .body(body)
        .send()
        .await
        .map_err(|_| "Couldn't reach Offload's license service. Check the internet connection and try again.".to_string())?;
    let status = res.status();
    let v: serde_json::Value = serde_json::from_str(&res.text().await.unwrap_or_default()).unwrap_or_default();
    match v["token"].as_str() {
        Some(token) if status.is_success() => Ok(token.to_string()),
        _ => Err(v["error"].as_str().map(str::to_string).unwrap_or_else(|| format!("The license service answered {status}."))),
    }
}

/// What a re-check of a saved licence found. Only an explicit "refunded" from
/// the license service withdraws a licence: an unknown key, any other error or
/// no connection leaves the saved one as it is, so a server problem can never
/// switch off everyone's cloud backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recheck {
    /// A fresh token (a later end date after buying again, or the same one).
    Renewed(String),
    /// The plan was refunded; carries the service's sentence.
    Withdrawn(String),
    /// Nothing to act on: offline, an error, or an answer that isn't a refund.
    Unchanged,
}

/// Read the license service's answer to `POST /licence {key}`.
pub fn read_recheck(status: u16, body: &serde_json::Value) -> Recheck {
    match (status, body["token"].as_str()) {
        (200, Some(token)) => Recheck::Renewed(token.to_string()),
        (410, _) if body["refunded"] == serde_json::Value::Bool(true) => Recheck::Withdrawn(
            body["error"].as_str().unwrap_or("That licence was refunded.").to_string(),
        ),
        _ => Recheck::Unchanged,
    }
}

/// Ask the license service about the saved licence's key again.
pub async fn recheck(endpoint: &str, key: &str) -> Recheck {
    let body = serde_json::json!({ "key": key }).to_string();
    let sent = reqwest::Client::new()
        .post(endpoint)
        .header("Content-Type", "application/json")
        .timeout(std::time::Duration::from_secs(20))
        .body(body)
        .send()
        .await;
    let Ok(res) = sent else { return Recheck::Unchanged };
    let status = res.status().as_u16();
    let v: serde_json::Value = serde_json::from_str(&res.text().await.unwrap_or_default()).unwrap_or_default();
    read_recheck(status, &v)
}

/// The key inside the saved token, signature checked but end date ignored (an
/// ended plan bought again comes back to life on its next re-check).
pub fn saved_key(data_dir: &Path, public_key_b64: &str) -> Option<String> {
    saved_license(data_dir, public_key_b64).map(|l| l.key)
}

/// The saved licence, signature checked, with its end date, `recheck_by` and
/// computer ignored: what a re-check or a turn-off needs to send.
pub fn saved_license(data_dir: &Path, public_key_b64: &str) -> Option<License> {
    let token = saved_token(data_dir)?;
    verify_on(&token, public_key_b64, 0, None).ok()
}

/// What the site licence API is told about this computer. No name, no
/// address: the install id, the hash of the machine id, and versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Computer {
    pub install_id: String,
    pub device_hash: String,
    /// `macos`, `windows` or `linux` (`std::env::consts::OS`).
    pub os: String,
    pub os_version: Option<String>,
    pub app_version: String,
}

impl Computer {
    fn body(&self, key: &str) -> serde_json::Value {
        serde_json::json!({
            "key": key.trim().to_uppercase(),
            "install_id": self.install_id,
            "device_hash": self.device_hash,
            "os": self.os,
            "os_version": self.os_version,
            "app_version": self.app_version,
        })
    }
}

/// What the site said to "turn this key on here".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Activation {
    /// A token for this computer.
    Token(String),
    /// A final no (every computer in use, ended, refunded, stopped, too many
    /// tries, a bad field); carries the site's sentence.
    Refused(String),
    /// The site can't answer for this key (offline, not known there, not set
    /// up, a server error): ask the checkout Worker instead.
    Unavailable,
}

/// Read the site's answer to `POST {base}/activate`.
pub fn read_activation(status: u16, body: &serde_json::Value) -> Activation {
    let said = |fallback: &str| body["error"].as_str().unwrap_or(fallback).to_string();
    match (status, body["token"].as_str()) {
        (200, Some(token)) => Activation::Token(token.to_string()),
        (409, _) if body["status"] == "seat_limit" => Activation::Refused(said("This licence is already on every computer it allows.")),
        (400 | 410 | 429, _) => Activation::Refused(said("The licence service refused that key.")),
        _ => Activation::Unavailable,
    }
}

/// Read the site's answer to `POST {base}/refresh`. A refund or a stop
/// withdraws the licence; anything else (ended, seat freed elsewhere, server
/// trouble, offline) leaves the saved token, which runs out by itself at its
/// end date or `recheck_by`. So a server problem can never switch off
/// everyone's paid features at once.
pub fn read_refresh(status: u16, body: &serde_json::Value) -> Recheck {
    match (status, body["token"].as_str()) {
        (200, Some(token)) => Recheck::Renewed(token.to_string()),
        (410, _) if body["refunded"] == serde_json::Value::Bool(true) || body["revoked"] == serde_json::Value::Bool(true) => {
            Recheck::Withdrawn(body["error"].as_str().unwrap_or("That licence was stopped.").to_string())
        }
        _ => Recheck::Unchanged,
    }
}

async fn post_json(url: &str, body: &serde_json::Value) -> Option<(u16, serde_json::Value)> {
    let res = reqwest::Client::new()
        .post(url)
        .header("Content-Type", "application/json")
        .timeout(std::time::Duration::from_secs(20))
        .body(body.to_string())
        .send()
        .await
        .ok()?;
    let status = res.status().as_u16();
    Some((status, serde_json::from_str(&res.text().await.unwrap_or_default()).unwrap_or_default()))
}

/// Turn `key` on for this computer at the site licence API.
pub async fn activate(base: &str, computer: &Computer, key: &str) -> Activation {
    match post_json(&format!("{base}/activate"), &computer.body(key)).await {
        Some((status, body)) => read_activation(status, &body),
        None => Activation::Unavailable,
    }
}

/// Ask the site licence API for a fresh token for this computer.
pub async fn refresh(base: &str, computer: &Computer, key: &str) -> Recheck {
    match post_json(&format!("{base}/refresh"), &computer.body(key)).await {
        Some((status, body)) => read_refresh(status, &body),
        None => Recheck::Unchanged,
    }
}

/// Free this computer's seat at the site licence API.
pub async fn deactivate(base: &str, computer: &Computer, key: &str) -> Result<(), String> {
    match post_json(&format!("{base}/deactivate"), &computer.body(key)).await {
        Some((200, _)) => Ok(()),
        Some((_, body)) => Err(body["error"].as_str().unwrap_or("The licence service couldn't turn this computer off.").to_string()),
        None => Err("Couldn't reach Offload's licence service. Check the internet connection and try again.".to_string()),
    }
}

/// Forget the saved licence (it was refunded). The file keeps why, for the log.
pub fn withdraw(data_dir: &Path, why: &str) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(&serde_json::json!({ "withdrawn": why })).map_err(|e| e.to_string())?;
    crate::cloud::config::write_atomically(&file(data_dir), &bytes)?;
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).retain(|(path, _), _| path != &file(data_dir));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Signed by the Worker's own code (offload-site api/checkout/scripts/license-fixture.mjs)
    /// with a throwaway test key.
    fn fixture() -> serde_json::Value {
        serde_json::from_str(include_str!("../../fixtures/license/tokens.json")).unwrap()
    }

    const OCT_17_2026: i64 = 1_792_238_400; // 2026-10-17T12:00:00Z

    #[test]
    fn dates_as_the_worker_writes_them() {
        assert_eq!(unix_seconds("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(unix_seconds("2026-10-17T12:00:00.000Z"), Some(OCT_17_2026));
        assert_eq!(unix_seconds("2028-02-29T00:00:00Z"), Some(1_835_395_200));
        assert_eq!(unix_seconds("2026-13-01T00:00:00Z"), None);
        assert_eq!(unix_seconds("17/10/2026"), None);
    }

    #[test]
    fn a_token_from_the_worker_verifies_offline() {
        let f = fixture();
        let license = verify(f["valid"].as_str().unwrap(), f["test_public_key"].as_str().unwrap(), OCT_17_2026).unwrap();
        assert_eq!((license.plan.as_str(), license.email.as_str()), ("1y", "test@example.com"));
        assert_eq!(license.key, "OFFL-TEST-TEST-TEST-TEST");
    }

    #[test]
    fn expired_tampered_and_foreign_tokens_are_refused() {
        let f = fixture();
        let test_key = f["test_public_key"].as_str().unwrap();
        assert_eq!(verify(f["expired"].as_str().unwrap(), test_key, OCT_17_2026), Err(LicenseError::Expired("2026-01-17".into())));
        assert_eq!(verify(f["tampered"].as_str().unwrap(), test_key, OCT_17_2026), Err(LicenseError::BadSignature));
        // Signed by the test key, so the real key built into the app refuses it.
        assert_eq!(verify(f["valid"].as_str().unwrap(), PUBLIC_KEY, OCT_17_2026), Err(LicenseError::BadSignature));
        assert_eq!(verify("not-a-token", test_key, OCT_17_2026), Err(LicenseError::Malformed));
        assert!(LicenseError::Expired("2026-01-17".into()).message().contains("2026-01-17"));
    }

    #[test]
    fn verified_once_then_served_from_memory_until_the_file_or_the_date_changes() {
        let dir = std::env::temp_dir().join(format!("offload-license-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = fixture();
        let key = f["test_public_key"].as_str().unwrap();
        save(&dir, f["valid"].as_str().unwrap()).unwrap();
        assert!(current(&dir, key, OCT_17_2026).is_ok());
        // Served from memory: the cached result stands until the file changes.
        let cache_key = (file(&dir), key.to_string());
        assert!(CACHE.lock().unwrap().contains_key(&cache_key));
        // Past the end date the cache is not trusted (2099 token: still fine in 2098).
        assert!(current(&dir, key, unix_seconds("2098-12-31T00:00:00Z").unwrap()).is_ok());
        assert_eq!(current(&dir, key, unix_seconds("2099-01-02T00:00:00Z").unwrap()), Err(LicenseError::Expired("2099-01-01".into())));
        // A new token replaces the cached answer at once.
        save(&dir, f["expired"].as_str().unwrap()).unwrap();
        assert_eq!(current(&dir, key, OCT_17_2026), Err(LicenseError::Expired("2026-01-17".into())));
    }

    #[test]
    fn saved_tokens_round_trip_and_the_old_placeholder_counts_as_none() {
        let dir = std::env::temp_dir().join(format!("offload-license-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(file(&dir), br#"{"plan": "paid"}"#).unwrap();
        let f = fixture();
        let key = f["test_public_key"].as_str().unwrap();
        assert_eq!(current(&dir, key, OCT_17_2026), Err(LicenseError::Missing));
        save(&dir, f["valid"].as_str().unwrap()).unwrap();
        assert_eq!(current(&dir, key, OCT_17_2026).unwrap().plan, "1y");
    }

    #[test]
    fn only_an_explicit_refund_withdraws_a_licence() {
        use serde_json::json;
        assert_eq!(read_recheck(200, &json!({"token": "a.b"})), Recheck::Renewed("a.b".into()));
        assert_eq!(
            read_recheck(410, &json!({"error": "That licence was refunded.", "refunded": true})),
            Recheck::Withdrawn("That licence was refunded.".into())
        );
        // Ended (not refunded), unknown key, server trouble, odd answers: keep what is saved.
        assert_eq!(read_recheck(410, &json!({"error": "That licence has ended.", "refunded": false})), Recheck::Unchanged);
        assert_eq!(read_recheck(404, &json!({"error": "That licence key isn't known."})), Recheck::Unchanged);
        assert_eq!(read_recheck(503, &json!({"error": "Checkout isn't set up yet."})), Recheck::Unchanged);
        assert_eq!(read_recheck(200, &json!({})), Recheck::Unchanged);
        assert_eq!(read_recheck(410, &json!({"refunded": "true"})), Recheck::Unchanged);
    }

    #[test]
    fn a_paid_licence_unlocks_every_feature_and_a_lapsed_one_unlocks_none() {
        use Feature::*;
        let paid: Result<License, LicenseError> = Ok(License {
            key: "OFFL-A".into(),
            email: "a@b.co".into(),
            plan: "1y".into(),
            expires_at: "2027-10-17T00:00:00.000Z".into(),
            issued_at: String::new(),
            ..Default::default()
        });
        for f in [UnlimitedCopy, Verify, Cleanup, Cloud] {
            assert!(plan_allows(&paid, f), "paid unlocks {f:?}");
            // An expired or missing licence falls back to the free plan: no
            // paid feature, including unlimited copying.
            assert!(!plan_allows(&Err(LicenseError::Expired("2026-01-17".into())), f), "expired blocks {f:?}");
            assert!(!plan_allows(&Err(LicenseError::Missing), f), "no licence blocks {f:?}");
        }
    }

    #[test]
    fn a_site_token_verifies_on_its_own_computer_only() {
        let f = fixture();
        let pk = f["test_public_key"].as_str().unwrap();
        let mine = f["v2_device"].as_str().unwrap();
        let license = verify_on(f["v2_valid"].as_str().unwrap(), pk, OCT_17_2026, Some(mine)).unwrap();
        assert_eq!((license.v, license.key.as_str()), (2, "OFFL-TEST-TEST-TEST-TEST"));
        assert_eq!(license.device.as_deref(), Some(mine));
        // Upper-case hex is the same computer.
        assert!(verify_on(f["v2_valid"].as_str().unwrap(), pk, OCT_17_2026, Some(&mine.to_uppercase())).is_ok());
        // A license.json copied to another computer.
        assert_eq!(verify_on(f["v2_other_device"].as_str().unwrap(), pk, OCT_17_2026, Some(mine)), Err(LicenseError::OtherComputer));
        // Reading the key back ignores the computer.
        assert!(verify_on(f["v2_other_device"].as_str().unwrap(), pk, OCT_17_2026, None).is_ok());
        // The Worker's v1 tokens carry no computer and still verify.
        assert!(verify_on(f["valid"].as_str().unwrap(), pk, OCT_17_2026, Some(mine)).is_ok());
    }

    #[test]
    fn a_site_token_waits_for_a_check_once_its_recheck_date_passes() {
        let f = fixture();
        let pk = f["test_public_key"].as_str().unwrap();
        let mine = Some(f["v2_device"].as_str().unwrap());
        let token = f["v2_recheck_passed"].as_str().unwrap(); // recheck_by 2026-10-31T12:00Z
        assert!(verify_on(token, pk, OCT_17_2026, mine).is_ok());
        let nov_1 = unix_seconds("2026-11-01T00:00:00Z").unwrap();
        let err = verify_on(token, pk, nov_1, mine).unwrap_err();
        assert_eq!(err, LicenseError::CheckNeeded("2026-10-17".into()));
        assert!(err.message().contains("2026-10-17"));
        // Its key can still be read for the check that would renew it.
        let dir = std::env::temp_dir().join(format!("offload-license-recheck-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        save(&dir, token).unwrap();
        assert_eq!(saved_license(&dir, pk).map(|l| l.v), Some(2));
        // The in-memory answer is not trusted past recheck_by either.
        assert!(current(&dir, pk, OCT_17_2026).is_ok());
        assert!(matches!(current(&dir, pk, nov_1), Err(LicenseError::CheckNeeded(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_device_hash_hides_the_machine_id() {
        let h = device_hash("  ABCD-1234 ");
        assert_eq!(h.len(), 64);
        assert!(h.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        assert_eq!(h, device_hash("abcd-1234"), "case and spaces don't change it");
        assert_ne!(h, device_hash("abcd-1235"));
        assert!(!h.contains("abcd"));
    }

    #[test]
    fn machine_ids_are_read_from_the_system_tools_output() {
        let ioreg = "+-o J314sAP  <class IOPlatformExpertDevice, id 0x100000215>\n    {\n      \"IOPlatformSerialNumber\" = \"XXXX\"\n      \"IOPlatformUUID\" = \"0A1B2C3D-1111-2222-3333-444455556666\"\n    }\n";
        assert_eq!(parse_ioreg(ioreg).as_deref(), Some("0A1B2C3D-1111-2222-3333-444455556666"));
        assert_eq!(parse_ioreg("nothing here"), None);
        let reg = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Cryptography\r\n    MachineGuid    REG_SZ    6f1e2d3c-aaaa-bbbb-cccc-0123456789ab\r\n\r\n";
        assert_eq!(parse_reg(reg).as_deref(), Some("6f1e2d3c-aaaa-bbbb-cccc-0123456789ab"));
        assert_eq!(parse_reg("ERROR: The system was unable to find the specified registry key"), None);
    }

    #[test]
    fn the_site_answers_to_turning_a_key_on() {
        use serde_json::json;
        assert_eq!(read_activation(200, &json!({"status": "ok", "token": "a.b"})), Activation::Token("a.b".into()));
        assert_eq!(
            read_activation(409, &json!({"status": "seat_limit", "max_devices": 2, "error": "Full."})),
            Activation::Refused("Full.".into())
        );
        assert!(matches!(read_activation(410, &json!({"status": "refunded", "refunded": true})), Activation::Refused(_)));
        assert!(matches!(read_activation(429, &json!({"status": "rate_limited"})), Activation::Refused(_)));
        // Keys the site doesn't hold yet, a site not set up, server trouble: ask the Worker.
        assert_eq!(read_activation(404, &json!({"status": "unknown_key"})), Activation::Unavailable);
        assert_eq!(read_activation(503, &json!({"error": "Not set up."})), Activation::Unavailable);
        assert_eq!(read_activation(500, &json!({})), Activation::Unavailable);
        assert_eq!(read_activation(200, &json!({})), Activation::Unavailable);
    }

    #[test]
    fn only_a_refund_or_a_stop_from_the_site_withdraws_a_licence() {
        use serde_json::json;
        assert_eq!(read_refresh(200, &json!({"token": "a.b"})), Recheck::Renewed("a.b".into()));
        assert_eq!(read_refresh(410, &json!({"refunded": true, "error": "Refunded."})), Recheck::Withdrawn("Refunded.".into()));
        assert!(matches!(read_refresh(410, &json!({"revoked": true})), Recheck::Withdrawn(_)));
        // Ended, seat freed, unknown, server trouble: the saved token runs out by itself.
        assert_eq!(read_refresh(410, &json!({"status": "expired", "refunded": false, "revoked": false})), Recheck::Unchanged);
        assert_eq!(read_refresh(409, &json!({"status": "not_activated"})), Recheck::Unchanged);
        assert_eq!(read_refresh(404, &json!({"status": "unknown_key"})), Recheck::Unchanged);
        assert_eq!(read_refresh(503, &json!({})), Recheck::Unchanged);
    }

    #[test]
    fn the_computer_sends_no_name_and_a_normalised_key() {
        let c = Computer {
            install_id: "1b4e28ba-2fa1-41d2-883f-0016d3cca427".into(),
            device_hash: "d".repeat(64),
            os: "macos".into(),
            os_version: Some("15.2".into()),
            app_version: "2.0.1".into(),
        };
        let body = c.body(" offl-abcd-efgh-jkmn-pqrs ");
        assert_eq!(body["key"], "OFFL-ABCD-EFGH-JKMN-PQRS");
        assert_eq!(body.as_object().unwrap().len(), 6);
        assert!(body.get("device_name").is_none());
    }

    #[test]
    fn a_withdrawn_licence_reads_as_none_and_its_key_is_gone() {
        let dir = std::env::temp_dir().join(format!("offload-license-withdraw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = fixture();
        let pk = f["test_public_key"].as_str().unwrap();
        save(&dir, f["valid"].as_str().unwrap()).unwrap();
        assert_eq!(saved_key(&dir, pk).as_deref(), Some("OFFL-TEST-TEST-TEST-TEST"));
        assert!(current(&dir, pk, OCT_17_2026).is_ok());
        withdraw(&dir, "That licence was refunded.").unwrap();
        assert_eq!(saved_key(&dir, pk), None);
        assert_eq!(current(&dir, pk, OCT_17_2026), Err(LicenseError::Missing));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
