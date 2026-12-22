//! Stage 3: fetch each file (resume, retry, pause, per-file stop, verify).

use super::*;
use super::store::Digests;

/// How many times a file may fail without any new bytes before it is given up.
const STALL_RETRIES: usize = 6;
/// The longest wait between two of those tries.
const STALL_WAIT_MAX: Duration = Duration::from_secs(8);

/// The waits between tries when the camera's Wi-Fi drops a file and nothing
/// new arrived: 1 s, 2 s, 4 s, then 8 s. A cut that did bring new bytes
/// resumes at once and doesn't use one up.
fn stall_waits() -> impl Iterator<Item = Duration> {
    use backon::BackoffBuilder;
    backon::ExponentialBuilder::default()
        .with_min_delay(Duration::from_secs(1))
        .with_factor(2.0)
        .with_max_delay(STALL_WAIT_MAX)
        .with_max_times(STALL_RETRIES)
        .build()
}

impl Offload {
    pub(super) fn copy(&self) -> Result<(), Stop> {
        self.set_phase("copying");
        self.inner.timing.lock().unwrap().copy_started = Some(Instant::now());
        if !self.state().files.iter().any(|f| f.status == Status::Queued) {
            self.step("copy", "done", if self.inner.env.choose { "Nothing chosen" } else { "Nothing new to copy" });
            return Ok(());
        }
        if let Some(w) = crate::camera::power::read().and_then(|b| b.warning()) {
            self.log(&w);
        }
        let _ = fs::create_dir_all(&self.inner.env.destination);
        let mut handled: Vec<usize> = Vec::new();
        loop {
            self.check()?;
            self.wait_while_paused(None)?;
            // Free plan: stop before starting another file once the month's
            // cap is reached. A copy already running is never interrupted —
            // the cap is only ever checked here, between files.
            if let Some(fc) = &self.inner.env.free_cap {
                let (at_cap, more_queued) = {
                    let st = self.state();
                    (st.copied_this_month >= fc.cap, st.files.iter().any(|f| f.status == Status::Queued))
                };
                if at_cap && more_queued {
                    self.reach_free_cap(fc.cap);
                    break;
                }
            }
            // Re-read the queue each time: files can be stopped or resumed meanwhile.
            let next = {
                let mut st = self.state();
                let next = st.files.iter().position(|f| f.status == Status::Queued);
                let remaining = st.files.iter().filter(|f| f.status == Status::Queued).count();
                if next.is_none() {
                    st.queue_closed = true;
                }
                next.map(|i| (i, remaining))
            };
            let Some((index, remaining)) = next else { break };
            if !handled.contains(&index) {
                handled.push(index);
            }
            let done_so_far = {
                let st = self.state();
                handled.iter().filter(|&&i| st.files[i].status != Status::Queued).count()
            };
            self.ensure_space(index, remaining)?;
            let name = self.state().files[index].media.name();
            self.step("copy", "active", &format!("{} of {} · {name}", done_so_far + 1, done_so_far + remaining));
            self.download(index)?;
            // Count a genuine new copy toward the month (a skip or resume is
            // not Queued and never reaches here as Done from a fresh fetch).
            if let Some(fc) = &self.inner.env.free_cap {
                if self.state().files[index].status == Status::Done {
                    let counted = crate::usage::bump(&fc.dir, crate::license::now());
                    self.state().copied_this_month = counted;
                }
            }
        }
        self.check_mirrors(&handled);
        let (copied, failed, stopped) = {
            let st = self.state();
            let count = |s: Status| handled.iter().filter(|&&i| st.files[i].status == s).count();
            (count(Status::Done), count(Status::Error), count(Status::Stopped))
        };
        let mut detail = format!("{copied} copied");
        if let Some(mirror) = &self.inner.env.mirror {
            let st = self.state();
            let missed = handled.iter().filter(|&&i| st.files[i].mirrored == Some(false)).count();
            let name = mirror.file_name().map_or_else(|| mirror.display().to_string(), |n| n.to_string_lossy().into_owned());
            if missed > 0 {
                detail.push_str(&format!(" · {missed} not copied to {name}"));
            } else if copied > 0 {
                detail.push_str(&format!(" · also on {name}"));
            }
        }
        if stopped > 0 {
            detail.push_str(&format!(" · {stopped} stopped"));
        }
        if failed > 0 {
            self.step("copy", "error", &format!("{detail} · {failed} failed (connect again to retry)"));
        } else if stopped > 0 {
            self.step("copy", "done", &detail);
        } else {
            self.step("copy", "done", &format!("{detail} to {}", self.inner.env.destination.display()));
        }
        Ok(())
    }

    /// The free monthly cap is reached: mark every still-queued file stopped
    /// (with why) and flag the job capped, so the snapshot shows the limit and
    /// the window can offer a plan. The copy's summary step is written by the
    /// normal end-of-loop code, counting these as stopped.
    fn reach_free_cap(&self, cap: u32) {
        let mut st = self.state();
        st.capped = true;
        for f in st.files.iter_mut() {
            if f.status == Status::Queued {
                f.status = Status::Stopped;
                f.error = Some(format!("Not copied — after the free month, the free plan covers {cap} clips a month"));
            }
        }
        st.queue_closed = true;
    }

    /// Block while the job is paused. With a file index, a Stop on that file ends the wait.
    pub(super) fn wait_while_paused(&self, index: Option<usize>) -> Result<bool, Stop> {
        loop {
            self.check()?;
            {
                let st = self.state();
                if let Some(i) = index {
                    if st.files[i].stop_requested {
                        return Ok(true);
                    }
                }
                if !st.paused {
                    return Ok(false);
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    pub(super) fn file_stopped(&self, index: usize) -> bool {
        self.state().files[index].stop_requested
    }

    pub(super) fn download(&self, index: usize) -> Result<(), Stop> {
        let mut media = self.state().files[index].media.clone();
        let (host, port) = self.with_source(|s| s.address()).flatten().unwrap_or_else(|| (self.inner.env.http_host.clone(), self.inner.env.http_port));
        self.with_source(|s| s.prepare(&mut media, &host, port));
        let folder = self.folder_for(&media);
        let _ = fs::create_dir_all(&folder); // created on first use, reused after
        let final_path = folder.join(safe_name(&media.name()));
        let part = part_path(&final_path);
        let loose = self.inner.env.destination.join(part.file_name().unwrap_or_default());
        if loose != part && loose.exists() && !part.exists() {
            let _ = fs::rename(&loose, &part); // a transfer started before sorting was on: resume it here
        }
        let started = Instant::now();
        {
            let mut st = self.state();
            let f = &mut st.files[index];
            f.status = Status::Copying;
            f.stop_requested = false;
            f.media.storage = media.storage;
        }
        let display_name = media.name();
        let stopped = |job: &Self, received: u64| -> Result<(), Stop> {
            let mut st = job.state();
            let f = &mut st.files[index];
            f.status = Status::Stopped;
            f.stop_requested = false;
            drop(st);
            job.log(&format!("{display_name}: stopped at {received} bytes; resume picks up from there"));
            Ok(())
        };
        let attempts = STALL_RETRIES;
        let mut stalls = 0;
        let mut waits = stall_waits();
        let log = self.logger();
        if let Some(pieces) = self.pieces_for(&media, &part) {
            let path = self.with_source(|s| s.path(&media)).unwrap_or_default();
            match self.copy_in_pieces(index, &media, &host, port, &path, &part, pieces) {
                pieces::Outcome::Done(received, digest) => return self.keep(index, &media, &part, final_path, received, digest, started),
                pieces::Outcome::Stopped => {
                    let got = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                    return stopped(self, got);
                }
                pieces::Outcome::Cancelled => return Err(Stop::Cancelled),
                pieces::Outcome::OneStream => {}
            }
        }
        while stalls < attempts {
            self.check()?;
            if self.wait_while_paused(Some(index))? || self.file_stopped(index) {
                let got = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                return stopped(self, got);
            }
            let mut offset = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
            let path = self.with_source(|s| s.path(&media)).unwrap_or_default();
            // Hash the bytes as they arrive so the file can be checked against
            // what the camera actually sent. Only a download that starts at byte 0
            // can produce a whole-file digest, so a resumed attempt leaves this
            // None and the copy is recorded without a verification claim.
            let mut whole_file_digest: Option<Digests> = None;
            let attempt = (|| -> Result<Option<u64>, String> {
                let mut resp = http::get(&host, port, &path, offset).map_err(|e| e.to_string())?;
                if resp.status == 404 && offset == 0 && self.with_source(|s| s.on_not_found(&mut media, &log)).unwrap_or(false) {
                    self.state().files[index].media.storage = media.storage;
                    return Ok(None); // try the other store
                }
                if resp.status != 200 && resp.status != 206 {
                    return Err(format!("HTTP {}", resp.status));
                }
                if offset > 0 && resp.status == 200 {
                    offset = 0; // range ignored: the body starts at byte 0, so start over
                }
                if let Some(len) = resp.content_length {
                    media.size = offset + len;
                    self.state().files[index].media.size = media.size;
                }
                let mut out = OpenOptions::new().create(true).write(true).truncate(offset == 0).open(&part).map_err(|e| e.to_string())?;
                out.set_len(offset).map_err(|e| e.to_string())?;
                out.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
                let mut received = offset;
                // offset is final here (the range-ignored fixup above may reset it).
                // BLAKE3 for the stream-vs-disk check (the re-read is the slow part),
                // SHA-256 alongside it for cloud backup, which keys uploads on it.
                let mut hasher = (self.inner.env.verify_checksum && offset == 0).then(|| (blake3::Hasher::new(), <sha2::Sha256 as sha2::Digest>::new()));
                let mut buf = vec![0u8; 256 * 1024];
                loop {
                    if self.check().is_err() {
                        return Err("cancelled".into());
                    }
                    if self.file_stopped(index) {
                        return Ok(Some(u64::MAX)); // stopped mid-file
                    }
                    if self.state().paused {
                        // Hold here; if the camera drops the idle connection, the read fails and we resume by Range.
                        match self.wait_while_paused(Some(index)) {
                            Ok(true) => return Ok(Some(u64::MAX)),
                            Ok(false) => {}
                            Err(_) => return Err("cancelled".into()),
                        }
                    }
                    let n = resp.read_chunk(&mut buf).map_err(|e| e.to_string())?;
                    if n == 0 {
                        break;
                    }
                    out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                    if let Some((b3, sha)) = hasher.as_mut() {
                        b3.update(&buf[..n]);
                        sha2::Digest::update(sha, &buf[..n]);
                    }
                    received += n as u64;
                    self.state().files[index].received = received;
                    self.tick_rate();
                }
                if media.size > 0 && received < media.size {
                    return Err(format!("connection ended at {received} of {} bytes", media.size));
                }
                if let Some((b3, sha)) = hasher.take() {
                    // Flush before reading back, then compare the stream we received
                    // with the bytes that actually reached the disk.
                    out.flush().map_err(|e| e.to_string())?;
                    drop(out);
                    let from_camera = b3.finalize().to_hex().to_string();
                    match Self::blake3_of(&part) {
                        Some(on_disk) if on_disk == from_camera => {
                            whole_file_digest = Some(Digests { sha256: format!("{:x}", sha2::Digest::finalize(sha)), blake3: on_disk });
                        }
                        Some(_) => {
                            // The saved bytes are not the bytes that arrived. Throw the
                            // file away so the retry starts clean instead of resuming
                            // on top of something we know is wrong.
                            let _ = fs::remove_file(&part);
                            return Err("what was saved does not match what the camera sent".into());
                        }
                        // Unreadable right after writing it: record nothing, claim nothing.
                        None => {}
                    }
                }
                Ok(Some(received))
            })();
            match attempt {
                Ok(None) => continue,
                Ok(Some(u64::MAX)) => {
                    let got = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                    return stopped(self, got);
                }
                Ok(Some(received)) => return self.keep(index, &media, &part, final_path, received, whole_file_digest, started),
                Err(e) if e == "cancelled" => return Err(Stop::Cancelled),
                Err(e) => {
                    let now_size = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                    if now_size > offset {
                        // The camera cut a long transfer mid-way; pick up from here at once.
                        self.log(&format!("{}: cut at {now_size} bytes ({e}); resuming", media.name()));
                    } else {
                        stalls += 1;
                        self.log(&format!("{}: attempt failed ({e}); retry {stalls} of {attempts}", media.name()));
                        self.sleep(waits.next().unwrap_or(STALL_WAIT_MAX))?;
                    }
                }
            }
        }
        let mut st = self.state();
        let f = &mut st.files[index];
        f.status = Status::Error;
        f.error = Some("The camera kept dropping this file.".into());
        Ok(())
    }

    /// A whole file has arrived in `part`: give it its name, its shoot time,
    /// its ledger entry and its second copy.
    #[allow(clippy::too_many_arguments)]
    fn keep(&self, index: usize, media: &MediaFile, part: &Path, mut final_path: PathBuf, received: u64, whole_file_digest: Option<Digests>, started: Instant) -> Result<(), Stop> {
        if final_path.exists() {
            // same name, different file: never overwrite — fail loudly if we run out of slots
            final_path = match unique(&final_path) {
                Ok(p) => p,
                Err(e) => return Err(Stop::Failed(e)),
            };
        }
        // The camera's shoot time as the file's modified time, so
        // Finder and editors sort clips by when they were filmed.
        if let Some(t) = media.shoot_time() {
            let _ = filetime::set_file_mtime(part, filetime::FileTime::from_unix_time(t, 0));
        }
        if let Err(e) = fs::rename(part, &final_path) {
            return Err(Stop::Failed(format!("Could not save {}: {e}", media.name())));
        }
        {
            let mut st = self.state();
            let f = &mut st.files[index];
            f.status = Status::Done;
            f.local = Some(final_path.to_string_lossy().into_owned());
            f.received = received;
            if f.media.size == 0 {
                f.media.size = received;
            }
        }
        let secs = started.elapsed().as_secs_f64();
        {
            let mut t = self.inner.timing.lock().unwrap();
            t.files += 1;
            t.bytes += received;
            t.file_secs += secs;
        }
        self.log(&format!(
            "copied {} ({received} bytes) in {secs:.2}s · {:.1} MB/s",
            media.name(),
            if secs > 0.0 { mb(received) / secs } else { 0.0 }
        ));
        // `whole_file_digest` is set only when the bytes received were
        // hashed end to end and matched the file on disk, so it is proof
        // rather than a label. A resumed copy cannot produce one; it is
        // recorded as copied, not as verified.
        if let Some(d) = &whole_file_digest {
            self.state().files[index].verified = true;
            self.log(&format!("verified {} blake3 {}", media.name(), &d.blake3[..16]));
        } else if self.inner.env.verify_checksum {
            self.log(&format!("{} was resumed, so it could not be checked end to end", media.name()));
        }
        self.remember(media, &final_path, received, whole_file_digest.as_ref());
        if self.inner.env.mirror.is_some() {
            let copy = self.mirror_one(&final_path);
            let mut st = self.state();
            st.files[index].mirrored = Some(copy.is_some());
            st.files[index].mirror_local = copy;
        }
        if may_remove_from_card(self.inner.env.cleanup_after_copy, whole_file_digest.as_ref().map(|d| d.blake3.as_str())) {
            self.cleanup_on_camera(media);
        } else if self.inner.env.cleanup_after_copy {
            self.log(&format!("kept {} on the camera card: the copy was not verified", media.name()));
        }
        Ok(())
    }

    pub(super) fn tick_rate(&self) {
        let now = Instant::now();
        let mut st = self.state();
        let total: u64 = st.files.iter().filter(|f| matches!(f.status, Status::Copying | Status::Done)).map(|f| f.received).sum();
        match st.rate_mark {
            None => st.rate_mark = Some((now, total)),
            Some((mark, bytes)) => {
                let secs = now.duration_since(mark).as_secs_f64();
                if secs >= 1.0 {
                    st.rate = 0.7 * st.rate + 0.3 * (total.saturating_sub(bytes) as f64 / secs);
                    st.rate_mark = Some((now, total));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_double_up_to_eight_seconds_and_stop_after_six_tries() {
        let secs: Vec<u64> = stall_waits().map(|d| d.as_secs()).collect();
        assert_eq!(secs, [1, 2, 4, 8, 8, 8]);
    }
}
