//! Stage 1: pair over Bluetooth and join the camera's Wi-Fi.

use super::*;

impl Offload {
    pub(super) fn pair(&self) -> Result<Box<dyn Pairing>, Stop> {
        self.set_phase("pairing");
        self.step("pair", "active", &format!("Connecting to {}…", self.inner.camera_name));
        let job = self.clone();
        let on_event: EventFn = Arc::new(move |name: &str| {
            match name {
                "connected" => job.step("pair", "active", "Connected. Asking the camera to pair…"),
                "approve" => {
                    job.set_phase("approve");
                    job.step("pair", "active", "Tap ✓ on the camera screen to allow this computer.");
                }
                "paired" => {
                    job.set_phase("pairing");
                    job.step("pair", "active", "Paired. Waking the camera's Wi-Fi…");
                }
                "not_activated" => job.step("pair", "active", "This camera has never been activated in DJI Mimo, so it has no Wi-Fi yet."),
                _ => {}
            }
            job.log(&format!("ble: {name}"));
        });
        let mut pairing = (self.inner.env.pairing)(&self.inner.camera_id, on_event, self.logger());
        let bluetooth = pairing.over_bluetooth();
        if !bluetooth {
            if let Some(step) = self.state().steps.iter_mut().find(|s| s.key == "pair") {
                step.label = "Camera's Wi-Fi details";
            }
            self.step("pair", "active", "Using the network name and password you gave…");
        }
        pairing.start();
        let deadline = Instant::now() + self.inner.env.pair_timeout;
        let creds = loop {
            if let Err(stop) = self.check() {
                pairing.close();
                return Err(stop);
            }
            if let Some(creds) = pairing.credentials() {
                break creds;
            }
            if let Some(error) = pairing.error() {
                pairing.close();
                return Err(Stop::Failed(error));
            }
            if Instant::now() >= deadline {
                pairing.close();
                return Err(Stop::Failed("The camera did not hand over its Wi-Fi details in time.".into()));
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        self.state().wifi_ssid = Some(creds.ssid.clone());
        let done = if bluetooth { format!("Paired · network {}", creds.ssid) } else { format!("Network {}", creds.ssid) };
        self.step("pair", "done", &done);
        Ok(pairing)
    }

    pub(super) fn join_wifi(&self, creds: Option<WifiCredentials>) -> Result<(), Stop> {
        let creds = creds.ok_or_else(|| Stop::Failed("No Wi-Fi details from the camera.".into()))?;
        self.set_phase("joining");
        self.step("wifi", "active", &format!("Joining {}…", creds.ssid));
        if (self.inner.env.join)(&creds, &self.logger()) {
            self.step("wifi", "done", &format!("On {}", creds.ssid));
            return Ok(());
        }
        // Could not automate it: show the details and wait for a manual join.
        {
            let mut st = self.state();
            st.phase = "manual_join";
            st.manual_password = Some(creds.password.clone());
        }
        self.step("wifi", "active", &format!("Join “{}” from the Wi-Fi menu. The password is shown below.", creds.ssid));
        let deadline = Instant::now() + self.inner.env.manual_join_timeout;
        while Instant::now() < deadline {
            self.check()?;
            if (self.inner.env.reachable)() {
                self.state().manual_password = None;
                self.step("wifi", "done", &format!("On {}", creds.ssid));
                return Ok(());
            }
            self.sleep(Duration::from_secs(1))?;
        }
        Err(Stop::Failed(format!("This computer never reached the camera on “{}”.", creds.ssid)))
    }
}
