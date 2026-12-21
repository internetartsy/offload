//! Saves a clip's GPS route as a .gpx file beside it, for maps, Strava,
//! Google Earth or an editor's GPS overlay. Only ever creates a new file:
//! if one with that name is already there, nothing is written.

use super::telemetry::Fix;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The .gpx path for a clip: same folder, same name, `.gpx` extension.
pub fn path_for(clip: &Path) -> PathBuf {
    clip.with_extension("gpx")
}

/// Write `fixes` as one GPX 1.1 track next to `clip` and return its path.
/// Refuses an empty route, and never replaces a file that already exists.
pub fn write_beside(clip: &Path, fixes: &[Fix]) -> Result<PathBuf, String> {
    if fixes.is_empty() {
        return Err("This clip has no GPS route to save.".into());
    }
    let name = clip.file_name().and_then(|n| n.to_str()).unwrap_or("clip").to_string();
    let mut segment = gpx::TrackSegment::new();
    for f in fixes {
        let mut wp = gpx::Waypoint::new(geo_types::Point::new(f.lon, f.lat));
        if f.alt.is_finite() {
            wp.elevation = Some(f.alt);
        }
        if f.unix.is_finite() && f.unix > 0.0 {
            let nanos = (f.unix * 1e9) as i128;
            if let Ok(t) = time::OffsetDateTime::from_unix_timestamp_nanos(nanos) {
                wp.time = Some(t.into());
            }
        }
        segment.points.push(wp);
    }
    let mut track = gpx::Track::new();
    track.name = Some(name);
    track.segments.push(segment);
    let doc = gpx::Gpx {
        version: gpx::GpxVersion::Gpx11,
        creator: Some("Offload".into()),
        tracks: vec![track],
        ..Default::default()
    };
    let mut bytes = Vec::new();
    gpx::write(&doc, &mut bytes).map_err(|e| format!("Could not write the route: {e}"))?;

    let out = path_for(clip);
    // create_new: a file already there (an earlier export, or anything else)
    // is left exactly as it is.
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&out).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            format!("{} is already there, so it was left as it is.", out.display())
        } else {
            format!("Could not save {}: {e}", out.display())
        }
    })?;
    file.write_all(&bytes).and_then(|_| file.sync_all()).map_err(|e| format!("Could not save {}: {e}", out.display()))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("offload-gpx-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn fixes() -> Vec<Fix> {
        vec![
            Fix { lat: 13.0827, lon: 80.2707, alt: 6.0, unix: 1_766_000_000.0 },
            Fix { lat: 13.0830, lon: 80.2710, alt: 7.5, unix: 1_766_000_001.0 },
        ]
    }

    #[test]
    fn a_route_is_saved_beside_the_clip_and_reads_back() {
        let d = dir("ok");
        let clip = d.join("GX010001.MP4");
        let out = write_beside(&clip, &fixes()).unwrap();
        assert_eq!(out, d.join("GX010001.gpx"));
        let back = gpx::read(std::fs::File::open(&out).unwrap()).unwrap();
        let pts = &back.tracks[0].segments[0].points;
        assert_eq!(pts.len(), 2);
        assert!((pts[1].point().y() - 13.0830).abs() < 1e-9);
        assert!((pts[1].point().x() - 80.2710).abs() < 1e-9);
        assert_eq!(pts[0].elevation, Some(6.0));
        assert!(pts[0].time.is_some());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_file_already_there_is_never_replaced() {
        let d = dir("exists");
        let clip = d.join("GX010002.MP4");
        std::fs::write(path_for(&clip), b"keep me").unwrap();
        assert!(write_beside(&clip, &fixes()).unwrap_err().contains("left as it is"));
        assert_eq!(std::fs::read(path_for(&clip)).unwrap(), b"keep me");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn an_empty_route_writes_nothing() {
        let d = dir("empty");
        let clip = d.join("DJI_0001.MP4");
        assert!(write_beside(&clip, &[]).is_err());
        assert!(!path_for(&clip).exists());
        let _ = std::fs::remove_dir_all(d);
    }
}
