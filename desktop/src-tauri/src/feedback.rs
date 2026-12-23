//! "Send feedback": a short report from the app to the maintainer, through
//! offload.live's `/api/feedback` (offload-site), which emails it. The mail
//! key and the recipient stay on the server: a shipped app can be opened and
//! read, and anyone holding them could send as Offload.
//!
//! One-way, with an optional email the maintainer can reply to. The
//! technical log is attached only when the person ticks it, after
//! [`crate::redact::redact`] has removed anything private, and the window
//! shows them exactly what will be sent first ([`build`] feeds both the
//! preview and the send, so the two can't differ). The app's own state is
//! never attached: its snapshot carries the camera's Wi-Fi password.
//!
//! Reports are tied to an anonymous install id (`feedback-id`, made here),
//! which only lets the Worker cap reports per install per day. It is not the
//! pairing identity: that one is what the camera approved, and stays home.

use std::path::Path;

use serde_json::{json, Value};

/// Where reports are sent. With None the window says feedback can't be sent
/// yet instead of failing on send.
pub const FEEDBACK_ENDPOINT: Option<&str> = Some("https://offload.live/api/feedback");

pub const MAX_MESSAGE_CHARS: usize = 4000;
/// The Worker accepts 64 KB bodies; the log keeps its most recent part.
pub const MAX_LOG_BYTES: usize = 48 * 1024;

/// This install's anonymous id for the Worker's daily cap, made on first use.
pub fn install_id(data_dir: &Path) -> String {
    let path = data_dir.join("feedback-id");
    if let Ok(id) = std::fs::read_to_string(&path) {
        let id = id.trim();
        if uuid::Uuid::parse_str(id).is_ok() {
            return id.to_string();
        }
    }
    let id = uuid::Uuid::new_v4().to_string();
    let _ = std::fs::create_dir_all(data_dir);
    let _ = std::fs::write(&path, &id);
    id
}

/// The end of `text`, at most `max_bytes`, cut on a line boundary, saying so
/// when anything was left out. The end is where a failed attempt is.
pub fn tail(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_string();
    }
    let mut start = text.len() - max_bytes;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let rest = &text[start..];
    let rest = rest.find('\n').map_or(rest, |i| &rest[i + 1..]);
    format!("[earlier lines left out]\n{rest}")
}

fn looks_like_email(email: &str) -> bool {
    let Some((user, domain)) = email.split_once('@') else { return false };
    email.len() <= 254 && !user.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.') && !email.contains(char::is_whitespace)
}

/// What the person typed, plus what the app adds.
pub struct Report<'a> {
    pub message: &'a str,
    pub email: &'a str,
    /// The raw connection log, when the person chose to attach it.
    pub log: Option<&'a str>,
}

/// Who is sending, and what must not leave the computer.
pub struct Context<'a> {
    pub install: &'a str,
    pub app_version: &'a str,
    pub os: &'a str,
    pub home: Option<&'a str>,
    /// Values the app knows are secret: the camera's Wi-Fi password, the
    /// licence key and token. Removed from the log wherever they appear.
    pub secrets: &'a [&'a str],
}

/// The exact body sent to the Worker. The preview shows this same value.
pub fn build(report: &Report, ctx: &Context) -> Result<Value, String> {
    let message = report.message.trim();
    if message.is_empty() {
        return Err("Write a few words about what happened.".into());
    }
    if message.chars().count() > MAX_MESSAGE_CHARS {
        return Err(format!("That's a long one: keep it under {MAX_MESSAGE_CHARS} characters, and attach the log for the details."));
    }
    let email = report.email.trim();
    if !email.is_empty() && !looks_like_email(email) {
        return Err("That email address doesn't look right. Leave it empty if you don't need a reply.".into());
    }
    let log = report.log.map(|raw| tail(&crate::redact::redact(raw, ctx.home, ctx.secrets), MAX_LOG_BYTES));
    Ok(json!({
        "install": ctx.install,
        "message": message,
        "email": if email.is_empty() { Value::Null } else { json!(email) },
        "app_version": ctx.app_version,
        "os": ctx.os,
        "log": log,
    }))
}

/// Send a report built by [`build`].
pub async fn send(endpoint: &str, body: &Value) -> Result<(), String> {
    let res = reqwest::Client::new()
        .post(endpoint)
        .header("Content-Type", "application/json")
        .timeout(std::time::Duration::from_secs(20))
        .body(body.to_string())
        .send()
        .await
        .map_err(|_| "Couldn't reach Offload's feedback service. Check the internet connection and try again.".to_string())?;
    let status = res.status();
    if status.is_success() {
        return Ok(());
    }
    let v: Value = serde_json::from_str(&res.text().await.unwrap_or_default()).unwrap_or_default();
    Err(v["error"].as_str().map(str::to_string).unwrap_or_else(|| format!("The feedback service answered {status}.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx<'a>(secrets: &'a [&'a str]) -> Context<'a> {
        Context { install: "6f1c1e3a-7d1b-4c55-9a3e-2a9b8f0c1d2e", app_version: "2.0.0", os: "macos", home: Some("/Users/mic"), secrets }
    }

    #[test]
    fn a_report_carries_only_what_was_typed_and_what_the_app_adds() {
        let body = build(&Report { message: "  Pairing hung at Join  ", email: "", log: None }, &ctx(&[])).unwrap();
        assert_eq!(body["message"], "Pairing hung at Join");
        assert_eq!(body["email"], Value::Null);
        assert_eq!(body["log"], Value::Null, "no log unless the person attaches it");
        assert_eq!(body["app_version"], "2.0.0");
        assert_eq!(body["os"], "macos");
        let mut keys: Vec<&String> = body.as_object().unwrap().keys().collect();
        keys.sort(); // key order depends on serde_json's features
        assert_eq!(keys, ["app_version", "email", "install", "log", "message", "os"], "nothing else, and never app state");
    }

    #[test]
    fn an_attached_log_is_redacted_with_the_secrets_the_app_holds() {
        let log = "13:47:40 wifi: join attempt 2 failed: could not join OsmoCam with Sup3rSecretPass\n13:47:41 saving to /Users/mic/Movies/Offload";
        let body = build(&Report { message: "it failed", email: "pat@example.com", log: Some(log) }, &ctx(&["Sup3rSecretPass"])).unwrap();
        let sent = body["log"].as_str().unwrap();
        assert!(!sent.contains("Sup3rSecretPass"), "{sent}");
        assert!(!sent.contains("/Users/mic"), "{sent}");
        assert!(sent.contains("~/Movies/Offload"));
        // The email the person typed to get a reply is sent as typed.
        assert_eq!(body["email"], "pat@example.com");
    }

    #[test]
    fn empty_too_long_or_a_bad_email_is_refused_before_anything_is_sent() {
        assert!(build(&Report { message: "   ", email: "", log: None }, &ctx(&[])).is_err());
        let long = "x".repeat(MAX_MESSAGE_CHARS + 1);
        assert!(build(&Report { message: &long, email: "", log: None }, &ctx(&[])).is_err());
        for bad in ["pat", "pat@", "@example.com", "pat@example", "pat @example.com", "pat@.com"] {
            assert!(build(&Report { message: "hi", email: bad, log: None }, &ctx(&[])).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_long_log_keeps_its_end_on_a_line_boundary() {
        let log: String = (0..5000).map(|i| format!("line {i}\n")).collect();
        let cut = tail(&log, 1000);
        assert!(cut.starts_with("[earlier lines left out]\nline "), "{}", &cut[..60]);
        assert!(cut.ends_with("line 4999\n"));
        assert!(cut.len() <= 1000 + "[earlier lines left out]\n".len());
        assert_eq!(tail("short\n", 1000), "short\n");
        // Never splits a character.
        assert!(tail(&"é".repeat(600), 101).is_char_boundary(0));
    }

    #[test]
    fn the_install_id_is_made_once_and_is_not_the_pairing_identity() {
        let dir = std::env::temp_dir().join(format!("offload-feedback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pairing-identity"), "3ab1b5bc0000000000000000000000aa").unwrap();
        let first = install_id(&dir);
        assert!(uuid::Uuid::parse_str(&first).is_ok());
        assert_eq!(install_id(&dir), first, "stable across calls");
        assert_ne!(first, std::fs::read_to_string(dir.join("pairing-identity")).unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
