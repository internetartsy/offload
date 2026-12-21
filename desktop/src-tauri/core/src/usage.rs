//! The free plan's local counters, kept in `<data>/usage.json`: when the
//! one-month free trial started, and how many clips the free plan has copied
//! this calendar month (UTC). Everything here is counted on this machine, with
//! no network: the trial, the monthly limit after it, and the clock guard all
//! work offline.
//!
//! This is deliberately **not** the save folder's copy ledger
//! (`.osmorelay-copied.json`): the ledger records what each destination
//! already holds, so a copy is never fetched twice; this counts what the free
//! plan has used, and nothing else reads it.
//!
//! The plan, in order: the first [`TRIAL_DAYS`] days after the first offload
//! copy without limit; after that, an install without a running paid licence
//! copies up to [`FREE_CLIPS_PER_MONTH`] clips a calendar month. Paid plans
//! never call these: they have no limit.
//!
//! There is no scheduler. A new month resets the count the first time it is
//! read or recorded: a stored count from an earlier month reads as zero.
//!
//! Clock guard: the file also keeps the latest time this install has seen
//! (`last_seen`), and every check here uses whichever is later, that or the
//! machine's clock. Setting the clock back therefore neither restarts the
//! trial's days nor gives back this month's clips.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// How many clips a calendar month the free plan copies once the trial is
/// over. Paid plans are unlimited.
pub const FREE_CLIPS_PER_MONTH: u32 = 30;

/// How long the free trial lasts, in days, from the first offload. During it
/// copying has no limit.
pub const TRIAL_DAYS: i64 = 30;

const DAY: i64 = 86_400;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Usage {
    /// `YYYY-MM` that `copied` belongs to.
    #[serde(default)]
    month: Option<String>,
    #[serde(default)]
    copied: u32,
    /// Unix seconds when the free trial began (the first offload).
    #[serde(default)]
    trial_started: Option<i64>,
    /// The latest Unix time this install has recorded (the clock guard).
    #[serde(default)]
    last_seen: Option<i64>,
}

fn file(dir: &Path) -> PathBuf {
    dir.join("usage.json")
}

fn load(dir: &Path) -> Usage {
    std::fs::read(file(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save(dir: &Path, u: &Usage) {
    if let Ok(bytes) = serde_json::to_vec_pretty(u) {
        let _ = crate::cloud::config::write_atomically(&file(dir), &bytes);
    }
}

fn guarded(u: &Usage, now: i64) -> i64 {
    u.last_seen.map_or(now, |seen| seen.max(now))
}

/// The time the free-plan checks use: the machine's clock, or the latest time
/// this install has already recorded if the clock now reads earlier.
pub fn clock(dir: &Path, now: i64) -> i64 {
    guarded(&load(dir), now)
}

/// `YYYY-MM` for a Unix timestamp, in UTC. The month boundary is the reset
/// point; UTC (not the machine's local zone) keeps it identical everywhere and
/// makes the reset test deterministic.
pub fn month_key(now: i64) -> String {
    let (y, m, _) = civil_from_days(now.div_euclid(DAY));
    format!("{y:04}-{m:02}")
}

fn count_in(u: &Usage, t: i64) -> u32 {
    if u.month.as_deref() == Some(month_key(t).as_str()) {
        u.copied
    } else {
        0
    }
}

/// Copies recorded in the current month. A stored count from an earlier month
/// reads as zero — that is the monthly reset, with no scheduler.
pub fn count(dir: &Path, now: i64) -> u32 {
    let u = load(dir);
    count_in(&u, guarded(&u, now))
}

/// Record one more copy this month and return the new count. When the stored
/// month has rolled over, the count starts again from one.
pub fn bump(dir: &Path, now: i64) -> u32 {
    let mut u = load(dir);
    let t = guarded(&u, now);
    let next = count_in(&u, t).saturating_add(1);
    u.month = Some(month_key(t));
    u.copied = next;
    u.last_seen = Some(t);
    save(dir, &u);
    next
}

/// Clips still free this month against `cap` (0 once the cap is reached).
pub fn remaining(dir: &Path, cap: u32, now: i64) -> u32 {
    cap.saturating_sub(count(dir, now))
}

/// Where the free trial stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trial {
    /// When it began; `None` until the first offload.
    pub started_at: Option<i64>,
    /// When it ends (or would end, counted from now, if it hasn't begun).
    pub ends_at: i64,
    /// Copying has no limit right now: not yet begun, or still running.
    pub active: bool,
    /// Whole days left, rounded up (0 once over).
    pub days_left: u32,
}

fn trial_of(u: &Usage, now: i64) -> Trial {
    let t = guarded(u, now);
    let ends_at = u.trial_started.unwrap_or(t) + TRIAL_DAYS * DAY;
    let left = (ends_at - t).max(0);
    Trial {
        started_at: u.trial_started,
        ends_at,
        active: t < ends_at,
        days_left: ((left + DAY - 1) / DAY).min(u32::MAX as i64) as u32,
    }
}

/// The free trial as it stands, without starting it.
pub fn trial(dir: &Path, now: i64) -> Trial {
    trial_of(&load(dir), now)
}

/// Called at every offload on an unpaid install: starts the trial the first
/// time, records the time for the clock guard, and says where the trial
/// stands. Writes nothing else.
pub fn begin_trial(dir: &Path, now: i64) -> Trial {
    let mut u = load(dir);
    let t = guarded(&u, now);
    u.trial_started.get_or_insert(t);
    u.last_seen = Some(t);
    save(dir, &u);
    trial_of(&u, t)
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

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("offload-usage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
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
        let dir = temp("month");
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
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_trial_starts_at_the_first_offload_and_lasts_thirty_days() {
        let dir = temp("trial");
        let day0 = secs("2026-12-21T10:00:00Z");
        // Before any offload: not begun, nothing written, full length ahead.
        let before = trial(&dir, day0);
        assert_eq!(before.started_at, None);
        assert!(before.active);
        assert_eq!(before.days_left, 30);
        assert!(!dir.join("usage.json").exists());

        let first = begin_trial(&dir, day0);
        assert_eq!(first.started_at, Some(day0));
        assert_eq!(first.ends_at, day0 + 30 * DAY);
        assert!(first.active);
        // A later offload doesn't restart it.
        let day10 = day0 + 10 * DAY;
        let later = begin_trial(&dir, day10);
        assert_eq!(later.started_at, Some(day0));
        assert_eq!(later.days_left, 20);
        // The last second is still inside; the first second after is not.
        assert!(trial(&dir, day0 + 30 * DAY - 1).active);
        let over = trial(&dir, day0 + 30 * DAY);
        assert!(!over.active);
        assert_eq!(over.days_left, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn setting_the_clock_back_gives_back_neither_trial_days_nor_clips() {
        let dir = temp("clock");
        let day0 = secs("2026-12-21T10:00:00Z");
        begin_trial(&dir, day0);
        // The trial ends; this install records a time after it.
        let after = day0 + 31 * DAY;
        assert!(!begin_trial(&dir, after).active);
        assert_eq!(bump(&dir, after), 1);
        // The clock is then set back to inside the trial, and to last month.
        let back = day0 + DAY;
        assert!(!trial(&dir, back).active, "the trial stays over");
        assert_eq!(count(&dir, back), 1, "this month's count stays");
        assert_eq!(clock(&dir, back), after);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_counter_file_from_the_earlier_format_still_reads() {
        let dir = temp("legacy");
        std::fs::write(dir.join("usage.json"), br#"{"month":"2026-12","copied":7}"#).unwrap();
        let dec = secs("2026-12-09T10:00:00Z");
        assert_eq!(count(&dir, dec), 7);
        assert_eq!(trial(&dir, dec).started_at, None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
