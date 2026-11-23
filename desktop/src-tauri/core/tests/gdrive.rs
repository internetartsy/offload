//! Google Drive end to end, against the stand-in Drive in
//! `support/fake_drive.rs`: the browser sign-in with PKCE, folders made on
//! the way, uploads in resumable pieces, a dropped piece picked up where
//! Drive says it got to, Stop leaving nothing behind, an expired access
//! token refreshed, a revoked sign-in reported, and the upload queue
//! verifying by size. Nothing here reaches Google.

use std::cell::Cell;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Duration;

use offload_core::cloud::gdrive::{begin_sign_in, DriveTarget};
use offload_core::cloud::ledger::Ledger;
use offload_core::cloud::queue::{Batch, Item, Uploader};
use offload_core::cloud::target::{CloudTarget, CHUNK, STOPPED};
#[path = "support/fake_drive.rs"]
mod fake_drive;
use fake_drive::{FakeDrive, EMAIL};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("offload-gdrive-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn clip(dir: &PathBuf, name: &str, len: usize, seed: u8) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, (0..len).map(|i| ((i % 251) as u8).wrapping_add(seed)).collect::<Vec<_>>()).unwrap();
    path
}

fn drive(fake: &FakeDrive) -> DriveTarget {
    DriveTarget::new(fake.endpoints(), FakeDrive::client(), &fake.signed_in(), "Offload")
}

/// What the browser does after the consent page: load the redirect address.
fn browser_visits(url: &str) {
    let url = reqwest::Url::parse(url).unwrap();
    let mut s = TcpStream::connect((url.host_str().unwrap(), url.port().unwrap())).unwrap();
    let target = match url.query() {
        Some(q) => format!("{}?{q}", url.path()),
        None => url.path().to_string(),
    };
    s.write_all(format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").as_bytes()).unwrap();
    let mut page = String::new();
    let _ = s.read_to_string(&mut page);
}

fn params(url: &str) -> HashMap<String, String> {
    reqwest::Url::parse(url).unwrap().query_pairs().into_owned().collect()
}

#[test]
fn signing_in_swaps_the_browser_code_for_a_lasting_token() {
    let fake = FakeDrive::start();
    let sign_in = begin_sign_in(&fake.endpoints(), &FakeDrive::client()).unwrap();
    let p = params(&sign_in.url);
    assert!(sign_in.url.starts_with(&format!("{}/auth?", fake.base())));
    // Google issues a code tied to the PKCE challenge in the consent address.
    let code = fake.authorize(&p["code_challenge"]);
    let back = format!("{}/?state={}&code={code}&scope=x", p["redirect_uri"], p["state"]);
    let redirect = p["redirect_uri"].clone();
    let browser = std::thread::spawn(move || {
        browser_visits(&format!("{redirect}/favicon.ico")); // ignored, the wait goes on
        browser_visits(&back);
    });
    let account = sign_in.finish(Duration::from_secs(10)).unwrap();
    browser.join().unwrap();
    assert_eq!(account.email, EMAIL);
    // The token it hands back is one Drive accepts.
    let target = DriveTarget::new(fake.endpoints(), FakeDrive::client(), &account.refresh_token, "");
    target.check().unwrap();
}

#[test]
fn a_cancelled_or_forged_sign_in_is_refused() {
    let fake = FakeDrive::start();
    let sign_in = begin_sign_in(&fake.endpoints(), &FakeDrive::client()).unwrap();
    let p = params(&sign_in.url);
    let back = format!("{}/?state={}&error=access_denied", p["redirect_uri"], p["state"]);
    std::thread::spawn(move || browser_visits(&back));
    assert_eq!(sign_in.finish(Duration::from_secs(10)).unwrap_err(), "Google sign-in was cancelled.");

    let sign_in = begin_sign_in(&fake.endpoints(), &FakeDrive::client()).unwrap();
    let p = params(&sign_in.url);
    let code = fake.authorize(&p["code_challenge"]);
    let forged = format!("{}/?state=not-ours&code={code}", p["redirect_uri"]);
    std::thread::spawn(move || browser_visits(&forged));
    assert!(sign_in.finish(Duration::from_secs(10)).unwrap_err().contains("didn't match"));

    // A code issued for another challenge (someone else's sign-in) fails at the swap.
    let sign_in = begin_sign_in(&fake.endpoints(), &FakeDrive::client()).unwrap();
    let p = params(&sign_in.url);
    let stolen = fake.authorize("a-different-challenge");
    let back = format!("{}/?state={}&code={stolen}", p["redirect_uri"], p["state"]);
    std::thread::spawn(move || browser_visits(&back));
    assert!(sign_in.finish(Duration::from_secs(10)).is_err());
}

#[test]
fn a_clip_goes_up_in_pieces_into_folders_made_on_the_way() {
    let fake = FakeDrive::start();
    let target = drive(&fake);
    let dir = temp("pieces");
    let len = CHUNK * 2 + 12_345;
    let local = clip(&dir, "DJI_0001.MP4", len, 0);
    let calls = Cell::new(0);
    let last = Cell::new(0u64);
    let sent = target.upload(&local, "2026-10-12/4K 60fps Landscape/DJI_0001.MP4", &|n| { calls.set(calls.get() + 1); last.set(n); }, &|| false).unwrap();
    assert_eq!(sent, len as u64);
    assert_eq!(last.get(), len as u64);
    assert_eq!(calls.get(), 3, "one progress call per piece");
    let on_drive = fake.file_at("Offload/2026-10-12/4K 60fps Landscape/DJI_0001.MP4").expect("file in its folders");
    assert_eq!(on_drive.data, std::fs::read(&local).unwrap());
    assert_eq!(target.remote_size("2026-10-12/4K 60fps Landscape/DJI_0001.MP4").unwrap(), Some(len as u64));
    // Asking about a file that isn't there makes no folders.
    assert_eq!(target.remote_size("2027-01-01/missing.MP4").unwrap(), None);
    assert!(fake.file_at("Offload/2027-01-01").is_none());
    // An empty file is fine too.
    let empty = clip(&dir, "empty.txt", 0, 0);
    assert_eq!(target.upload(&empty, "empty.txt", &|_| {}, &|| false).unwrap(), 0);
    assert_eq!(fake.file_at("Offload/empty.txt").unwrap().data.len(), 0);
}

#[test]
fn a_dropped_piece_carries_on_from_what_drive_kept() {
    let fake = FakeDrive::start();
    let target = drive(&fake);
    let dir = temp("dropped");
    let local = clip(&dir, "long.MP4", CHUNK * 3, 7);
    fake.drop_pieces.store(2, Ordering::SeqCst);
    target.upload(&local, "long.MP4", &|_| {}, &|| false).unwrap();
    assert_eq!(fake.file_at("Offload/long.MP4").unwrap().data, std::fs::read(&local).unwrap(), "no byte lost or doubled");
    assert_eq!(fake.status_checks.load(Ordering::SeqCst), 2, "asked Drive what it had after each drop");
}

#[test]
fn the_same_name_again_replaces_it_instead_of_adding_a_second() {
    let fake = FakeDrive::start();
    let target = drive(&fake);
    let dir = temp("replace");
    let first = clip(&dir, "a.MP4", 1000, 1);
    let second = clip(&dir, "b.MP4", 2000, 2);
    target.upload(&first, "day/clip.MP4", &|_| {}, &|| false).unwrap();
    target.upload(&second, "day/clip.MP4", &|_| {}, &|| false).unwrap();
    assert_eq!(fake.count_named("clip.MP4"), 1);
    assert_eq!(fake.file_at("Offload/day/clip.MP4").unwrap().data, std::fs::read(&second).unwrap());
    assert_eq!(fake.count_named("day"), 1, "the folder is found, not made twice");
}

#[test]
fn stop_cancels_the_upload_and_leaves_nothing() {
    let fake = FakeDrive::start();
    let target = drive(&fake);
    let dir = temp("stop");
    let local = clip(&dir, "big.MP4", CHUNK * 3, 3);
    let seen = Cell::new(0u64);
    let err = target.upload(&local, "big.MP4", &|n| seen.set(n), &|| seen.get() >= CHUNK as u64).unwrap_err();
    assert_eq!(err, STOPPED);
    assert!(fake.file_at("Offload/big.MP4").is_none());
    assert_eq!(fake.open_sessions(), 0);
    assert_eq!(fake.cancelled_sessions.load(Ordering::SeqCst), 1);
}

#[test]
fn an_expired_access_token_is_renewed_and_a_revoked_sign_in_is_named() {
    let fake = FakeDrive::start();
    let target = drive(&fake);
    let dir = temp("tokens");
    let local = clip(&dir, "c.MP4", 4096, 4);
    target.upload(&local, "c.MP4", &|_| {}, &|| false).unwrap();
    assert_eq!(fake.refreshes.load(Ordering::SeqCst), 1);
    fake.expire_access();
    target.upload(&local, "d.MP4", &|_| {}, &|| false).unwrap();
    assert_eq!(fake.refreshes.load(Ordering::SeqCst), 2, "one 401, one refresh, then on");
    fake.revoke();
    let err = target.upload(&local, "e.MP4", &|_| {}, &|| false).unwrap_err();
    assert!(err.contains("sign in again"), "{err}");
}

#[test]
fn test_connection_writes_and_removes_a_marker() {
    let fake = FakeDrive::start();
    drive(&fake).check().unwrap();
    assert!(fake.file_at("Offload").is_some(), "the root folder exists now");
    assert_eq!(fake.count_named(".offload-check"), 0);
}

#[test]
fn the_upload_queue_sends_to_drive_and_checks_each_size() {
    let fake = FakeDrive::start();
    let dir = temp("queue");
    let data = temp("queue-data");
    let a = clip(&dir, "A.MP4", CHUNK + 10, 5);
    let b = clip(&dir, "B.JPG", 3000, 6);
    let items = vec![
        Item::new(&a, "2026-10-12/A.MP4", "A.MP4", "4K", (CHUNK + 10) as u64),
        Item::new(&b, "2026-10-12/B.JPG", "B.JPG", "Photo", 3000),
    ];
    let refresh = fake.signed_in();
    let target = Box::new(DriveTarget::new(fake.endpoints(), FakeDrive::client(), &refresh, "Footage"));
    let up = Uploader::start(Batch::new("gd", "Google Drive · someone", items.clone()), target, dir.join("q.json"), Some(Ledger::open(&data)));
    up.join();
    let snap = up.snapshot();
    assert_eq!(snap["phase"], "done", "{snap}");
    assert_eq!(snap["totals"]["uploaded"], 2);
    assert!(snap["items"].as_array().unwrap().iter().all(|i| i["verified"] == true));
    assert_eq!(fake.file_at("Footage/2026-10-12/A.MP4").unwrap().data, std::fs::read(&a).unwrap());

    // Again: the ledger knows both are there.
    let target = Box::new(DriveTarget::new(fake.endpoints(), FakeDrive::client(), &refresh, "Footage"));
    let again = Uploader::start(Batch::new("gd", "Google Drive · someone", items), target, dir.join("q.json"), Some(Ledger::open(&data)));
    again.join();
    assert_eq!(again.snapshot()["totals"]["skipped"], 2);
}
