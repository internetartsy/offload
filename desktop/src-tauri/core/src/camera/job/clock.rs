//! Local wall-clock time for log lines, without a date library.

use super::*;

/// `HH:MM:SS` in local time, without pulling in a date library.
pub(super) fn chrono_like_now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let offset = local_offset_secs();
    let t = (secs as i64 + offset).rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", t / 3600, (t / 60) % 60, t % 60)
}

#[cfg(unix)]
pub(super) fn local_offset_secs() -> i64 {
    // SAFETY: localtime_r only reads `now` and writes the tm we own.
    unsafe {
        let now = libc_time();
        let mut tm: Tm = std::mem::zeroed();
        localtime_r(&now, &mut tm);
        tm.tm_gmtoff
    }
}

#[cfg(not(unix))]
pub(super) fn local_offset_secs() -> i64 {
    0
}

#[cfg(unix)]
#[repr(C)]
struct Tm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
    tm_gmtoff: i64,
    tm_zone: *const i8,
}

#[cfg(unix)]
extern "C" {
    fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
    fn time(t: *mut i64) -> i64;
}

#[cfg(unix)]
unsafe fn libc_time() -> i64 {
    time(std::ptr::null_mut())
}

