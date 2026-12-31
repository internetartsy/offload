//! Near-duplicate photos in a save folder: bursts, or the same shot copied
//! from two cards, so the person can pick the keeper.
//!
//! Each JPG gets a perceptual hash (image_hasher, gradient hash), and photos
//! whose hashes differ by at most a few bits are put in one group. Read only:
//! it decodes the photos and nothing else. Never deletes, moves or renames a
//! file; choosing what to keep is the person's.
//!
//! Videos are not compared yet: Offload has no video frame reader.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use image_hasher::{HashAlg, HasherConfig, ImageHash};
use rayon::prelude::*;
use serde_json::{json, Value};

/// Hash bits that may differ for two photos to count as near-duplicates,
/// out of 64. 0 is the same picture; small numbers are the same scene.
pub const DEFAULT_DISTANCE: u32 = 6;

/// The most photos one look compares, so a huge folder still answers quickly.
pub const MOST_PHOTOS: usize = 5000;

/// A JPG bigger than this is skipped rather than decoded.
const LARGEST_PHOTO: u64 = 80 * 1024 * 1024;

fn is_photo(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"))
}

/// The JPGs in `folder` and its sub-folders, sorted by path, at most
/// `MOST_PHOTOS`. Hidden files (the ledger, `._` files) are left out.
pub(crate) fn photos(folder: &Path) -> (Vec<PathBuf>, usize) {
    let mut found: Vec<PathBuf> = walkdir::WalkDir::new(folder)
        .into_iter()
        .filter_entry(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && is_photo(e.path()))
        .filter(|e| e.metadata().map(|m| m.len() <= LARGEST_PHOTO).unwrap_or(false))
        .map(|e| e.into_path())
        .collect();
    found.sort();
    let total = found.len();
    found.truncate(MOST_PHOTOS);
    (found, total)
}

fn hash(path: &Path) -> Option<ImageHash> {
    let img = image::open(path).ok()?;
    Some(HasherConfig::new().hash_alg(HashAlg::Gradient).hash_size(8, 8).to_hasher().hash_image(&img))
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Groups of near-duplicate photos in `folder` (two or more photos each),
/// each group sorted by path, the groups by their first path.
pub fn find(folder: &Path, max_distance: u32) -> Value {
    let (paths, total) = photos(folder);
    let hashes: Vec<Option<ImageHash>> = paths.par_iter().map(|p| hash(p)).collect();
    let unreadable = hashes.iter().filter(|h| h.is_none()).count();

    let mut parent: Vec<usize> = (0..paths.len()).collect();
    for (i, a) in hashes.iter().enumerate() {
        let Some(a) = a else { continue };
        for (j, b) in hashes.iter().enumerate().skip(i + 1) {
            let Some(b) = b else { continue };
            if a.dist(b) <= max_distance {
                let (ri, rj) = (root(&mut parent, i), root(&mut parent, j));
                if ri != rj {
                    parent[rj] = ri;
                }
            }
        }
    }

    let mut groups: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (i, (path, h)) in paths.iter().zip(&hashes).enumerate() {
        if h.is_some() {
            let r = root(&mut parent, i);
            groups.entry(r).or_default().push(path.to_string_lossy().into_owned());
        }
    }
    let mut groups: Vec<Vec<String>> = groups.into_values().filter(|g| g.len() > 1).collect();
    for g in &mut groups {
        g.sort();
    }
    groups.sort();
    json!({
        "photos": total,
        "compared": paths.len() - unreadable,
        "unreadable": unreadable,
        "groups": groups,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("offload-similar-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A left-to-right gradient, brightened by `lift`.
    fn gradient(path: &Path, lift: u8) {
        let img = ImageBuffer::from_fn(160, 120, |x, _| {
            let v = ((x * 255 / 159) as u8).saturating_add(lift);
            Rgb([v, v, v])
        });
        img.save(path).unwrap();
    }

    fn checkerboard(path: &Path) {
        let img = ImageBuffer::from_fn(160, 120, |x, y| if (x / 20 + y / 20) % 2 == 0 { Rgb([255u8, 255, 255]) } else { Rgb([0, 0, 0]) });
        img.save(path).unwrap();
    }

    fn listing(dir: &Path) -> Vec<(String, u64)> {
        let mut v: Vec<(String, u64)> = walkdir::WalkDir::new(dir)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_file())
            .map(|e| (e.path().to_string_lossy().into_owned(), e.metadata().unwrap().len()))
            .collect();
        v.sort();
        v
    }

    #[test]
    fn groups_a_burst_and_leaves_a_different_shot_out() {
        let dir = temp("burst");
        std::fs::create_dir_all(dir.join("DCIM")).unwrap();
        gradient(&dir.join("DCIM/DJI_0001.JPG"), 0);
        gradient(&dir.join("DCIM/DJI_0002.jpg"), 6);
        checkerboard(&dir.join("DCIM/DJI_0003.JPG"));
        std::fs::write(dir.join("DCIM/DJI_0004.MP4"), b"not a photo").unwrap();
        std::fs::write(dir.join(".osmorelay-copied.json"), b"{}").unwrap();
        let before = listing(&dir);

        let found = find(&dir, DEFAULT_DISTANCE);
        assert_eq!(found["photos"], 3, "the clip and the ledger are not photos");
        assert_eq!(found["groups"].as_array().unwrap().len(), 1, "{found}");
        let group: Vec<&str> = found["groups"][0].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert!(group[0].ends_with("DJI_0001.JPG") && group[1].ends_with("DJI_0002.jpg"), "{group:?}");
        assert_eq!(listing(&dir), before, "nothing in the save folder changed");
    }

    #[test]
    fn a_broken_jpg_is_counted_not_a_crash() {
        let dir = temp("broken");
        std::fs::write(dir.join("BAD.JPG"), b"not really a jpeg").unwrap();
        gradient(&dir.join("GOOD.JPG"), 0);
        let found = find(&dir, DEFAULT_DISTANCE);
        assert_eq!(found["unreadable"], 1);
        assert_eq!(found["compared"], 1);
        assert_eq!(found["groups"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn an_empty_or_missing_folder_has_no_groups() {
        let dir = temp("empty");
        assert_eq!(find(&dir, DEFAULT_DISTANCE)["photos"], 0);
        assert_eq!(find(&dir.join("not-there"), DEFAULT_DISTANCE)["groups"].as_array().unwrap().len(), 0);
    }
}
