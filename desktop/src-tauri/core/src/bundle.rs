//! A support bundle: one `.zip` the person saves and attaches to a report
//! themselves. It holds the last connection log, passed through
//! [`crate::redact::redact`] first, and a short `about.json` (app version and
//! system). Nothing is sent anywhere: the person picks where it is saved,
//! and can open it to see exactly what is inside before sharing it.
//!
//! Never put the app's state (`snapshot()`) in here: it carries the camera's
//! Wi-Fi password outright.

use std::io::Write;
use std::path::Path;

use serde_json::Value;
use zip::write::SimpleFileOptions;

/// The most log the bundle keeps: the end of the file, where the failure is.
pub const LOG_TAIL_BYTES: usize = 512 * 1024;

/// Write the bundle to `out`, which must end in `.zip`. `log` is the raw log
/// text (redacted here, not by the caller), `about` the app and system facts.
pub fn write(out: &Path, log: &str, about: &Value, home: Option<&str>, secrets: &[&str]) -> Result<(), String> {
    if !out.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        return Err("The support bundle has to be saved as a .zip file.".into());
    }
    let tail = tail(log, LOG_TAIL_BYTES);
    let clean = crate::redact::redact(tail, home, secrets);
    let about = serde_json::to_string_pretty(about).map_err(|e| e.to_string())?;
    let about = crate::redact::redact(&about, home, secrets);

    let file = std::fs::File::create(out).map_err(|e| format!("Could not save {}: {e}", out.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut put = |name: &str, body: &str| -> Result<(), String> {
        zip.start_file(name, opts).map_err(|e| e.to_string())?;
        zip.write_all(body.as_bytes()).map_err(|e| e.to_string())
    };
    put("about.json", &about)?;
    put("connection-log.txt", if clean.is_empty() { "(no connection log yet)\n" } else { &clean })?;
    zip.finish().map_err(|e| format!("Could not finish {}: {e}", out.display()))?;
    Ok(())
}

/// The last `max` bytes of `text`, starting on a line boundary.
fn tail(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut start = text.len() - max;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    match text[start..].find('\n') {
        Some(i) => &text[start + i + 1..],
        None => &text[start..],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn read_entry(path: &Path, name: &str) -> String {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
        let mut s = String::new();
        archive.by_name(name).unwrap().read_to_string(&mut s).unwrap();
        s
    }

    #[test]
    fn the_log_in_the_bundle_is_redacted() {
        let dir = std::env::temp_dir().join(format!("offload-bundle-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("support.zip");
        let log = "joined OsmoAction-1234 with password hunter2pass\nsaved to /home/ana/Movies/Offload\nlicence OFFL-AB12-CD34-EF56\n";
        write(&out, log, &serde_json::json!({"version": "2.0.1"}), Some("/home/ana"), &["hunter2pass"]).unwrap();
        let text = read_entry(&out, "connection-log.txt");
        assert!(!text.contains("hunter2pass"), "{text}");
        assert!(!text.contains("/home/ana"), "{text}");
        assert!(!text.contains("AB12"), "{text}");
        assert!(text.contains("OsmoAction-1234"), "the camera's name is kept for support: {text}");
        assert!(read_entry(&out, "about.json").contains("2.0.1"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_a_zip_name_is_accepted() {
        let out = std::env::temp_dir().join("offload-bundle-wrong.txt");
        assert!(write(&out, "", &Value::Null, None, &[]).is_err());
        assert!(!out.exists());
    }

    #[test]
    fn a_long_log_keeps_its_end_from_a_line_start() {
        let log = format!("{}\nlast line\n", "x".repeat(100));
        assert_eq!(tail(&log, 15), "last line\n");
        assert_eq!(tail("short", 15), "short");
    }
}
