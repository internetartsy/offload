//! Make a connection log safe to send to support.
//!
//! The log is what makes a "this didn't work" report useful, and it is
//! written for a person reading their own machine's diagnostics, not for a
//! third party. Before any of it leaves the computer it goes through
//! [`redact`]. Rules, in the order they run:
//!
//! - **Secrets the app knows** (the camera's Wi-Fi password, a licence key)
//!   are replaced wherever they appear. `networksetup`, `nmcli` and `netsh`
//!   are run with the password as an argument, and their error text is logged
//!   as-is, so nothing guarantees a failure never echoes its own command line.
//! - **Password-shaped text** the app did not know about: `password …`,
//!   `password=…`, a `<keyMaterial>` element, the last argument of
//!   `-setairportnetwork`.
//! - **Tokens in URLs**: values of `token`, `key`, `secret`, `sig`,
//!   `signature`, `password`, `auth` and the AWS signing parameters.
//! - **Licence keys** (`OFFL-…`) and **email addresses**.
//! - **Home folders**: the person's home becomes `~`; any other user folder
//!   becomes `[user]`. Paths otherwise stay, because they say where copying
//!   went wrong.
//! - **Network addresses**: MAC addresses are removed. IPv4 on the camera's
//!   own network (`192.168.2.x`) is kept: it is the camera and this computer
//!   on the camera's access point, and support needs it to see whether the
//!   join worked. Other private addresses keep their network and lose the
//!   host (`10.0.0.x`); public ones and IPv6 are removed.
//!
//! What is deliberately kept: timestamps, protocol hex dumps, the camera's
//! model and name, the Bluetooth peripheral id (CoreBluetooth randomises it
//! per computer) and the truncated pairing identity the log already prints.
//!
//! This only cleans text. Never attach the app's state (`snapshot()`), which
//! carries the Wi-Fi password outright: send the redacted log, show the
//! person exactly what will be sent, and let them choose.

use std::net::Ipv4Addr;
use std::sync::LazyLock;

use regex::{Captures, Regex};

/// What [`redact`] puts in place of a removed value.
pub const MARK: &str = "[redacted]";

/// The camera's own access-point network, kept as-is.
const CAMERA_NET: [u8; 3] = [192, 168, 2];

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("redaction pattern")
}

static PASSWORD_WORD: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?i)\b(password|passphrase|psk)(\s*[:=]\s*|\s+)("[^"]*"|'[^']*'|[^\s,;)\]]+)"#));
static KEY_MATERIAL: LazyLock<Regex> = LazyLock::new(|| re(r"(?is)(<keyMaterial>).*?(</keyMaterial>)"));
static AIRPORT: LazyLock<Regex> = LazyLock::new(|| re(r#"(-setairportnetwork\s+\S+\s+(?:"[^"]*"|\S+)\s+)("[^"]*"|\S+)"#));
static URL_SECRET: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)([?&](?:token|access_token|key|api_key|secret|sig|signature|password|auth|x-amz-signature|x-amz-credential|x-amz-security-token)=)[^&\s#]+")
});
static LICENCE: LazyLock<Regex> = LazyLock::new(|| re(r"\bOFFL-[A-Za-z0-9-]+"));
static EMAIL: LazyLock<Regex> = LazyLock::new(|| re(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b"));
static USER_DIR: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)(/Users/|/home/|\b[A-Z]:\\Users\\)([^/\\\s]+)"));
static MAC: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\b[0-9a-f]{2}(?:[:-][0-9a-f]{2}){5}\b"));
static IPV6: LazyLock<Regex> = LazyLock::new(|| {
    // Needs "::" or all eight groups, so "13:47:31" timestamps never match.
    re(r"(?i)\b(?:[0-9a-f]{1,4}:){7}[0-9a-f]{1,4}\b|(?:\b[0-9a-f]{1,4})?(?::[0-9a-f]{1,4})*::(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4})*)?(?:%[0-9a-z]+)?")
});
static IPV4: LazyLock<Regex> = LazyLock::new(|| re(r"\b(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})\b"));

/// Remove anything private from `text` (a connection log), keeping what
/// support needs. `home` is this computer's home folder; `secrets` are values
/// the app knows are secret (the camera's Wi-Fi password, a licence key).
pub fn redact(text: &str, home: Option<&str>, secrets: &[&str]) -> String {
    let mut out = text.to_string();

    // Longest first, so a secret that contains a shorter one goes whole.
    // Under 8 characters is skipped: a WPA password is at least 8, and
    // replacing a short value everywhere would shred timestamps and byte
    // counts while protecting nothing real.
    let mut known: Vec<&str> = secrets.iter().copied().filter(|s| s.chars().count() >= 8).collect();
    known.sort_by_key(|s| std::cmp::Reverse(s.len()));
    for secret in known {
        out = out.replace(secret, MARK);
    }

    out = KEY_MATERIAL.replace_all(&out, format!("${{1}}{MARK}${{2}}")).into_owned();
    out = AIRPORT.replace_all(&out, format!("${{1}}{MARK}")).into_owned();
    out = PASSWORD_WORD
        .replace_all(&out, |c: &Captures| {
            let value = &c[3];
            // The Bluetooth log already writes "[password withheld]"; leave it.
            // Already redacted (this text has been through here before).
            if value.starts_with("withheld") || value.starts_with("[redacted") {
                c[0].to_string()
            } else {
                format!("{}{}{MARK}", &c[1], &c[2])
            }
        })
        .into_owned();
    out = URL_SECRET.replace_all(&out, format!("${{1}}{MARK}")).into_owned();
    out = LICENCE.replace_all(&out, format!("OFFL-{MARK}")).into_owned();
    out = EMAIL.replace_all(&out, "[email]").into_owned();

    if let Some(home) = home.map(|h| h.trim_end_matches(['/', '\\'])).filter(|h| h.len() > 1) {
        out = out.replace(home, "~");
    }
    out = USER_DIR.replace_all(&out, "${1}[user]").into_owned();

    out = MAC.replace_all(&out, "[mac]").into_owned();
    out = IPV6.replace_all(&out, "[ipv6]").into_owned();
    out = IPV4
        .replace_all(&out, |c: &Captures| {
            let octets: Option<Vec<u8>> = (1..=4).map(|i| c[i].parse::<u8>().ok()).collect();
            let Some(o) = octets else { return c[0].to_string() }; // not an address (a part over 255)
            let ip = Ipv4Addr::new(o[0], o[1], o[2], o[3]);
            if o[..3] == CAMERA_NET {
                c[0].to_string()
            } else if ip.is_private() || ip.is_loopback() || ip.is_link_local() {
                format!("{}.{}.{}.x", o[0], o[1], o[2])
            } else {
                "[ip]".to_string()
            }
        })
        .into_owned();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/mic";

    fn r(text: &str) -> String {
        redact(text, Some(HOME), &[])
    }

    #[test]
    fn known_secrets_go_wherever_they_appear() {
        let line = "wifi: join attempt 2 failed: Could not join OsmoPocket4 with s3cretPass99 (-3912)";
        let out = redact(line, Some(HOME), &["s3cretPass99"]);
        assert!(!out.contains("s3cretPass99"), "{out}");
        assert!(out.contains("OsmoPocket4"), "the network name is not secret: {out}");
        // Shorter than any WPA password: left alone rather than shredding the log.
        assert_eq!(redact("13:47:31 copied 1234567 bytes", None, &["1234567"]), "13:47:31 copied 1234567 bytes");
    }

    #[test]
    fn password_shaped_text_is_removed_even_when_the_app_did_not_know_it() {
        assert_eq!(r("nmcli dev wifi connect Cam password hunter22"), format!("nmcli dev wifi connect Cam password {MARK}"));
        assert_eq!(r("psk=abc12345, ssid=Cam"), format!("psk={MARK}, ssid=Cam"));
        assert_eq!(r(r#"Password: "two words""#), format!("Password: {MARK}"));
        assert_eq!(r("<keyMaterial>abc12345</keyMaterial>"), format!("<keyMaterial>{MARK}</keyMaterial>"));
        assert_eq!(r("networksetup -setairportnetwork en0 OsmoCam pass1234"), format!("networksetup -setairportnetwork en0 OsmoCam {MARK}"));
    }

    #[test]
    fn the_bluetooth_logs_own_marker_is_left_as_it_is() {
        let line = "13:47:34 ble: <- 0x07/0x0e reply (14 bytes) on fff4 [password withheld]";
        assert_eq!(r(line), line);
    }

    #[test]
    fn tokens_in_urls_licence_keys_and_emails() {
        assert_eq!(
            r("GET https://x.r2.dev/a.mp4?X-Amz-Signature=deadbeef&part=2"),
            format!("GET https://x.r2.dev/a.mp4?X-Amz-Signature={MARK}&part=2")
        );
        assert_eq!(r("licence OFFL-AB12-CD34-EF56 saved"), format!("licence OFFL-{MARK} saved"));
        assert_eq!(r("receipt sent to pat@example.com"), "receipt sent to [email]");
    }

    #[test]
    fn home_folders_lose_the_persons_name_but_keep_the_path() {
        assert_eq!(r("saving to /Users/mic/Movies/Offload/4K"), "saving to ~/Movies/Offload/4K");
        assert_eq!(r("other user /Users/alex/Movies"), "other user /Users/[user]/Movies");
        assert_eq!(r(r"C:\Users\Alex\Videos\Offload"), r"C:\Users\[user]\Videos\Offload");
        assert_eq!(r("/home/sam/Videos"), "/home/[user]/Videos");
        // A trailing slash on the home folder does not matter.
        assert_eq!(redact("/Users/mic/x", Some("/Users/mic/"), &[]), "~/x");
    }

    #[test]
    fn addresses_keep_the_camera_network_and_drop_the_rest() {
        assert_eq!(
            r("wifi: join attempt 1 accepted; this computer's Wi-Fi address: 192.168.2.150, router: 192.168.2.1"),
            "wifi: join attempt 1 accepted; this computer's Wi-Fi address: 192.168.2.150, router: 192.168.2.1",
        );
        assert_eq!(r("home router 192.168.1.1, laptop 10.0.0.42"), "home router 192.168.1.x, laptop 10.0.0.x");
        assert_eq!(r("public 203.0.113.9"), "public [ip]");
        assert_eq!(r("bssid a4:5e:60:12:34:56"), "bssid [mac]");
        assert_eq!(r("addr fe80::1c2b:3a4d%en0"), "addr [ipv6]");
    }

    #[test]
    fn diagnostics_survive() {
        // Timestamps, hex dumps, versions, byte counts and peripheral ids stay.
        let lines = [
            "Offload 2.0.0 · macos · OsmoPocket4P-715B (Osmo Pocket 4 Pro)",
            "13:47:31 ble: connecting to 985b6c30-d71f-ca6d-fd03-1fd9d1400943",
            "13:47:32 ble: <- 0x07/0x45 reply (2 bytes) on fff4 [550f04a207029280c007450008ac48]",
            "13:47:32 ble: pairing as 3ab1b5bc…",
            "copied DJI_20261012013118_0093_D.MP4 (76543210 bytes) in 2.1s",
            "not an address 999.1.1.1",
        ];
        for line in lines {
            assert_eq!(r(line), line);
        }
    }

    #[test]
    fn redacting_twice_changes_nothing_more() {
        let raw = "password=abc12345 at /Users/mic/x from 10.1.2.3 and a4:5e:60:12:34:56";
        let once = r(raw);
        assert_eq!(r(&once), once);
    }
}
