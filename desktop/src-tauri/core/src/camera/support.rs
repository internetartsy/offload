//! Which cameras Offload works with, and by which route.
//!
//! One table for the whole product: the camera list in the window, the
//! `supported_cameras` command and `docs/PLATFORMS.md` all read it, so a new
//! body is added in one place and the app and the site cannot drift apart.
//! [`models`](super::models) keeps the DJI wire details (model ids, datalink
//! ports); this module answers the product question "does my camera work".
//!
//! Three routes:
//! - [`Route::Direct`] — Bluetooth pairing, then the camera's own Wi-Fi. The
//!   engine in this folder does the whole job.
//! - [`Route::Phone`] — the body never opens its Wi-Fi to a third-party
//!   client, so the clips would come in from a phone app (not built yet).
//! - [`Route::Planned`] — a driver is being written; the body is listed so the
//!   picker can say "not yet" instead of "unknown".

use serde::Serialize;

use super::models;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Route {
    Direct,
    Planned,
}

impl Route {
    pub fn as_str(self) -> &'static str {
        match self {
            Route::Direct => "direct",
            Route::Planned => "planned",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Camera {
    pub vendor: &'static str,
    pub name: String,
    pub route: Route,
    pub verified: bool,
    pub note: Option<&'static str>,
}

pub const CLOSED_WIFI: &str = "No direct support: its Wi-Fi doesn't open to third-party apps.";
pub const NOT_YET: &str = "Not supported: nobody has copied from this camera over Wi-Fi with this method yet.";
pub const OPEN_GOPRO: &str = "Built on GoPro's published Open GoPro interface, and switched off until it has copied from a real GoPro.";
pub const CANON_CCAPI: &str = "Built on Canon's published Camera Control API, and switched off until it has copied from a real PowerShot V10. CCAPI has to be activated on the camera first.";

/// DJI bodies the scan recognises but Offload can't copy from: id, name, why.
const DJI_CLOSED: [(u16, &str, &str); 4] = [
    (0x0017, "Osmo 360", CLOSED_WIFI),
    (0x0012, "Osmo Action 3", NOT_YET),
    (0x0010, "Osmo Action 2", NOT_YET),
    (0x0006, "Osmo Action", NOT_YET),
];
/// Every body on GoPro's own Open GoPro list (gopro.github.io/OpenGoPro).
const GOPRO: [&str; 10] = [
    "HERO13 Black",
    "HERO12 Black",
    "HERO11 Black",
    "HERO11 Black Mini",
    "HERO10 Black",
    "HERO9 Black",
    "MAX 2",
    "MISSION 1 Pro",
    "MISSION 1",
    "LIT HERO",
];
const CANON: [&str; 1] = ["Canon PowerShot V10"];

pub fn catalogue() -> Vec<Camera> {
    let mut all: Vec<Camera> = models::models()
        .into_iter()
        .map(|m| Camera {
            vendor: "DJI",
            name: m.name,
            route: Route::Direct,
            verified: m.verified,
            note: None,
        })
        .collect();
    all.extend(DJI_CLOSED.iter().map(|(_, name, why)| Camera {
        vendor: "DJI",
        name: (*name).to_string(),
        route: Route::Planned,
        verified: false,
        note: Some(*why),
    }));
    all.extend(GOPRO.iter().map(|name| Camera {
        vendor: "GoPro",
        name: (*name).to_string(),
        route: Route::Planned,
        verified: false,
        note: Some(OPEN_GOPRO),
    }));
    all.extend(CANON.iter().map(|name| Camera {
        vendor: "Canon",
        name: (*name).to_string(),
        route: Route::Planned,
        verified: false,
        note: Some(CANON_CCAPI),
    }));
    all
}

pub fn dji_closed(model_id: u16) -> Option<(&'static str, &'static str)> {
    DJI_CLOSED
        .iter()
        .find(|(id, _, _)| *id == model_id)
        .map(|(_, name, why)| (*name, *why))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_covers_every_direct_body_once() {
        let all = catalogue();
        for model in models::models() {
            let found: Vec<&Camera> = all.iter().filter(|c| c.name == model.name).collect();
            assert_eq!(
                found.len(),
                1,
                "{} listed {} times",
                model.name,
                found.len()
            );
            assert_eq!(found[0].route, Route::Direct);
            assert_eq!(found[0].verified, model.verified);
        }
    }

    #[test]
    fn planned_bodies_say_why() {
        let all = catalogue();
        for cam in all.iter().filter(|c| c.route == Route::Planned) {
            assert!(cam.note.is_some(), "{} gives no reason", cam.name);
        }
        let osmo360 = all.iter().find(|c| c.name == "Osmo 360").unwrap();
        assert_eq!(
            (osmo360.route, osmo360.note),
            (Route::Planned, Some(CLOSED_WIFI))
        );
        for name in ["Osmo Action 3", "Osmo Action 2", "Osmo Action"] {
            let cam = all.iter().find(|c| c.name == name).unwrap();
            assert_eq!((cam.route, cam.note), (Route::Planned, Some(NOT_YET)), "{name}");
        }
    }
}
