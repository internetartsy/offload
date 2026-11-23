//! Stage 2: read the card, let the person choose, skip what is already
//! saved, and make sure it fits on the disk.

use super::*;

impl Offload {
    pub(super) fn list(&self) -> Result<(), Stop> {
        self.set_phase("listing");
        self.step("list", "active", "Connecting to the camera's files…");
        let mut source = (self.inner.env.source)(&self.inner.model, self.logger());
        let job = self.clone();
        let media = source.open(&|| self.check(), &move |detail| job.step("list", "active", &detail));
        SOURCES.lock().unwrap().insert(Arc::as_ptr(&self.inner) as usize, source);
        let media = media?;
        let count = media.len();
        {
            let mut st = self.inner.state.lock().unwrap();
            st.files = media
                .into_iter()
                .map(|media| FileState { media, status: Status::Queued, received: 0, local: None, error: None, stop_requested: false, verified: false, mirrored: None })
                .collect();
        }
        self.mark_existing();
        let fresh = self.inner.state.lock().unwrap().files.iter().filter(|f| f.status != Status::Skipped).count();
        self.step("list", "done", &format!("{count} files on the card · {fresh} new"));
        Ok(())
    }

    pub(super) fn wait_for_choice(&self) -> Result<(), Stop> {
        if !self.inner.state.lock().unwrap().files.iter().any(|f| f.status == Status::Queued) {
            return Ok(()); // nothing new: no question to ask
        }
        self.set_phase("choosing");
        self.step("copy", "active", "Choose the files to download");
        self.log("waiting for the file choice");
        while !self.inner.state.lock().unwrap().chosen {
            self.sleep(Duration::from_millis(200))?;
        }
        self.check()
    }

    pub(super) fn mark_existing(&self) {
        let ledger = self.read_ledger();
        let jobs: Vec<(usize, MediaFile)> = {
            let st = self.inner.state.lock().unwrap();
            st.files.iter().enumerate().map(|(i, f)| (i, f.media.clone())).collect()
        };
        let mut updates = Vec::new();
        for (i, media) in jobs {
            let entry = ledger.get(&self.ledger_key(&media));
            let mut local = match entry.and_then(|e| e["local"].as_str()) {
                Some(p) => PathBuf::from(p),
                None => self.folder_for(&media).join(safe_name(&media.name())),
            };
            if let (Some(e), false) = (entry, local.exists()) {
                // The folder was moved (or the files were): look for it here by name, sorted or not.
                let name = Path::new(e["local"].as_str().unwrap_or("")).file_name().map(|n| n.to_os_string()).unwrap_or_default();
                let candidates = [self.folder_for(&media).join(&name), self.inner.env.destination.join(&name)];
                local = candidates.iter().find(|c| c.exists()).cloned().unwrap_or_else(|| candidates[0].clone());
            }
            let size = entry.and_then(|e| e["bytes"].as_u64()).unwrap_or(media.size);
            if size > 0 && fs::metadata(&local).map(|m| m.len() == size).unwrap_or(false) {
                updates.push((i, size, local));
            }
        }
        let mut st = self.inner.state.lock().unwrap();
        for (i, size, local) in updates {
            let f = &mut st.files[i];
            f.status = Status::Skipped;
            f.received = size;
            f.media.size = size;
            f.local = Some(local.to_string_lossy().into_owned());
        }
    }

    /// Stop cleanly before a file that would fill the disk. Files already
    /// copied stay, and the ledger means the next connect carries on from here.
    pub(super) fn ensure_space(&self, index: usize, remaining: usize) -> Result<(), Stop> {
        let media = self.inner.state.lock().unwrap().files[index].media.clone();
        let free = (self.inner.env.free_space)(&self.inner.env.destination);
        let part = part_path(&self.folder_for(&media).join(safe_name(&media.name())));
        let already = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let needed = media.size.saturating_sub(already) + self.inner.env.reserve_bytes;
        if free < needed {
            let gib = (1u64 << 30) as f64;
            return Err(Stop::Failed(format!(
                "Not enough disk space: {} needs {:.1} GB and {:.1} GB is free (keeping {:.0} GB spare). {remaining} file(s) left on the camera; free some space and connect again.",
                media.name(),
                media.size as f64 / gib,
                free as f64 / gib,
                self.inner.env.reserve_bytes as f64 / gib
            )));
        }
        Ok(())
    }
}
