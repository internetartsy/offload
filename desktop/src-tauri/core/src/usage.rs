//! The free plan's monthly copy counter, kept in `<data>/usage.json` by
//! calendar month (UTC). This is deliberately **not** the save folder's copy
//! ledger (`.osmorelay-copied.json`): the ledger records what each destination
//! already holds, so a copy is never fetched twice; this counts how many clips
//! the free plan has copied this month, for the cap, and nothing else reads it.
//!
//! There is no scheduler. A new month resets the count the first time it is
//! read or recorded: a stored count from an earlier month simply reads as zero.
//! Paid plans never call these — they have no cap.

use std::path::{Path, PathBuf};

use serde_json::json;

/// How many clips a calendar month the free plan copies. Paid plans are
/// unlimited. Chosen to let a casual user offload a small shoot for free while
/// a working creator, copying cards of dozens of clips, soon wants a plan.
pub const FREE_CLIPS_PER_MONTH: u32 = 30;

fn file(dir: &Path) -> PathBuf {
    dir.join("usage.json")
}

/// `YYYY-MM` for a Unix timestamp, in UTC. The month boundary is the reset
/// point; UTC (not the machine's local zone) keeps it identical everywhere and
/// makes the reset test deterministic.
pub fn month_key(now: i64) -> String {
    let (y, m, _) = civil_from_days(now.div_euclid(86_400));
    format!("{y:04}-{m:02}")
}

/// Copies recorded in the current month. A stored count from an earlier month
/// reads as zero — that is the monthly reset, with no scheduler.
pub fn count(dir: &Path, now: i64) -> u32 {
    let Ok(bytes) = std::fs::read(file(dir)) else { return 0 };
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    if v["month"].as_str() == Some(month_key(now).as_str()) {
        v["copied"].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32
    } else {
        0
    }
}

/// Record one more copy this month and return the new count. When the stored
/// month has rolled over, the count starts again from one.
pub fn bump(dir: &Path, now: i64) -> u32 {
    let next = count(dir, now).saturating_add(1);
    let bytes = serde_json::to_vec_pretty(&json!({ "month": month_key(now), "copied": next })).unwrap_or_default();
    let _ = crate::cloud::config::write_atomically(&file(dir), &bytes);
    next
}

/// Clips still free this month against `cap` (0 once the cap is reached).
pub fn remaining(dir: &Path, cap: u32, now: i64) -> u32 {
    cap.saturating_sub(count(dir, now))
}

/// Civil (year, month, day) from days since 1970-01-01 (Howard Hinnant's
/// `civil_from_days`). Only the year and month are used here.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(iso: &str) -> i64 {
        crate::license::unix_seconds(iso).unwrap()
    }

    #[test]
    fn month_key_is_utc_year_and_month() {
        assert_eq!(month_key(0), "1970-01");
        assert_eq!(month_key(secs("2026-12-08T09:00:00Z")), "2026-12");
        assert_eq!(month_key(secs("2026-01-01T00:00:00Z")), "2026-01");
        // A leap day and the last second of a month both stay in their month.
        assert_eq!(month_key(secs("2028-02-29T23:59:59Z")), "2028-02");
        assert_eq!(month_key(secs("2026-12-31T23:59:59Z")), "2026-12");
    }

    #[test]
    fn counts_within_a_month_and_resets_when_it_rolls_over() {
        let dir = std::env::temp_dir().join(format!("offload-usage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dec = secs("2026-12-08T10:00:00Z");
        assert_eq!(count(&dir, dec), 0, "nothing recorded yet");
        assert_eq!(bump(&dir, dec), 1);
        assert_eq!(bump(&dir, dec), 2);
        // Later the same month: the count stands and keeps climbing.
        let dec_late = secs("2026-12-30T22:00:00Z");
        assert_eq!(count(&dir, dec_late), 2);
        assert_eq!(remaining(&dir, 30, dec_late), 28);
        assert_eq!(bump(&dir, dec_late), 3);
        // A new month: the stored December count reads as zero, and the next
        // copy starts January at one.
        let jan = secs("2027-01-01T00:00:00Z");
        assert_eq!(count(&dir, jan), 0, "the month rolled over");
        assert_eq!(remaining(&dir, 30, jan), 30);
        assert_eq!(bump(&dir, jan), 1);
        // December is gone now that January was written.
        assert_eq!(count(&dir, dec), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
