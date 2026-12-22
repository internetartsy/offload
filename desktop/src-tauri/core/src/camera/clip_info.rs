//! What a saved clip says about itself: when it was recorded, how long it
//! runs, its frame size, and where it was shot when the camera wrote GPS.
//! Read from the MP4/MOV boxes with `nom-exif` (pure Rust, no ffmpeg), and
//! only from a file that has already landed in a save folder: the copy is
//! never opened while it is still a `.part`.
//!
//! Read-only by design. Nothing here writes, renames or touches the footage
//! (root `CLAUDE.md` rule 3).

use std::path::Path;

use nom_exif::{ExifDateTime, MediaKind, MediaParser, MediaSource, TrackInfoTag};
use serde::Serialize;

/// A clip's own metadata. Every field is optional: proxies, photos and some
/// bodies leave parts out, and a missing field is not an error.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClipInfo {
    /// When recording started, as RFC 3339 (the camera's clock).
    pub recorded_at: Option<String>,
    pub duration_ms: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub make: Option<String>,
    pub model: Option<String>,
}

/// Read a saved clip's metadata. `Err` when the file can't be opened or isn't
/// a video/audio track the parser knows; the message is safe to show.
pub fn read(path: &Path) -> Result<ClipInfo, String> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("part")) {
        return Err("that clip is still being copied".into());
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let source = MediaSource::open(path).map_err(|e| format!("can't open {name}: {e}"))?;
    if !matches!(source.kind(), MediaKind::Track) {
        return Err(format!("{name} is not a video clip"));
    }
    let track = MediaParser::new().parse_track(source).map_err(|e| format!("can't read {name}: {e}"))?;
    let text = |tag| track.get(tag).and_then(|v| v.as_str()).map(str::to_owned);
    let gps = track.gps_info();
    Ok(ClipInfo {
        recorded_at: track.get(TrackInfoTag::CreateDate).and_then(|v| v.as_datetime()).map(|t| match t {
            ExifDateTime::Aware(t) => t.to_rfc3339(),
            ExifDateTime::Naive(t) => t.format("%Y-%m-%dT%H:%M:%S").to_string(),
        }),
        duration_ms: track.get(TrackInfoTag::DurationMs).and_then(|v| v.as_u64()),
        width: track.get(TrackInfoTag::Width).and_then(|v| v.as_u32()),
        height: track.get(TrackInfoTag::Height).and_then(|v| v.as_u32()),
        latitude: gps.and_then(|g| g.latitude_decimal()),
        longitude: gps.and_then(|g| g.longitude_decimal()),
        make: text(TrackInfoTag::Make),
        model: text(TrackInfoTag::Model),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A 1.5 s, 64×36 QuickTime clip made with ffmpeg (location in `udta/©xyz`), recorded at 2026-10-13 09:30 UTC
    /// in Chennai (`+13.0827+080.2707/`). Synthetic: not camera data.
    fn tiny() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/clips/tiny.mov")
    }

    #[test]
    fn reads_time_length_size_and_place() {
        let info = read(&tiny()).unwrap();
        assert_eq!(info.duration_ms, Some(1500));
        assert_eq!((info.width, info.height), (Some(64), Some(36)));
        assert!(info.recorded_at.as_deref().is_some_and(|t| t.starts_with("2026-10-13")), "{:?}", info.recorded_at);
        let (lat, lon) = (info.latitude.unwrap(), info.longitude.unwrap());
        assert!((lat - 13.0827).abs() < 0.001 && (lon - 80.2707).abs() < 0.001, "{lat} {lon}");
    }

    #[test]
    fn refuses_a_copy_in_progress_without_opening_it() {
        let err = read(Path::new("/nowhere/DJI_0001.MP4.part")).unwrap_err();
        assert!(err.contains("still being copied"));
    }

    #[test]
    fn a_non_video_file_is_an_error_not_a_panic() {
        let dir = std::env::temp_dir().join(format!("offload-clip-info-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let notes = dir.join("notes.txt");
        std::fs::write(&notes, b"not a clip").unwrap();
        assert!(read(&notes).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
