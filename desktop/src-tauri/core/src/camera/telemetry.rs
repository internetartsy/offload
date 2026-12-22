//! What motion and location data a saved clip carries, read with
//! telemetry-parser (the library behind Gyroflow). Read only: the clip is
//! opened, its header and footer are read, and nothing is written.
//!
//! What it finds depends on the camera. GoPro, Insta360 and CAMM clips can
//! carry GPS; DJI Osmo Action clips carry gyro and accelerometer data (what
//! Gyroflow stabilises with) but telemetry-parser reads no GPS from them.

use serde::Serialize;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use telemetry_parser::tags_impl::{GroupId, TagId, TagValue};
use telemetry_parser::{Input, InputOptions};

/// Video files this reads. Anything else is refused before it is opened.
pub(crate) const VIDEO: [&str; 4] = ["mp4", "mov", "insv", "360"];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Telemetry {
    /// The maker as telemetry-parser names it, e.g. "GoPro" or "DJI".
    pub camera: String,
    pub model: Option<String>,
    /// Gyroscope samples are present, so Gyroflow can stabilise the clip.
    pub has_gyro: bool,
    /// GPS fixes found in the part that was read (a probe reads the start).
    pub gps_points: usize,
    /// The first GPS fix the camera had locked, as (latitude, longitude).
    pub first_fix: Option<(f64, f64)>,
}

/// One GPS fix from a clip's route.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Fix {
    pub lat: f64,
    pub lon: f64,
    /// Metres above sea level, as the camera reported it.
    pub alt: f64,
    /// Seconds since 1970-01-01 UTC, as the camera's GPS reported it.
    pub unix: f64,
}

/// The most fixes `route` hands back; a longer track is thinned evenly, so a
/// map or a .gpx file stays small even for an hour-long clip.
pub const MAX_FIXES: usize = 5_000;

/// The clip's whole GPS route: every locked fix, in order, thinned to at most
/// `MAX_FIXES`. Empty when the clip has no GPS. Read only.
pub fn route(path: &Path) -> Result<Vec<Fix>, String> {
    let (mut file, len) = open_video(path)?;
    let options = InputOptions { dont_look_for_sidecar_files: true, ..Default::default() };
    let input = match Input::from_stream_with_options(&mut file, len, path, |_| {}, Arc::new(AtomicBool::new(false)), options) {
        Ok(input) => input,
        Err(_) => return Ok(Vec::new()),
    };
    let mut fixes = Vec::new();
    for sample in input.samples.iter().flatten() {
        let Some(map) = &sample.tag_map else { continue };
        if let Some(TagValue::Vec_GpsData(v)) = map.get(&GroupId::GPS).and_then(|g| g.get(&TagId::Data)).map(|t| &t.value) {
            for fix in v.get() {
                if fix.is_acquired && fix.lat.is_finite() && fix.lon.is_finite() && (fix.lat != 0.0 || fix.lon != 0.0) {
                    fixes.push(Fix { lat: fix.lat, lon: fix.lon, alt: fix.altitude, unix: fix.unix_timestamp });
                }
            }
        }
    }
    Ok(thin(fixes, MAX_FIXES))
}

/// Keep at most `max` fixes, evenly spaced, always keeping the last one.
fn thin(fixes: Vec<Fix>, max: usize) -> Vec<Fix> {
    if fixes.len() <= max || max < 2 {
        return fixes;
    }
    let step = (fixes.len() - 1) as f64 / (max - 1) as f64;
    (0..max).map(|i| fixes[((i as f64) * step).round() as usize]).collect()
}

fn open_video(path: &Path) -> Result<(std::fs::File, u64), String> {
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
    if !ext.as_deref().is_some_and(|e| VIDEO.contains(&e)) {
        return Err("Only video files can be read for motion and GPS data.".into());
    }
    let meta = std::fs::metadata(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{} is not a file.", path.display()));
    }
    let file = std::fs::File::open(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    Ok((file, meta.len()))
}

/// Read a clip's telemetry. `Ok(None)` when the file is a video but carries
/// none that telemetry-parser knows; `Err` when it is not a video or cannot
/// be opened.
pub fn read(path: &Path) -> Result<Option<Telemetry>, String> {
    let (mut file, len) = open_video(path)?;
    // Probe: stop at the first metadata frame and first gyro sample, so a 4 GB
    // clip costs a header read, not a full parse.
    let options = InputOptions { probe_only: true, dont_look_for_sidecar_files: true, ..Default::default() };
    let input = match Input::from_stream_with_options(&mut file, len, path, |_| {}, Arc::new(AtomicBool::new(false)), options) {
        Ok(input) => input,
        // Not a format it knows: a plain video with no telemetry.
        Err(_) => return Ok(None),
    };
    let mut out = Telemetry {
        camera: input.camera_type(),
        model: input.camera_model().cloned(),
        has_gyro: false,
        gps_points: 0,
        first_fix: None,
    };
    for sample in input.samples.iter().flatten() {
        let Some(map) = &sample.tag_map else { continue };
        if map.get(&GroupId::Gyroscope).is_some_and(|g| g.contains_key(&TagId::Data)) {
            out.has_gyro = true;
        }
        if let Some(gps) = map.get(&GroupId::GPS) {
            if let Some(TagValue::Vec_GpsData(v)) = gps.get(&TagId::Data).map(|t| &t.value) {
                for fix in v.get() {
                    out.gps_points += 1;
                    if out.first_fix.is_none() && fix.is_acquired {
                        out.first_fix = Some((fix.lat, fix.lon));
                    }
                }
            }
        }
    }
    Ok(Some(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("offload-telemetry-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    #[test]
    fn a_file_that_is_not_a_video_is_refused_unopened() {
        let p = temp("notes.txt", b"hello");
        assert!(read(&p).is_err());
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn a_missing_clip_is_an_error_not_a_crash() {
        let p = std::env::temp_dir().join("offload-telemetry-missing.mp4");
        assert!(read(&p).is_err());
    }

    #[test]
    fn a_long_route_is_thinned_evenly_and_keeps_both_ends() {
        let fixes: Vec<Fix> = (0..20_000).map(|i| Fix { lat: i as f64, lon: 0.0, alt: 0.0, unix: i as f64 }).collect();
        let out = thin(fixes, MAX_FIXES);
        assert_eq!(out.len(), MAX_FIXES);
        assert_eq!(out[0].lat, 0.0);
        assert_eq!(out[MAX_FIXES - 1].lat, 19_999.0);
        assert!(out.windows(2).all(|w| w[0].unix < w[1].unix));
    }

    #[test]
    fn a_video_with_no_telemetry_has_an_empty_route() {
        let p = temp("plain-route.mp4", &[0u8; 4096]);
        assert_eq!(route(&p), Ok(Vec::new()));
        let _ = std::fs::remove_file(p);
        assert!(route(Path::new("notes.txt")).is_err());
    }

    #[test]
    fn a_video_with_no_telemetry_reads_as_none() {
        let p = temp("plain.mp4", &[0u8; 4096]);
        assert_eq!(read(&p), Ok(None));
        let _ = std::fs::remove_file(p);
    }
}
