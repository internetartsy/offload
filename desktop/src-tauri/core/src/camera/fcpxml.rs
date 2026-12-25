//! An FCPXML file that lists a folder's clips, so Final Cut Pro or DaVinci
//! Resolve can import them as one event without the person dragging files.
//!
//! The file only points at the clips where they already are (`media-rep`
//! with a `file://` address); nothing is copied, renamed or touched (root
//! `CLAUDE.md` rule 3). It is written beside the clips as a new file, and a
//! name clash gets `-1`, `-2` … like every other file Offload writes.
//!
//! Lengths and frame sizes come from [`clip_info`](super::clip_info). A clip
//! whose length can't be read is left out, because an editor rejects an asset
//! with no duration. Not yet tried in a real copy of either editor.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::clip_info::{self, ClipInfo};

/// The most clips one file lists. A save folder can hold years of footage;
/// an editor import that size is never what a button press meant.
pub const MOST_CLIPS: usize = 500;

/// Video files an editor can import. Proxies (`.LRF`) and part files are not.
fn is_clip(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "mp4" | "mov"))
}

/// Every clip under `folder`, newest first by path, at most [`MOST_CLIPS`].
/// Hidden files and folders (a leading `.`) are skipped.
pub fn clips_in(folder: &Path) -> Vec<PathBuf> {
    let hidden = |e: &walkdir::DirEntry| e.depth() > 0 && e.file_name().to_string_lossy().starts_with('.');
    let mut found: Vec<PathBuf> = walkdir::WalkDir::new(folder)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !hidden(e))
        .flatten()
        .filter(|e| e.file_type().is_file() && is_clip(e.path()))
        .map(walkdir::DirEntry::into_path)
        .collect();
    found.sort();
    found.reverse();
    found.truncate(MOST_CLIPS);
    found.reverse();
    found
}

pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// `file:///…` for a path, percent-encoding everything but unreserved
/// characters and `/`. Windows paths become `file:///C:/…`.
pub fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file://");
    if !text.starts_with('/') {
        out.push('/');
    }
    // The `:` after a Windows drive letter stays; any other is encoded.
    let drive = text.as_bytes().get(1) == Some(&b':') && text.as_bytes()[0].is_ascii_alphabetic();
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => out.push(b as char),
            b':' if drive && i == 1 => out.push(':'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The FCPXML text for `clips`, as one event called `event`. Clips with no
/// length are left out.
pub fn build(event: &str, clips: &[(PathBuf, ClipInfo)]) -> String {
    let mut formats: BTreeMap<(u32, u32), String> = BTreeMap::new();
    let mut assets = String::new();
    let mut spine = String::new();
    let mut n = 0;
    for (path, info) in clips {
        let Some(ms) = info.duration_ms.filter(|ms| *ms > 0) else { continue };
        n += 1;
        let size = (info.width.unwrap_or(0), info.height.unwrap_or(0));
        let next = format!("f{}", formats.len() + 1);
        let format = formats.entry(size).or_insert(next).clone();
        let name = escape(&path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
        let duration = format!("{ms}/1000s");
        assets.push_str(&format!(
            "    <asset id=\"a{n}\" name=\"{name}\" start=\"0s\" duration=\"{duration}\" hasVideo=\"1\" hasAudio=\"1\" format=\"{format}\">\n      <media-rep kind=\"original-media\" src=\"{}\"/>\n    </asset>\n",
            escape(&file_url(path))
        ));
        spine.push_str(&format!("      <asset-clip ref=\"a{n}\" name=\"{name}\" duration=\"{duration}\" format=\"{format}\"/>\n"));
    }
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE fcpxml>\n<fcpxml version=\"1.10\">\n  <resources>\n");
    for ((w, h), id) in &formats {
        if *w > 0 && *h > 0 {
            out.push_str(&format!("    <format id=\"{id}\" width=\"{w}\" height=\"{h}\"/>\n"));
        } else {
            out.push_str(&format!("    <format id=\"{id}\"/>\n"));
        }
    }
    out.push_str(&assets);
    out.push_str(&format!("  </resources>\n  <library>\n    <event name=\"{}\">\n", escape(event)));
    out.push_str(&spine);
    out.push_str("    </event>\n  </library>\n</fcpxml>\n");
    out
}

/// "Offload 2026-12-21": the event (and file) name, by today's local date.
pub fn event_name() -> String {
    format!("Offload {}", chrono::Local::now().format("%Y-%m-%d"))
}

/// What [`write`] made.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Written {
    pub path: PathBuf,
    /// Clips listed in the file.
    pub clips: usize,
    /// Clips found but left out because their length couldn't be read.
    pub skipped: usize,
}

/// Which import file to write: FCPXML 1.10 (Final Cut Pro, DaVinci Resolve)
/// or Final Cut Pro 7 XML (Adobe Premiere Pro, see [`xmeml`](super::xmeml)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Fcpxml,
    Xmeml,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Format::Fcpxml => "fcpxml",
            Format::Xmeml => "xml",
        }
    }
}

/// Write an FCPXML for the clips in `folder` into that folder, as a new
/// file `{event}.fcpxml` (`-1`, `-2` … on a clash). `Err` when there is no
/// clip with a readable length.
pub fn write(folder: &Path, event: &str) -> Result<Written, String> {
    write_as(folder, event, Format::Fcpxml)
}

/// [`write`] in either [`Format`]: a new file `{event}.{fcpxml|xml}` beside
/// the clips, never over an existing one.
pub fn write_as(folder: &Path, event: &str, format: Format) -> Result<Written, String> {
    let found = clips_in(folder);
    if found.is_empty() {
        return Err("There are no clips in that folder.".into());
    }
    let read: Vec<(PathBuf, ClipInfo)> = found.iter().filter_map(|p| clip_info::read(p).ok().map(|i| (p.clone(), i))).collect();
    let listed = read.iter().filter(|(_, i)| i.duration_ms.is_some_and(|ms| ms > 0)).count();
    if listed == 0 {
        return Err("None of the clips in that folder could be read.".into());
    }
    let text = match format {
        Format::Fcpxml => build(event, &read),
        Format::Xmeml => super::xmeml::build(event, &read),
    };
    let ext = format.extension();
    let mut path = folder.join(format!("{event}.{ext}"));
    let mut k = 1;
    while path.exists() {
        path = folder.join(format!("{event}-{k}.{ext}"));
        k += 1;
    }
    // create_new: never replaces a file that appeared since the check above.
    use std::io::Write as _;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| format!("Can't write {}: {e}", path.display()))?;
    file.write_all(text.as_bytes()).map_err(|e| format!("Can't write {}: {e}", path.display()))?;
    Ok(Written { path, clips: listed, skipped: found.len() - listed })
}

/// Where DaVinci Resolve (free or Studio) installs itself on Windows and
/// Linux, in the order Send tries them. Both editions use the same folder.
/// On a Mac, Send asks the system to open the app by name instead, so this is
/// empty there. `program_files` is `%ProgramFiles%` on Windows.
pub fn resolve_candidates(os: &str, program_files: Option<&Path>) -> Vec<PathBuf> {
    match os {
        "windows" => {
            let root = program_files.map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("C:\\Program Files"));
            vec![root.join("Blackmagic Design").join("DaVinci Resolve").join("Resolve.exe")]
        }
        // `/opt/resolve` from Blackmagic's installer; `/home/resolve` on the
        // older Linux install.
        "linux" => vec![PathBuf::from("/opt/resolve/bin/resolve"), PathBuf::from("/home/resolve/bin/resolve")],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(ms: Option<u64>, w: u32, h: u32) -> ClipInfo {
        ClipInfo { recorded_at: None, duration_ms: ms, width: Some(w), height: Some(h), latitude: None, longitude: None, make: None, model: None }
    }

    #[test]
    fn one_event_with_a_format_per_frame_size_and_clips_without_length_left_out() {
        let clips = vec![
            (PathBuf::from("/Movies/Offload/4K/DJI_0001.MP4"), info(Some(12_000), 3840, 2160)),
            (PathBuf::from("/Movies/Offload/4K/DJI_0002 & co.MP4"), info(Some(1_500), 3840, 2160)),
            (PathBuf::from("/Movies/Offload/HD/DJI_0003.MP4"), info(Some(900), 1920, 1080)),
            (PathBuf::from("/Movies/Offload/HD/broken.MP4"), info(None, 1920, 1080)),
        ];
        let xml = build("Offload 2026-12-21", &clips);
        assert_eq!(xml.matches("<format ").count(), 2, "{xml}");
        assert_eq!(xml.matches("<asset-clip ").count(), 3, "{xml}");
        assert!(xml.contains("<event name=\"Offload 2026-12-21\">"));
        assert!(xml.contains("duration=\"12000/1000s\""));
        assert!(xml.contains("name=\"DJI_0002 &amp; co\""), "names are escaped");
        assert!(xml.contains("src=\"file:///Movies/Offload/4K/DJI_0002%20%26%20co.MP4\""), "{xml}");
        assert!(!xml.contains("broken"));
    }

    #[test]
    fn windows_paths_become_file_urls_with_the_drive() {
        assert_eq!(file_url(Path::new("C:\\Users\\me\\Videos\\a b.mp4")), "file:///C:/Users/me/Videos/a%20b.mp4");
        assert_eq!(file_url(Path::new("/clips/10:30.mp4")), "file:///clips/10%3A30.mp4");
    }

    #[test]
    fn only_clips_are_found_and_hidden_files_are_skipped() {
        let dir = std::env::temp_dir().join(format!("offload-fcpxml-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("day")).unwrap();
        std::fs::create_dir_all(dir.join(".hidden")).unwrap();
        for f in ["day/a.MP4", "day/b.mov", "day/a.LRF", "day/c.MP4.part", ".hidden/d.mp4", ".e.mp4"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        let names: Vec<String> = clips_in(&dir).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["a.MP4", "b.mov"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_new_file_beside_the_clips_never_replaces_one() {
        let dir = std::env::temp_dir().join(format!("offload-fcpxml-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let tiny = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/clips/tiny.mov");
        std::fs::copy(&tiny, dir.join("tiny.mov")).unwrap();
        std::fs::write(dir.join("Offload.fcpxml"), b"mine").unwrap();
        let w = write(&dir, "Offload").unwrap();
        assert_eq!(w.path, dir.join("Offload-1.fcpxml"));
        assert_eq!((w.clips, w.skipped), (1, 0));
        assert_eq!(std::fs::read(dir.join("Offload.fcpxml")).unwrap(), b"mine", "the person's file is untouched");
        assert!(std::fs::read_to_string(&w.path).unwrap().contains("duration=\"1500/1000s\""));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn premiere_gets_an_xml_file_beside_the_clips() {
        let dir = std::env::temp_dir().join(format!("offload-fcpxml-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let tiny = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/clips/tiny.mov");
        std::fs::copy(&tiny, dir.join("tiny.mov")).unwrap();
        std::fs::write(dir.join("Offload.xml"), b"mine").unwrap();
        let w = write_as(&dir, "Offload", Format::Xmeml).unwrap();
        assert_eq!(w.path, dir.join("Offload-1.xml"));
        assert_eq!((w.clips, w.skipped), (1, 0));
        assert_eq!(std::fs::read(dir.join("Offload.xml")).unwrap(), b"mine", "the person's file is untouched");
        let text = std::fs::read_to_string(&w.path).unwrap();
        assert!(text.contains("<!DOCTYPE xmeml>") && text.contains("<duration>45</duration>"), "{text}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_empty_folder_says_so() {
        let dir = std::env::temp_dir().join(format!("offload-fcpxml-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(write(&dir, "Offload").unwrap_err().contains("no clips"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn resolve_is_looked_for_where_its_installer_puts_it() {
        let win = resolve_candidates("windows", Some(Path::new("D:\\Apps")));
        assert_eq!(win, vec![Path::new("D:\\Apps").join("Blackmagic Design").join("DaVinci Resolve").join("Resolve.exe")]);
        assert_eq!(resolve_candidates("windows", None)[0].file_name().unwrap(), "Resolve.exe");
        assert_eq!(resolve_candidates("linux", None)[0], PathBuf::from("/opt/resolve/bin/resolve"));
        assert!(resolve_candidates("macos", None).is_empty());
    }
}
