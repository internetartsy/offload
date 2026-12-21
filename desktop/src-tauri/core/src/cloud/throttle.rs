//! An optional cap on cloud upload speed, so a long backup doesn't take the
//! whole home connection. The cap is one setting for every destination, kept
//! in `cloud-upload-limit.json` beside the destinations; no file means no cap.
//!
//! The cap wraps any [`CloudTarget`]: after each chunk is sent, the upload
//! waits until a token bucket (governor) has room for that many bytes. The
//! bucket holds one second of traffic, so the speed stays near the cap and
//! Stop still answers within a quarter of a second.

use std::cell::Cell;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::time::Duration;

use governor::clock::{Clock, DefaultClock};
use governor::{DefaultDirectRateLimiter, Quota, RateLimiter};
use serde::{Deserialize, Serialize};

use super::target::CloudTarget;

/// One token is this many bytes, so a second of a fast line fits in a u32.
const TOKEN: u64 = 1024;
/// The longest single wait, so Stop and Pause are heard quickly.
const LONGEST_NAP: Duration = Duration::from_millis(250);

/// The saved cap, in megabits per second (what an internet plan is sold in).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadLimit {
    pub mbit_per_second: Option<u32>,
}

impl UploadLimit {
    fn file(data_dir: &Path) -> PathBuf {
        data_dir.join("cloud-upload-limit.json")
    }

    pub fn load(data_dir: &Path) -> Self {
        std::fs::read(Self::file(data_dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// `None` or 0 removes the cap.
    pub fn save(data_dir: &Path, mbit_per_second: Option<u32>) -> Result<Self, String> {
        let limit = Self { mbit_per_second: mbit_per_second.filter(|m| *m > 0) };
        if limit.mbit_per_second.is_some_and(|m| m > 10_000) {
            return Err("Enter a cap of 10,000 Mbit/s or less.".into());
        }
        super::config::write_atomically(&Self::file(data_dir), &serde_json::to_vec_pretty(&limit).map_err(|e| e.to_string())?)?;
        Ok(limit)
    }

    /// Bytes per second, or `None` with no cap.
    pub fn bytes_per_second(&self) -> Option<u64> {
        self.mbit_per_second.map(|m| u64::from(m) * 125_000)
    }
}

/// A target that keeps its uploads under a byte rate.
pub struct Throttled {
    inner: Box<dyn CloudTarget>,
    limiter: DefaultDirectRateLimiter,
    burst: u32,
}

impl Throttled {
    pub fn new(inner: Box<dyn CloudTarget>, bytes_per_second: u64) -> Self {
        let per_second = ((bytes_per_second / TOKEN).max(1)).min(u64::from(u32::MAX)) as u32;
        let rate = NonZeroU32::new(per_second).unwrap_or(NonZeroU32::MIN);
        Self { inner, limiter: RateLimiter::direct(Quota::per_second(rate)), burst: rate.get() }
    }

    /// Wrap `inner` when a cap is saved, else hand it back unchanged.
    pub fn when_capped(inner: Box<dyn CloudTarget>, limit: UploadLimit) -> Box<dyn CloudTarget> {
        match limit.bytes_per_second() {
            Some(rate) => Box::new(Self::new(inner, rate)),
            None => inner,
        }
    }

    /// Wait until `bytes` more may go. Returns early when `stop` turns true.
    fn wait_for(&self, bytes: u64, stop: &dyn Fn() -> bool) {
        let clock = DefaultClock::default();
        let mut tokens = bytes.div_ceil(TOKEN);
        while tokens > 0 {
            let take = tokens.min(u64::from(self.burst)) as u32;
            let Some(n) = NonZeroU32::new(take) else { return };
            loop {
                match self.limiter.check_n(n) {
                    Ok(Ok(())) => break,
                    Ok(Err(not_until)) => {
                        if stop() {
                            return;
                        }
                        std::thread::sleep(not_until.wait_time_from(clock.now()).min(LONGEST_NAP));
                    }
                    Err(_) => return, // can't happen: `take` never exceeds the burst
                }
            }
            tokens -= u64::from(take);
        }
    }
}

impl CloudTarget for Throttled {
    fn remote_size(&self, remote: &str) -> Result<Option<u64>, String> {
        self.inner.remote_size(remote)
    }

    fn upload(&self, local: &Path, remote: &str, sent: &dyn Fn(u64), stop: &dyn Fn() -> bool) -> Result<u64, String> {
        let last = Cell::new(0u64);
        let paced = |total: u64| {
            self.wait_for(total.saturating_sub(last.get()), stop);
            last.set(total);
            sent(total);
        };
        self.inner.upload(local, remote, &paced, stop)
    }

    fn check(&self) -> Result<(), String> {
        self.inner.check()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::target::OpendalTarget;
    use std::time::Instant;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("offload-throttle-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn no_file_means_no_cap_and_zero_clears_it() {
        let dir = temp("setting");
        assert_eq!(UploadLimit::load(&dir), UploadLimit::default());
        assert_eq!(UploadLimit::save(&dir, Some(20)).unwrap().bytes_per_second(), Some(2_500_000));
        assert_eq!(UploadLimit::load(&dir).mbit_per_second, Some(20));
        assert_eq!(UploadLimit::save(&dir, Some(0)).unwrap(), UploadLimit::default());
        assert_eq!(UploadLimit::load(&dir).bytes_per_second(), None);
        assert!(UploadLimit::save(&dir, Some(20_000)).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_capped_upload_takes_as_long_as_the_cap_says() {
        let dir = temp("pace");
        let local = dir.join("clip.mp4");
        std::fs::write(&local, vec![1u8; 512 * 1024]).unwrap();
        // 256 KB/s: the first second's worth goes at once, the rest waits ~1 s.
        let target = Throttled::new(Box::new(OpendalTarget::memory()), 256 * 1024);
        let started = Instant::now();
        let sent = target.upload(&local, "clip.mp4", &|_| {}, &|| false).unwrap();
        assert_eq!(sent, 512 * 1024);
        assert!(started.elapsed() >= Duration::from_millis(800), "{:?}", started.elapsed());
        assert_eq!(target.remote_size("clip.mp4").unwrap(), Some(sent));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn stop_is_heard_while_waiting_for_the_cap() {
        let dir = temp("stop");
        let local = dir.join("clip.mp4");
        std::fs::write(&local, vec![1u8; 4 * 1024 * 1024]).unwrap();
        // 64 KB/s would take a minute; Stop must end it in well under a second.
        let target = Throttled::new(Box::new(OpendalTarget::memory()), 64 * 1024);
        let started = Instant::now();
        let asked = Instant::now() + Duration::from_millis(300);
        let _ = target.upload(&local, "clip.mp4", &|_| {}, &|| Instant::now() > asked);
        assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn without_a_cap_the_target_is_handed_back_as_it_was() {
        let dir = temp("none");
        let local = dir.join("clip.mp4");
        std::fs::write(&local, vec![1u8; 2 * 1024 * 1024]).unwrap();
        let target = Throttled::when_capped(Box::new(OpendalTarget::memory()), UploadLimit::default());
        let started = Instant::now();
        target.upload(&local, "clip.mp4", &|_| {}, &|| false).unwrap();
        assert!(started.elapsed() < Duration::from_millis(500), "{:?}", started.elapsed());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    struct Unreachable;

    impl CloudTarget for Unreachable {
        fn remote_size(&self, _: &str) -> Result<Option<u64>, String> {
            Err("server not found".into())
        }
        fn upload(&self, _: &Path, _: &str, _: &dyn Fn(u64), _: &dyn Fn() -> bool) -> Result<u64, String> {
            Err("server not found".into())
        }
        fn check(&self) -> Result<(), String> {
            Err("server not found".into())
        }
    }

    #[test]
    fn a_capped_target_still_reports_a_server_it_cannot_reach() {
        let target = Throttled::new(Box::new(Unreachable), 256 * 1024);
        assert_eq!(target.check(), Err("server not found".into()));
        assert_eq!(target.remote_size("clip.mp4"), Err("server not found".into()));
    }
}
