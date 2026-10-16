//! Cloud backup (paid plans): after a copy finishes, send chosen files from
//! the save folder on to the person's own cloud. Destinations in `config`,
//! the upload path in `target`, the background batch in `queue`.
//!
//! The local copy is the source of truth: it is only read, never moved or
//! deleted, and only files whose copy finished are offered.

pub mod config;
pub mod queue;
pub mod target;

use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use queue::Item;

/// What to upload from a finished copy. Empty `files` and `categories` mean
/// the whole session.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Selection {
    /// Exact files, by their local path. Wins over the filters when given.
    #[serde(default)]
    pub files: Vec<String>,
    /// Quality categories as the file list shows them (e.g. "4K", "1080p").
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub slow_motion_only: bool,
}

/// The files a finished copy can offer for upload, as batch items. Reads the
/// transfer's snapshot: only files whose copy finished (`done`) and that are
/// still on disk; the remote path mirrors the save folder's layout.
pub fn choose(snapshot: &Value, selection: &Selection) -> Vec<Item> {
    let save_folder = snapshot["destination"].as_str().map(Path::new);
    let files = snapshot["files"].as_array().cloned().unwrap_or_default();
    files
        .iter()
        .filter(|f| f["status"] == "done")
        .filter_map(|f| {
            let local = f["local"].as_str()?;
            let category = f["category"].as_str().unwrap_or("");
            let slow = f["slow_motion"].as_bool().unwrap_or(false);
            let picked = if !selection.files.is_empty() {
                selection.files.iter().any(|p| p == local)
            } else {
                (selection.categories.is_empty() || selection.categories.iter().any(|c| c == category)) && (!selection.slow_motion_only || slow)
            };
            if !picked {
                return None;
            }
            let size = std::fs::metadata(local).ok()?.len();
            let name = f["name"].as_str().unwrap_or("");
            Some(Item::new(Path::new(local), &remote_path(save_folder, Path::new(local)), name, category, size))
        })
        .collect()
}

/// `local`'s path inside the save folder, with `/` separators, so the cloud
/// mirrors the folders on disk (date and quality folders included).
pub fn remote_path(save_folder: Option<&Path>, local: &Path) -> String {
    let rel = save_folder.and_then(|root| local.strip_prefix(root).ok()).unwrap_or_else(|| Path::new(local.file_name().unwrap_or_default()));
    rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

/// Whether this install may use cloud backup, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub cloud_backup: bool,
    pub reason: &'static str,
}

/// Cloud backup is for paid plans. Development builds always have it, so the
/// feature can be built and tested. Release builds read `<data>/license.json`
/// for now: a placeholder until step 3 replaces it with a signed licence
/// checked against the payment service.
pub fn plan(data_dir: &Path) -> Plan {
    if cfg!(debug_assertions) {
        return Plan { cloud_backup: true, reason: "development build" };
    }
    let paid = std::fs::read(data_dir.join("license.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .is_some_and(|v| v["plan"] == "paid");
    if paid {
        Plan { cloud_backup: true, reason: "paid plan" }
    } else {
        Plan { cloud_backup: false, reason: "Cloud backup is part of the paid plans." }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn session(name: &str) -> (std::path::PathBuf, Value) {
        let root = std::env::temp_dir().join(format!("offload-cloud-choose-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut files = Vec::new();
        for (name, category, slow, status) in [
            ("A_4K.MP4", "4K", false, "done"),
            ("B_4K_SLOW.MP4", "4K", true, "done"),
            ("C_1080.MP4", "1080p", false, "done"),
            ("D_FAILED.MP4", "4K", false, "error"),
        ] {
            let dir = root.join("2026-10-12").join(category);
            std::fs::create_dir_all(&dir).unwrap();
            let local = dir.join(name);
            std::fs::write(&local, b"clip").unwrap();
            files.push(json!({"name": name, "category": category, "slow_motion": slow, "status": status, "local": local}));
        }
        let snap = json!({"destination": root, "files": files});
        (root, snap)
    }

    fn names(items: &[Item]) -> Vec<&str> {
        items.iter().map(|i| i.name.as_str()).collect()
    }

    #[test]
    fn whole_session_offers_only_finished_copies() {
        let (_, snap) = session("all");
        let items = choose(&snap, &Selection::default());
        assert_eq!(names(&items), vec!["A_4K.MP4", "B_4K_SLOW.MP4", "C_1080.MP4"]);
        assert_eq!(items[0].remote, "2026-10-12/4K/A_4K.MP4");
        assert_eq!(items[0].size, 4);
    }

    #[test]
    fn filters_by_category_and_slow_motion() {
        let (_, snap) = session("filters");
        let four_k_slow = Selection { categories: vec!["4K".into()], slow_motion_only: true, ..Default::default() };
        assert_eq!(names(&choose(&snap, &four_k_slow)), vec!["B_4K_SLOW.MP4"]);
        let hd = Selection { categories: vec!["1080p".into()], ..Default::default() };
        assert_eq!(names(&choose(&snap, &hd)), vec!["C_1080.MP4"]);
    }

    #[test]
    fn exact_files_win_over_filters() {
        let (root, snap) = session("exact");
        let pick = root.join("2026-10-12/1080p/C_1080.MP4").to_string_lossy().into_owned();
        let sel = Selection { files: vec![pick], categories: vec!["4K".into()], ..Default::default() };
        assert_eq!(names(&choose(&snap, &sel)), vec!["C_1080.MP4"]);
    }

    #[test]
    fn development_builds_have_cloud_backup() {
        // Tests are debug builds; release behaviour is the license.json check.
        assert!(plan(Path::new("/nonexistent")).cloud_backup);
    }
}
