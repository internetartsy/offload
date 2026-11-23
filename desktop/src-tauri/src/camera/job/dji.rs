//! DJI media source: list over the UDP datalink, download from `/v2?storage=N&path=…`.

use super::*;

/// DJI: list over the UDP datalink, download from `/v2?storage=N&path=…`.
pub struct DjiSource {
    model: CameraModel,
    link: Box<dyn Fn(&CameraModel, Log) -> CameraLink + Send + Sync>,
    log: Log,
    open_link: Option<CameraLink>,
    switched: std::collections::HashSet<String>,
}

impl DjiSource {
    pub fn new(model: CameraModel, link: Box<dyn Fn(&CameraModel, Log) -> CameraLink + Send + Sync>, log: Log) -> Self {
        Self { model, link, log, open_link: None, switched: Default::default() }
    }

    fn url(media: &MediaFile, mount: u8) -> String {
        format!("/v2?storage={mount}&path={}", quote_path(&media.remote_path()))
    }
}

/// Percent-encode a camera path for a URL, keeping `/` (Python's `quote(…, safe="/")`).
pub fn quote_path(path: &str) -> String {
    path.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// How long to keep retrying the datalink handshake after joining the camera's network.
pub const HANDSHAKE_WINDOW: Duration = Duration::from_secs(45);

impl MediaSource for DjiSource {
    fn open(&mut self, check: &dyn Fn() -> Result<(), Stop>, progress: &dyn Fn(String)) -> Result<Vec<MediaFile>, Stop> {
        progress("Opening a session with the camera…".into());
        // The handshake is the real "camera is responding" signal: joining its
        // network says nothing about whether its services are up yet, so keep
        // trying (alternating the model's two datalink ports) for a while.
        let started = Instant::now();
        let mut tries = 0;
        let mut link = loop {
            let model = if tries % 2 == 0 { self.model.clone() } else { self.model.alternate() };
            tries += 1;
            if tries > 1 {
                (self.log)(&format!("datalink: retrying on udp/{} (try {tries})", model.datalink_port));
                progress(format!("Waiting for the camera to answer… (try {tries})"));
            }
            let mut link = (self.link)(&model, self.log.clone());
            if link.open() {
                break link;
            }
            link.close();
            check()?;
            if tries >= 2 && started.elapsed() >= HANDSHAKE_WINDOW {
                return Err(Stop::Failed("The camera's Wi-Fi is up but it did not answer the media session.".into()));
            }
        };
        check()?;
        progress("Switching the camera to playback…".into());
        link.enter_playback();
        check()?;
        let media = link.list_media(&|n| progress(format!("Found {n} files…")));
        link.start_keepalive(); // hold the camera's Wi-Fi up for the whole copy
        self.open_link = Some(link);
        Ok(media)
    }

    fn prepare(&mut self, media: &mut MediaFile, host: &str, port: u16) {
        if media.storage.is_some() {
            return;
        }
        for mount in [0u8, 1] {
            if matches!(http::head(host, port, &Self::url(media, mount)), Ok(200 | 206)) {
                media.storage = Some(mount);
                return;
            }
        }
        media.storage = Some(0);
    }

    fn path(&self, media: &MediaFile) -> String {
        Self::url(media, media.storage.unwrap_or(0))
    }

    fn on_not_found(&mut self, media: &mut MediaFile, log: &Log) -> bool {
        if !self.switched.insert(media.remote_path()) {
            return false;
        }
        let before = media.storage.unwrap_or(0);
        media.storage = Some(1 - before.min(1));
        log(&format!("{}: not on storage {before}; trying storage {}", media.name(), media.storage.unwrap()));
        true
    }

    fn close(&mut self) {
        if let Some(mut link) = self.open_link.take() {
            link.close();
        }
    }
}
