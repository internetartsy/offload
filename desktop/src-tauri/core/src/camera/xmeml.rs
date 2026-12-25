//! A Final Cut Pro 7 XML file (`xmeml`) that lists a folder's clips, so Adobe
//! Premiere Pro can import them as one bin. Premiere reads this older XML, not
//! the FCPXML that [`fcpxml`](super::fcpxml) writes for Final Cut Pro and
//! DaVinci Resolve.
//!
//! Like the FCPXML, the file only points at the clips where they already are
//! (`pathurl`); nothing is copied, renamed or touched (root `CLAUDE.md`
//! rule 3), and it is written beside them as a new file through
//! [`fcpxml::write_as`](super::fcpxml::write_as).
//!
//! `xmeml` counts lengths in frames, and [`clip_info`](super::clip_info) gives
//! no frame rate, so lengths are listed at a 30 fps timebase, rounded up.
//! Premiere reads each clip's real frame rate from the file when it links it.
//! [`premiere_folder`] finds the installed Premiere so Send can open the file
//! there, as Final Cut Pro's Send does. Not yet tried in a real copy of
//! Premiere Pro.

use std::path::{Path, PathBuf};

use super::clip_info::ClipInfo;
use super::fcpxml::{escape, file_url};

/// The timebase every length is counted in.
const TIMEBASE: u64 = 30;

/// `file://localhost/…`, the form Premiere writes and reads back.
fn path_url(path: &std::path::Path) -> String {
    let url = file_url(path);
    format!("file://localhost{}", url.trim_start_matches("file://"))
}

/// The `xmeml` text for `clips`, as one bin called `bin`. Clips with no length
/// are left out.
pub fn build(bin: &str, clips: &[(PathBuf, ClipInfo)]) -> String {
    let rate = format!("<rate><timebase>{TIMEBASE}</timebase><ntsc>FALSE</ntsc></rate>");
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE xmeml>\n<xmeml version=\"4\">\n");
    out.push_str(&format!("  <bin>\n    <name>{}</name>\n    <children>\n", escape(bin)));
    let mut n = 0;
    for (path, info) in clips {
        let Some(ms) = info.duration_ms.filter(|ms| *ms > 0) else { continue };
        n += 1;
        let frames = (ms * TIMEBASE).div_ceil(1000);
        let name = escape(&path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
        let file_name = escape(&path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
        let size = match (info.width, info.height) {
            (Some(w), Some(h)) if w > 0 && h > 0 => {
                format!("<samplecharacteristics><width>{w}</width><height>{h}</height></samplecharacteristics>")
            }
            _ => String::new(),
        };
        out.push_str(&format!(
            "      <clip id=\"clip-{n}\">\n        <name>{name}</name>\n        <duration>{frames}</duration>\n        {rate}\n        <media>\n          <video>\n            <track>\n              <clipitem id=\"clipitem-{n}\">\n                <name>{name}</name>\n                <duration>{frames}</duration>\n                {rate}\n                <in>0</in>\n                <out>{frames}</out>\n                <file id=\"file-{n}\">\n                  <name>{file_name}</name>\n                  <pathurl>{}</pathurl>\n                  {rate}\n                  <duration>{frames}</duration>\n                  <media><video>{size}</video><audio/></media>\n                </file>\n              </clipitem>\n            </track>\n          </video>\n        </media>\n      </clip>\n",
            escape(&path_url(path))
        ));
    }
    out.push_str("    </children>\n  </bin>\n</xmeml>\n");
    out
}

/// The newest Premiere Pro install folder under `root` (`/Applications` on a
/// Mac, `C:\Program Files\Adobe` on Windows): a folder named
/// `Adobe Premiere Pro <year>`. Adobe puts the year in the name, and the
/// bundle id (`com.adobe.PremierePro.<n>`) changes with it, so the folder is
/// matched by name. A beta is used only when no release is installed.
pub fn premiere_folder(root: &Path) -> Option<PathBuf> {
    let mut found: Vec<(bool, String, PathBuf)> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with("Adobe Premiere Pro").then(|| (!name.contains("Beta"), name, e.path()))
        })
        .collect();
    found.sort();
    found.pop().map(|(_, _, path)| path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(ms: Option<u64>, w: u32, h: u32) -> ClipInfo {
        ClipInfo { recorded_at: None, duration_ms: ms, width: Some(w), height: Some(h), latitude: None, longitude: None, make: None, model: None }
    }

    #[test]
    fn one_bin_with_lengths_in_frames_and_clips_without_length_left_out() {
        let clips = vec![
            (PathBuf::from("/Movies/Offload/4K/DJI_0001.MP4"), info(Some(12_000), 3840, 2160)),
            (PathBuf::from("/Movies/Offload/4K/DJI_0002 & co.MP4"), info(Some(1_510), 3840, 2160)),
            (PathBuf::from("/Movies/Offload/HD/broken.MP4"), info(None, 1920, 1080)),
        ];
        let xml = build("Offload 2026-12-24", &clips);
        assert!(xml.contains("<!DOCTYPE xmeml>"));
        assert!(xml.contains("<name>Offload 2026-12-24</name>"));
        assert_eq!(xml.matches("<clip id=").count(), 2, "{xml}");
        assert!(xml.contains("<duration>360</duration>"), "12 s at 30 fps");
        assert!(xml.contains("<duration>46</duration>"), "1.51 s rounds up to 46 frames");
        assert!(xml.contains("<name>DJI_0002 &amp; co</name>"), "names are escaped");
        assert!(xml.contains("<pathurl>file://localhost/Movies/Offload/4K/DJI_0002%20%26%20co.MP4</pathurl>"), "{xml}");
        assert!(xml.contains("<width>3840</width><height>2160</height>"));
        assert!(!xml.contains("broken"));
    }

    #[test]
    fn finds_the_newest_premiere_and_skips_a_beta() {
        let dir = std::env::temp_dir().join(format!("offload-premiere-{}", uuid::Uuid::new_v4()));
        assert_eq!(premiere_folder(&dir), None, "no folder");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(premiere_folder(&dir), None, "nothing installed");
        std::fs::create_dir_all(dir.join("Adobe Premiere Pro (Beta)")).unwrap();
        assert_eq!(premiere_folder(&dir), Some(dir.join("Adobe Premiere Pro (Beta)")), "a beta alone is used");
        for f in ["Adobe Premiere Pro 2025", "Adobe Premiere Pro 2026", "Adobe After Effects 2026"] {
            std::fs::create_dir_all(dir.join(f)).unwrap();
        }
        std::fs::write(dir.join("Adobe Premiere Pro 2027"), b"not a folder").unwrap();
        assert_eq!(premiere_folder(&dir), Some(dir.join("Adobe Premiere Pro 2026")));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn windows_paths_keep_the_drive() {
        assert_eq!(path_url(std::path::Path::new("C:\\Users\\me\\Videos\\a b.mp4")), "file://localhost/C:/Users/me/Videos/a%20b.mp4");
    }
}
