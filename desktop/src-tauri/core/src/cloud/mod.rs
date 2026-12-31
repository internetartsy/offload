//! Cloud backup (paid plans): after a copy finishes, send chosen files from
//! the save folder on to the person's own cloud. Destinations in `config`,
//! the upload path in `target`, the background batch in `queue`.
//!
//! The local copy is the source of truth: it is only read, never moved or
//! deleted, and only files whose copy finished are offered.

pub mod config;
pub mod discover;
pub mod gdrive;
pub mod ledger;
pub mod queue;
pub mod target;
pub mod throttle;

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
    let digests = save_folder.map(copy_digests).unwrap_or_default();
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
            let mut item = Item::new(Path::new(local), &remote_path(save_folder, Path::new(local)), name, category, size);
            item.sha256 = digests.get(local).cloned();
            Some(item)
        })
        .collect()
}

/// SHA-256 per local file from the copy's own ledger in the save folder
/// (written when the copy was verified), so cloud backup doesn't read big
/// videos a second time just to fingerprint them.
fn copy_digests(save_folder: &Path) -> std::collections::HashMap<String, String> {
    let ledger: Value = std::fs::read(save_folder.join(crate::camera::job::LEDGER))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    ledger
        .as_object()
        .map(|entries| {
            entries
                .values()
                .filter_map(|e| Some((e["local"].as_str()?.to_string(), e["sha256"].as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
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
    pub reason: String,
}

/// Cloud backup is for paid plans: a license token signed by the checkout
/// Worker, checked offline (`crate::license`). Development builds always have
/// it, so the feature can be built and tested without a purchase.
pub fn plan(data_dir: &Path) -> Plan {
    if cfg!(debug_assertions) {
        return Plan { cloud_backup: true, reason: "development build".into() };
    }
    plan_from(crate::license::current(data_dir, crate::license::PUBLIC_KEY, crate::license::now()))
}

/// The plan a license check result gives.
pub fn plan_from(license: Result<crate::license::License, crate::license::LicenseError>) -> Plan {
    match license {
        Ok(l) => Plan { cloud_backup: true, reason: format!("Paid until {}", &l.expires_at[..10.min(l.expires_at.len())]) },
        Err(e) => Plan { cloud_backup: false, reason: e.message() },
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
        // Built component by component, the same way `session` built the
        // snapshot's `local`. `Path::join` does not rewrite separators inside
        // the string it is given, so a single "a/b/c" argument yields mixed
        // separators on Windows and the string compare below misses.
        let pick = root.join("2026-10-12").join("1080p").join("C_1080.MP4").to_string_lossy().into_owned();
        let sel = Selection { files: vec![pick], categories: vec!["4K".into()], ..Default::default() };
        assert_eq!(names(&choose(&snap, &sel)), vec!["C_1080.MP4"]);
    }

    #[test]
    fn only_a_running_license_unlocks_cloud_backup() {
        use crate::license::{License, LicenseError};
        let l = License { key: "OFFL-A".into(), email: "a@b.co".into(), plan: "1y".into(), expires_at: "2027-10-17T00:00:00.000Z".into(), issued_at: String::new(), ..Default::default() };
        assert_eq!(plan_from(Ok(l)), Plan { cloud_backup: true, reason: "Paid until 2027-10-17".into() });
        assert!(!plan_from(Err(LicenseError::Missing)).cloud_backup);
        assert!(plan_from(Err(LicenseError::Expired("2026-01-17".into()))).reason.contains("ended on 2026-01-17"));
    }

    #[test]
    fn development_builds_have_cloud_backup() {
        // Tests are debug builds; release behaviour is the license.json check.
        assert!(plan(Path::new("/nonexistent")).cloud_backup);
    }
}
