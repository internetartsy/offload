//! Checks a path the window hands back before the app reads a saved file:
//! it must be a finished video (or, for the photo viewer, a photo the window
//! can show) inside one of the person's save folders. Used for the clip
//! preview and photo viewer (the only files the window may load), the
//! waveform, and saving a .gpx beside a clip.

use std::path::{Path, PathBuf};

use super::telemetry::VIDEO;

/// The canonical path of `path` if it is a finished video file inside one of
/// `folders`; an error saying why not otherwise. Reads nothing but metadata.
pub fn saved_clip(folders: &[PathBuf], path: &Path) -> Result<PathBuf, String> {
    saved_file(folders, path, &VIDEO, "Only video clips can be opened here.")
}

/// Photo types every webview can show. DNG and HEIC are left to the
/// person's own photo app.
pub const VIEWABLE_PHOTO: [&str; 3] = ["jpg", "jpeg", "png"];

/// The canonical path of `path` if it is a JPEG or PNG inside one of
/// `folders`, for the photo viewer.
pub fn saved_photo(folders: &[PathBuf], path: &Path) -> Result<PathBuf, String> {
    saved_file(folders, path, &VIEWABLE_PHOTO, "Only JPEG and PNG photos can be opened here.")
}

/// Every file a person may drag out of Offload: a clip, or a photo of any
/// kind the camera makes.
pub const DRAGGABLE: [&str; 9] = ["mp4", "mov", "insv", "360", "osv", "jpg", "jpeg", "dng", "heic"];

/// The canonical path of `path` if it is a clip or photo inside one of
/// `folders`, for dragging out to another app.
pub fn saved_media(folders: &[PathBuf], path: &Path) -> Result<PathBuf, String> {
    saved_file(folders, path, &DRAGGABLE, "Only clips and photos can be dragged out.")
}

fn saved_file(folders: &[PathBuf], path: &Path, exts: &[&str], wrong_kind: &str) -> Result<PathBuf, String> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name.ends_with(".part") || name.starts_with('.') {
        return Err("That file is still being copied.".into());
    }
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
    if !ext.as_deref().is_some_and(|e| exts.contains(&e)) {
        return Err(wrong_kind.into());
    }
    let real = std::fs::canonicalize(path).map_err(|_| format!("{} is no longer there.", path.display()))?;
    if !real.is_file() {
        return Err(format!("{} is not a file.", path.display()));
    }
    let inside = folders.iter().filter_map(|f| std::fs::canonicalize(f).ok()).any(|f| real.starts_with(&f) && real != f);
    if !inside {
        return Err("Only files in your save folders can be opened here.".into());
    }
    Ok(real)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("offload-saved-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let save = root.join("Offload");
        std::fs::create_dir_all(save.join("2026-12-20")).unwrap();
        (root, save)
    }

    #[test]
    fn a_clip_in_a_save_folder_is_allowed() {
        let (root, save) = tree("ok");
        let clip = save.join("2026-12-20").join("DJI_0001.MP4");
        std::fs::write(&clip, b"x").unwrap();
        assert_eq!(saved_clip(&[save.clone()], &clip).unwrap(), std::fs::canonicalize(&clip).unwrap());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn anything_outside_the_save_folders_is_refused() {
        let (root, save) = tree("outside");
        let other = root.join("Elsewhere.mp4");
        std::fs::write(&other, b"x").unwrap();
        assert!(saved_clip(&[save.clone()], &other).is_err());
        // A path that climbs out with .. is judged by where it really lands.
        let sneaky = save.join("2026-12-20").join("..").join("..").join("Elsewhere.mp4");
        assert!(saved_clip(&[save], &sneaky).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn unfinished_hidden_or_non_video_files_are_refused() {
        let (root, save) = tree("kinds");
        for name in ["DJI_0002.MP4.part", ".DJI_0003.MP4", "notes.txt"] {
            let p = save.join(name);
            std::fs::write(&p, b"x").unwrap();
            assert!(saved_clip(&[save.clone()], &p).is_err(), "{name}");
        }
        assert!(saved_clip(&[save.clone()], &save.join("missing.mp4")).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_photo_viewer_takes_jpeg_and_png_from_a_save_folder_only() {
        let (root, save) = tree("photos");
        let jpg = save.join("2026-12-20").join("DJI_0004.JPG");
        std::fs::write(&jpg, b"x").unwrap();
        assert_eq!(saved_photo(&[save.clone()], &jpg).unwrap(), std::fs::canonicalize(&jpg).unwrap());
        for name in ["DJI_0005.DNG", "DJI_0006.MP4", "DJI_0007.JPG.part"] {
            let p = save.join(name);
            std::fs::write(&p, b"x").unwrap();
            assert!(saved_photo(&[save.clone()], &p).is_err(), "{name}");
        }
        let outside = root.join("Elsewhere.jpg");
        std::fs::write(&outside, b"x").unwrap();
        assert!(saved_photo(&[save], &outside).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn clips_and_every_photo_kind_can_be_dragged_out_but_nothing_else() {
        let (root, save) = tree("drag");
        for name in ["DJI_0008.MP4", "DJI_0009.DNG", "DJI_0010.HEIC"] {
            let p = save.join(name);
            std::fs::write(&p, b"x").unwrap();
            assert!(saved_media(&[save.clone()], &p).is_ok(), "{name}");
        }
        for name in ["notes.txt", "DJI_0011.MP4.part"] {
            let p = save.join(name);
            std::fs::write(&p, b"x").unwrap();
            assert!(saved_media(&[save.clone()], &p).is_err(), "{name}");
        }
        let _ = std::fs::remove_dir_all(root);
    }
}
