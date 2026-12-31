//! The free plan, end to end against the stand-in camera: a first month with
//! no limit, then a monthly copy cap. The counting, trial and reset logic is
//! unit-tested in `usage.rs`, and the paid vs free entitlement in
//! `license.rs`; here both are driven through the real transfer job, which
//! must stop before the next file and leave the rest stopped rather than
//! half-written. Nothing here touches the network.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use offload_core::camera::job::{Environment, FreeCap, Offload};
use offload_core::camera::models::model_by_id;
use offload_core::{license, usage};
use serde_json::Value;

#[path = "support/simulator.rs"]
mod simulator;
use simulator::{demo_environment, FakeCamera};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("offload-plan-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn env_capped(cam: &Arc<FakeCamera>, dest: &Path, data_dir: &Path, cap: u32) -> Environment {
    let mut e = demo_environment(cam, dest.to_path_buf(), false, false, Duration::from_millis(50));
    e.free_cap = Some(FreeCap { cap, dir: data_dir.to_path_buf() });
    e
}

fn run(env: Environment) -> Value {
    let job = Offload::new("demo", "Demo camera", model_by_id(0x0022).unwrap(), env);
    job.start();
    job.join();
    job.snapshot()
}

fn mp4s(dir: &Path) -> usize {
    fn walk(dir: &Path, out: &mut usize) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "MP4") {
                    *out += 1;
                }
            }
        }
    }
    let mut n = 0;
    walk(dir, &mut n);
    n
}

/// The stand-in camera serves 45 clips. With a free cap of 5 the job copies 5
/// and stops the other 40 before fetching them — no half-written file — and
/// the snapshot reports the limit as reached.
#[test]
fn the_free_plan_stops_at_the_monthly_cap() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("cap-dest");
    let data = temp("cap-data");
    let snap = run(env_capped(&cam, &dest, &data, 5));

    assert_eq!(snap["totals"]["copied"], 5, "only the free allowance is copied");
    assert_eq!(snap["totals"]["stopped"], 40, "the rest are stopped, not fetched");
    assert_eq!(mp4s(&dest), 5, "five clips on disk");
    assert!(!dest.join(".part").exists());
    // The month's count is persisted outside the save folder's ledger.
    assert_eq!(usage::count(&data, license::now()), 5);

    let limit = &snap["limit"];
    assert_eq!(limit["cap"], 5);
    assert_eq!(limit["used"], 5);
    assert_eq!(limit["remaining"], 0);
    assert_eq!(limit["reached"], true);
}

/// Opening the app already at the cap (from earlier in the month) stops the
/// copy before any file — nothing is blocked mid-flight because nothing starts.
#[test]
fn already_at_the_cap_copies_nothing_this_session() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("atcap-dest");
    let data = temp("atcap-data");
    // Pretend five copies were already made this month.
    for _ in 0..5 {
        usage::bump(&data, license::now());
    }
    let snap = run(env_capped(&cam, &dest, &data, 5));

    assert_eq!(snap["totals"]["copied"], 0);
    assert_eq!(mp4s(&dest), 0);
    assert_eq!(snap["limit"]["reached"], true);
    assert_eq!(snap["limit"]["remaining"], 0);
    // The count is unchanged: nothing new was copied.
    assert_eq!(usage::count(&data, license::now()), 5);
}

/// A paid (or development) install has no cap: every clip copies and the
/// snapshot carries no limit for the meter to show.
#[test]
fn an_unlimited_plan_copies_everything_and_shows_no_limit() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("unlimited-dest");
    let env = demo_environment(&cam, dest.clone(), false, false, Duration::from_millis(50));
    assert!(env.free_cap.is_none(), "no cap on a paid/dev install");
    let snap = run(env);

    assert_eq!(snap["totals"]["copied"], 45);
    assert_eq!(snap["totals"]["stopped"], 0);
    assert_eq!(snap["limit"], Value::Null);
}

const DAY: i64 = 86_400;

fn env_for_offload(cam: &Arc<FakeCamera>, dest: &Path, data_dir: &Path, paid: bool, now: i64) -> Environment {
    let mut e = demo_environment(cam, dest.to_path_buf(), false, false, Duration::from_millis(50));
    e.free_cap = FreeCap::for_offload(paid, data_dir, now);
    e
}

/// A new, unpaid install: the first offload starts the free month, and during
/// it every clip copies, with no limit shown and nothing counted.
#[test]
fn the_free_month_copies_everything() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("trial-dest");
    let data = temp("trial-data");
    let now = license::now();
    let snap = run(env_for_offload(&cam, &dest, &data, false, now));

    assert_eq!(snap["totals"]["copied"], 45, "no limit in the free month");
    assert_eq!(snap["limit"], Value::Null);
    assert_eq!(usage::count(&data, now), 0, "trial copies don't use up the monthly allowance");
    let trial = usage::trial(&data, now);
    assert_eq!(trial.started_at, Some(now), "the first offload started the trial");
    assert!(trial.active);
}

/// After the free month an unpaid install is held to the monthly cap.
#[test]
fn after_the_free_month_the_monthly_cap_applies() {
    let cam = FakeCamera::start(40_000, None).unwrap();
    let dest = temp("after-dest");
    let data = temp("after-data");
    let now = license::now();
    usage::begin_trial(&data, now - (usage::TRIAL_DAYS + 1) * DAY);
    let env = env_for_offload(&cam, &dest, &data, false, now);
    assert_eq!(env.free_cap.as_ref().map(|c| c.cap), Some(usage::FREE_CLIPS_PER_MONTH));
    let snap = run(env);

    assert_eq!(snap["totals"]["copied"], usage::FREE_CLIPS_PER_MONTH as u64);
    assert_eq!(snap["totals"]["stopped"], 45 - usage::FREE_CLIPS_PER_MONTH as u64);
    assert_eq!(snap["limit"]["reached"], true);
}

/// A paid install never starts or uses the trial and has no cap.
#[test]
fn a_paid_install_skips_the_trial_and_the_cap() {
    let data = temp("paid-data");
    let now = license::now();
    usage::begin_trial(&data, now - 90 * DAY);
    assert!(FreeCap::for_offload(true, &data, now).is_none());
    assert!(FreeCap::for_offload(false, &data, now).is_some(), "the same install unpaid is capped");
}
