//! Snapshot test: a whole connection log through `redact`, compared with the
//! stored result in tests/snapshots/. A change to what support sees shows up
//! as a reviewable diff. To accept a deliberate change: `cargo insta review`
//! (or run with INSTA_UPDATE=always and check the new .snap file).

use offload_core::redact::redact;

const LOG: &str = "\
13:47:31 wifi: joining OsmoPocket4Pro-1A2B with password hunter2222
13:47:33 wifi: join attempt 1 accepted; this computer's Wi-Fi address: 192.168.2.150, router: 192.168.2.1
13:47:33 wifi: home router was 192.168.1.1, laptop 10.0.0.42, public 203.0.113.9
13:47:34 ble: paired with a4:5e:60:12:34:56 [password withheld]
13:47:35 http: GET http://192.168.2.1/DCIM/100MEDIA/DJI_0001.MP4 Range: bytes=0-0
13:47:36 save: writing /Users/mic/Movies/Offload/2026-12-20/DJI_0001.MP4
13:47:36 save: second copy to /Volumes/Shuttle/Offload and C:\\Users\\Alex\\Videos\\Offload
13:48:02 cloud: PUT https://x.r2.dev/a.mp4?X-Amz-Signature=deadbeef&part=2
13:48:05 licence: OFFL-AB12-CD34-EF56 activated for pat@example.com
13:48:06 net: fe80::1c2b:3a4d%en0 up
13:48:07 job: 12 clips, 3.4 GB in 4m12s, all verified (BLAKE3)
";

#[test]
fn a_connection_log_keeps_what_support_needs_and_nothing_private() {
    let out = redact(LOG, Some("/Users/mic"), &["OsmoPocket4Pro-secret"]);
    insta::assert_snapshot!(out);
}
