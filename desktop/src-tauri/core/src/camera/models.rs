//! Which camera is advertising, and how to talk to it.
//!
//! DJI advertises under company id `0x08AA` (also `0xF7AA`, `0xE5C0`). The
//! model sits in the manufacturer payload in one of two formats: the classic
//! `u16` at bytes 0–1, or (flagged by bit 2 of byte 5) a 16-bit product type
//! at bytes 10–11 (the Osmo Pocket 4 Pro uses this one). Offsets are relative
//! to the payload with the company id already stripped, which is how BLE
//! libraries hand it over.
//!
//! Port of `desktop/camera/models.py` (from Osmosis `BleAdvert.kt` /
//! `CameraModel.kt`, MIT). GoPro joins in its own driver later.

use std::collections::HashMap;

use serde::Serialize;

use super::support::{self, Route};

pub const DJI_COMPANY_IDS: [u16; 3] = [0x08AA, 0xF7AA, 0xE5C0];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CameraModel {
    pub name: String,
    pub model_id: Option<u16>,
    pub datalink_port: u16,
    pub tcp_poke: bool,
    /// Offload confirmed on real hardware by the Osmosis project.
    pub verified: bool,
    pub single_sd: bool,
    pub pairing_token: &'static str,
    /// Which driver talks to it.
    pub brand: &'static str,
}

impl CameraModel {
    fn dji(name: &str, model_id: u16, verified: bool) -> Self {
        Self {
            name: name.into(),
            model_id: Some(model_id),
            datalink_port: 9004,
            tcp_poke: true,
            verified,
            single_sd: false,
            pairing_token: "osmo",
            brand: "dji",
        }
    }


    /// A GoPro body (`camera::gopro`). Not in [`models`] and never offered by a
    /// scan: it hasn't copied from a real GoPro yet.
    pub fn gopro(name: &str) -> Self {
        Self {
            name: name.into(),
            model_id: None,
            datalink_port: 0,
            tcp_poke: false,
            verified: false,
            single_sd: true,
            pairing_token: "",
            brand: "gopro",
        }
    }

    /// The other datalink profile, for a body whose port is not known.
    pub fn alternate(&self) -> Self {
        let mut other = self.clone();
        if self.datalink_port == 9004 {
            other.datalink_port = 10004;
            other.tcp_poke = false;
        } else {
            other.datalink_port = 9004;
            other.tcp_poke = true;
        }
        other.verified = false;
        other
    }
}

/// Every supported DJI body, by classic model id.
pub fn models() -> Vec<CameraModel> {
    let mut pocket3 = CameraModel::dji("Osmo Pocket 3", 0x0020, true);
    pocket3.single_sd = true;
    vec![
        CameraModel::dji("Osmo Action", 0x0006, false),
        CameraModel::dji("Osmo Action 2", 0x0010, false),
        CameraModel::dji("Osmo Action 3", 0x0012, false),
        CameraModel::dji("Osmo Action 4", 0x0014, true),
        CameraModel::dji("Osmo Action 5 Pro", 0x0015, true),
        CameraModel::dji("Osmo Action 6", 0x0018, true),
        CameraModel::dji("Osmo Nano", 0x0019, true),
        pocket3,
        CameraModel::dji("Osmo Pocket 4", 0x0021, true),
        CameraModel::dji("Osmo Pocket 4 Pro", 0x0022, true),
    ]
}

pub fn model_by_id(model_id: u16) -> Option<CameraModel> {
    models().into_iter().find(|m| m.model_id == Some(model_id))
}

pub fn find_model(name: &str) -> Option<CameraModel> {
    models().into_iter().find(|m| m.name == name)
}

/// A DJI body that pairs and hands over credentials but whose access point
/// never comes up for a third-party client (the Osmo 360). The table lives in
/// [`support`](super::support) with the rest of the product's answers.
pub fn unsupported(model_id: u16) -> Option<&'static str> {
    support::dji_closed(model_id)
}

fn product_type_to_model(product: u16) -> Option<u16> {
    Some(match product {
        40 => 0x0006,
        143 => 0x0010,
        231 => 0x0012,
        203 => 0x0014,
        235 => 0x0015,
        224 => 0x0017,
        223 => 0x0018,
        222 => 0x0019,
        145 => 0x0020,
        219 => 0x0021,
        218 => 0x0022,
        _ => return None,
    })
}

const NAME_HINTS: [(&str, u16); 11] = [
    ("pocket4p", 0x0022), ("pocket4", 0x0021), ("pocket3", 0x0020), ("nano", 0x0019),
    ("action6", 0x0018), ("action5", 0x0015), ("action4", 0x0014),
    ("action3", 0x0012), ("action2", 0x0010), ("osmo360", 0x0017),
    ("action", 0x0006),
];

/// Decode the manufacturer payload (company id stripped) to a classic model id.
pub fn model_id_from_payload(payload: &[u8]) -> Option<u16> {
    if payload.len() >= 12 && payload[5] & 0x04 != 0 {
        let product = payload[10] as u16 | (payload[11] as u16) << 8;
        if let Some(mapped) = product_type_to_model(product) {
            return Some(mapped);
        }
    }
    if payload.len() >= 2 {
        let classic = payload[0] as u16 | (payload[1] as u16) << 8;
        if classic != 0 {
            return Some(classic);
        }
    }
    None
}

/// The model for an advert, or None when it is not a supported DJI camera.
pub fn resolve(model_id: Option<u16>, name: Option<&str>) -> Option<CameraModel> {
    let all = models();
    let mut model = model_id.and_then(|id| all.iter().find(|m| m.model_id == Some(id)).cloned());
    if model.is_none() {
        let compact = name.unwrap_or("").to_lowercase().replace(' ', "");
        model = NAME_HINTS
            .iter()
            .find(|(hint, id)| compact.contains(hint) && all.iter().any(|m| m.model_id == Some(*id)))
            .and_then(|(_, id)| all.iter().find(|m| m.model_id == Some(*id)).cloned());
    }
    let mut model = model?;
    // Xtra bodies are rebadged DJI cameras on a different datalink port.
    if name.is_some_and(|n| n.to_lowercase().contains("xtra")) {
        model.verified = model.model_id == Some(0x0015);
        model.name = format!("Xtra ({})", model.name);
        model.datalink_port = 10004;
        model.tcp_poke = false;
    }
    Some(model)
}

/// One camera seen in a Bluetooth scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advert {
    /// A CoreBluetooth UUID on macOS, a MAC elsewhere.
    pub address: String,
    pub name: String,
    pub rssi: Option<i16>,
    pub model: Option<CameraModel>,
    pub unsupported: Option<String>,
    /// How this body's clips get across, for the picker's one-line reason.
    pub route: Route,
    pub reason: Option<&'static str>,
}

impl Advert {
    /// A body the engine in this folder can read straight from.
    fn direct(address: &str, name: String, rssi: Option<i16>, model: CameraModel) -> Self {
        Self { address: address.into(), name, rssi, model: Some(model), unsupported: None, route: Route::Direct, reason: None }
    }

    /// A body that shows up in the scan but is read some other way (or not
    /// yet at all); `label` is what to call it and `reason` why.
    fn indirect(address: &str, name: String, rssi: Option<i16>, label: String, route: Route, reason: Option<&'static str>) -> Self {
        Self { address: address.into(), name, rssi, model: None, unsupported: Some(label), route, reason }
    }
}

/// What the camera list shows: the same keys as Python's `Advert.to_dict()`,
/// plus the route and its reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdvertInfo {
    pub id: String,
    pub name: String,
    pub rssi: Option<i16>,
    pub model: Option<String>,
    pub supported: bool,
    pub verified: bool,
    pub brand: Option<&'static str>,
    pub route: Route,
    pub reason: Option<&'static str>,
}

impl Advert {
    pub fn info(&self) -> AdvertInfo {
        AdvertInfo {
            id: self.address.clone(),
            name: self.name.clone(),
            rssi: self.rssi,
            model: self.model.as_ref().map(|m| m.name.clone()).or_else(|| self.unsupported.clone()),
            supported: self.model.is_some(),
            verified: self.model.as_ref().is_some_and(|m| m.verified),
            brand: self.model.as_ref().map(|m| m.brand),
            route: self.route,
            reason: self.reason,
        }
    }
}

/// Offload doesn't know this body: it advertises as a DJI camera but neither
/// its model id nor its name matches anything in [`models`].
pub const UNKNOWN_DJI: &str = "Offload doesn't know this camera yet. Copy it with the camera's own phone app for now.";

/// Turn a raw advertisement into an Advert, or None if it is not a DJI camera.
pub fn classify_dji(address: &str, name: Option<&str>, rssi: Option<i16>, manufacturer_data: &HashMap<u16, Vec<u8>>) -> Option<Advert> {
    let payload = manufacturer_data.iter().find(|(k, _)| DJI_COMPANY_IDS.contains(k)).map(|(_, v)| v.as_slice());
    let lower = name.unwrap_or("").to_lowercase();
    let looks_dji = payload.is_some() || ["osmo", "xtra"].iter().any(|h| lower.contains(h));
    if !looks_dji {
        return None;
    }
    let model_id = payload.and_then(model_id_from_payload);
    if let Some(label) = model_id.and_then(unsupported) {
        let shown = name.map_or_else(|| label.to_string(), str::to_string);
        return Some(Advert::indirect(address, shown, rssi, label.into(), Route::Phone, Some(support::CLOSED_WIFI)));
    }
    let model = resolve(model_id, name);
    let label = name.map(str::to_string).or_else(|| model.as_ref().map(|m| m.name.clone())).unwrap_or_else(|| "DJI device".into());
    Some(match model {
        Some(model) => Advert::direct(address, label, rssi, model),
        None => Advert::indirect(address, label, rssi, "Unknown DJI device".into(), Route::Phone, Some(UNKNOWN_DJI)),
    })
}

/// Turn a raw advertisement into an Advert whoever made the camera, so the
/// picker can name an Insta360 body and say how its clips get across instead
/// of leaving it out of the list. DJI is tried first: it is the only brand
/// with manufacturer data Offload can decode.
pub fn classify(address: &str, name: Option<&str>, rssi: Option<i16>, manufacturer_data: &HashMap<u16, Vec<u8>>) -> Option<Advert> {
    if let Some(advert) = classify_dji(address, name, rssi, manufacturer_data) {
        return Some(advert);
    }
    let label = support::insta360_from_name(name.unwrap_or(""))?;
    let shown = name.map_or_else(|| label.to_string(), str::to_string);
    Some(Advert::indirect(address, shown, rssi, label.into(), Route::Phone, Some(support::INSTA360_SDK)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::duml::unhex;

    fn mfr(id: u16, data: &[u8]) -> HashMap<u16, Vec<u8>> {
        HashMap::from([(id, data.to_vec())])
    }

    #[test]
    fn pocket4_pro_new_format_advert() {
        // OsmoPocket4P payload from the Osmosis notes: classic id 0, product type 218 at [10:12].
        let payload = unhex("000000ee0004bd6e5620da000010");
        assert_eq!(model_id_from_payload(&payload), Some(0x0022));
        let advert = classify_dji("uuid", Some("OsmoPocket4P-6E55"), Some(-50), &mfr(0x08AA, &payload)).unwrap();
        let model = advert.model.unwrap();
        assert_eq!(model.name, "Osmo Pocket 4 Pro");
        assert!(model.verified);
    }

    #[test]
    fn classic_advert_and_unsupported_360() {
        let a = classify_dji("u", Some("OsmoAction-1"), Some(-60), &mfr(0x08AA, &[0x06, 0x00])).unwrap();
        assert_eq!(a.model.unwrap().name, "Osmo Action");
        let a4 = classify_dji("u", Some("OsmoAction4-1"), Some(-60), &mfr(0x08AA, &[0x14, 0x00])).unwrap();
        assert_eq!(a4.model.unwrap().name, "Osmo Action 4");
        let o360 = classify_dji("u", Some("Osmo360-1"), Some(-60), &mfr(0x08AA, &[0x17, 0x00])).unwrap();
        assert!(o360.model.is_none());
        assert!(!o360.info().supported);
        assert_eq!(o360.info().model.as_deref(), Some("Osmo 360"));
        assert!(classify_dji("u", Some("Headphones"), Some(-40), &mfr(0x004C, &[1])).is_none());
    }

    #[test]
    fn name_hint_and_xtra() {
        let by_name = resolve(None, Some("Osmo Pocket 3 ABC")).unwrap();
        assert_eq!(by_name.name, "Osmo Pocket 3");
        let xtra = resolve(Some(0x0015), Some("Xtra Muse")).unwrap();
        assert_eq!((xtra.name.as_str(), xtra.datalink_port, xtra.tcp_poke, xtra.verified), ("Xtra (Osmo Action 5 Pro)", 10004, false, true));
    }

    #[test]
    fn insta360_is_named_and_routed_through_the_phone() {
        // No manufacturer data: Insta360's advert payload has never been captured.
        let x5 = classify("u", Some("Insta360 X5 9931"), Some(-55), &HashMap::new()).unwrap();
        assert_eq!(x5.info().model.as_deref(), Some("Insta360 X5"));
        assert!(!x5.info().supported);
        assert_eq!(x5.info().route, Route::Phone);
        assert_eq!(x5.info().reason, Some(super::support::INSTA360_SDK));
        // A DJI body still goes down the direct route through the same entry point.
        let pocket = classify("u", Some("OsmoAction4-1"), Some(-60), &mfr(0x08AA, &[0x14, 0x00])).unwrap();
        assert_eq!(pocket.info().route, Route::Direct);
        assert!(pocket.info().supported);
        // Anything else is still left out of the list.
        assert!(classify("u", Some("Headphones"), Some(-40), &mfr(0x004C, &[1])).is_none());
    }

    #[test]
    fn every_listed_body_says_how_its_clips_get_across() {
        let o360 = classify("u", Some("Osmo360-1"), Some(-60), &mfr(0x08AA, &[0x17, 0x00])).unwrap().info();
        assert_eq!((o360.route, o360.reason), (Route::Phone, Some(super::support::CLOSED_WIFI)));
        let unknown = classify("u", Some("OsmoSomethingNew"), Some(-60), &mfr(0x08AA, &[0xEE, 0x00])).unwrap().info();
        assert_eq!((unknown.route, unknown.reason), (Route::Phone, Some(UNKNOWN_DJI)));
        assert_eq!(unknown.model.as_deref(), Some("Unknown DJI device"));
    }

    #[test]
    fn alternate_flips_the_datalink_profile() {
        let m = model_by_id(0x0022).unwrap();
        let alt = m.alternate();
        assert_eq!((alt.datalink_port, alt.tcp_poke, alt.verified), (10004, false, false));
        assert_eq!(alt.alternate().datalink_port, 9004);
    }

    #[test]
    fn other_brands_and_watches_are_not_taken_for_cameras() {
        // No DJI payload and no DJI name: a Fitbit Versa, a HoverAir or a Feiyu
        // must not get a Connect button that runs DJI pairing on it.
        for name in ["Versa 3", "HoverAir Versa", "Feiyu Pocket 3", "AgfaPhoto Realishot"] {
            assert!(classify_dji("u", Some(name), Some(-50), &HashMap::new()).is_none(), "{name}");
        }
    }
}
