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
//!   client, so the clips come in from the phone (`phone/`).
//! - [`Route::Planned`] — a driver is being written; the body is listed so the
//!   picker can say "not yet" instead of "unknown".

use serde::Serialize;

use super::models;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Route {
    Direct,
    Phone,
    Planned,
}

impl Route {
    pub fn as_str(self) -> &'static str {
        match self {
            Route::Direct => "direct",
            Route::Phone => "phone",
            Route::Planned => "planned",
        }
    }
}

/// One camera body, as the person shopping for one would ask about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Camera {
    pub vendor: &'static str,
    pub name: String,
    pub route: Route,
    /// Offload has copied from this body on real hardware.
    pub verified: bool,
    /// Why it takes this route, when that needs saying.
    pub note: Option<&'static str>,
}

/// Why a camera that pairs still can't be read straight from.
pub const CLOSED_WIFI: &str = "Its Wi-Fi access point doesn't open to other apps, so clips come in from your phone.";
/// Insta360's Wi-Fi interface is only published through its Camera SDK, which
/// has to be applied for; until that is approved the phone route is the one
/// that works today. See `docs/PLATFORMS.md`.
pub const INSTA360_SDK: &str = "Insta360 publishes its camera interface only through an approved SDK, so clips come in from your phone.";
pub const OPEN_GOPRO: &str = "A driver on GoPro's published Open GoPro interface is being written.";

/// DJI bodies that pair but keep their access point to themselves, by classic
/// model id. The Osmo 360 is the one seen so far: pairing succeeds and the
/// credentials arrive, but the network never comes up for a third-party client.
const DJI_CLOSED: [(u16, &str); 1] = [(0x0017, "Osmo 360")];

/// Insta360 bodies, matched on the advertised name: no manufacturer-data
/// capture exists for them yet, so the name is all there is to go on. The key
/// is the name with spaces removed and lowercased.
const INSTA360: [(&str, &str); 6] = [
    ("insta360x5", "Insta360 X5"),
    ("insta360x4", "Insta360 X4"),
    ("insta360x3", "Insta360 X3"),
    ("insta360acepro2", "Insta360 Ace Pro 2"),
    ("insta360acepro", "Insta360 Ace Pro"),
    ("insta360onex2", "Insta360 ONE X2"),
];

/// GoPro bodies the Open GoPro driver targets.
const GOPRO: [&str; 5] = ["HERO13 Black", "HERO12 Black", "HERO11 Black", "HERO10 Black", "HERO9 Black"];

/// Everything else that comes in from the phone. These have no driver of their
/// own and need none: the phone app sends whatever the camera's own app saved.
const PHONE_ONLY: [&str; 5] = ["Hover Air X1", "Hover Air Versa", "Akaso", "SJCAM", "Sony"];

/// Every body Offload has an answer for, direct ones first.
pub fn catalogue() -> Vec<Camera> {
    let mut all: Vec<Camera> = models::models()
        .into_iter()
        .map(|m| Camera { vendor: "DJI", name: m.name, route: Route::Direct, verified: m.verified, note: None })
        .collect();
    all.extend(DJI_CLOSED.iter().map(|(_, name)| Camera {
        vendor: "DJI",
        name: (*name).to_string(),
        route: Route::Phone,
        verified: false,
        note: Some(CLOSED_WIFI),
    }));
    all.extend(GOPRO.iter().map(|name| Camera {
        vendor: "GoPro",
        name: (*name).to_string(),
        route: Route::Planned,
        verified: false,
        note: Some(OPEN_GOPRO),
    }));
    all.extend(INSTA360.iter().map(|(_, name)| Camera {
        vendor: "Insta360",
        name: (*name).to_string(),
        route: Route::Phone,
        verified: false,
        note: Some(INSTA360_SDK),
    }));
    all.extend(PHONE_ONLY.iter().map(|name| Camera {
        vendor: "Other",
        name: (*name).to_string(),
        route: Route::Phone,
        verified: false,
        note: None,
    }));
    all
}

/// The label and reason for a DJI body that pairs but won't open its Wi-Fi.
pub fn dji_closed(model_id: u16) -> Option<&'static str> {
    DJI_CLOSED.iter().find(|(id, _)| *id == model_id).map(|(_, name)| *name)
}

/// The Insta360 body this advertised name belongs to, if any.
pub fn insta360_from_name(name: &str) -> Option<&'static str> {
    let compact = name.to_lowercase().replace([' ', '-', '_'], "");
    if !compact.contains("insta360") {
        return None;
    }
    // Longest key first, so "acepro2" is not read as "acepro".
    INSTA360.iter().find(|(key, _)| compact.contains(key)).map(|(_, label)| *label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_covers_every_direct_body_once() {
        let all = catalogue();
        for model in models::models() {
            let found: Vec<&Camera> = all.iter().filter(|c| c.name == model.name).collect();
            assert_eq!(found.len(), 1, "{} listed {} times", model.name, found.len());
            assert_eq!(found[0].route, Route::Direct);
            assert_eq!(found[0].verified, model.verified);
        }
        let direct = all.iter().filter(|c| c.route == Route::Direct).count();
        assert_eq!(direct, models::models().len());
    }

    #[test]
    fn no_body_is_listed_twice() {
        let all = catalogue();
        let mut names: Vec<&str> = all.iter().map(|c| c.name.as_str()).collect();
        names.sort_unstable();
        let total = names.len();
        names.dedup();
        assert_eq!(names.len(), total);
    }

    #[test]
    fn closed_and_planned_bodies_say_why() {
        let all = catalogue();
        for cam in all.iter().filter(|c| c.route != Route::Direct && c.vendor != "Other") {
            assert!(cam.note.is_some(), "{} gives no reason", cam.name);
        }
        let osmo360 = all.iter().find(|c| c.name == "Osmo 360").unwrap();
        assert_eq!((osmo360.route, osmo360.note), (Route::Phone, Some(CLOSED_WIFI)));
        assert_eq!(dji_closed(0x0017), Some("Osmo 360"));
        assert_eq!(dji_closed(0x0022), None);
    }

    #[test]
    fn insta360_names_resolve_longest_first() {
        assert_eq!(insta360_from_name("Insta360 Ace Pro 2 7F2A"), Some("Insta360 Ace Pro 2"));
        assert_eq!(insta360_from_name("Insta360 Ace Pro 11BC"), Some("Insta360 Ace Pro"));
        assert_eq!(insta360_from_name("Insta360X5-9931"), Some("Insta360 X5"));
        assert_eq!(insta360_from_name("insta360_one_x2"), Some("Insta360 ONE X2"));
        assert_eq!(insta360_from_name("Insta360 X9"), None); // a body we don't know yet
        assert_eq!(insta360_from_name("OsmoPocket4P-6E55"), None);
    }
}
