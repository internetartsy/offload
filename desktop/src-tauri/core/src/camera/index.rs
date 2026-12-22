//! A searchable index of every clip Offload has copied, kept in one redb file
//! in the app's data folder (`history.redb`).
//!
//! The ledger in each save folder (`.osmorelay-copied.json`) stays the record;
//! this is a copy of it that outlives an unplugged drive. Each refresh replaces
//! a reachable folder's rows with what its ledger says now, and leaves the rows
//! of a folder that can't be reached as they were, so a clip on a shuttle SSD
//! sitting in a drawer can still be found. Nothing here touches the clips.

use std::path::Path;

use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};
use serde_json::{json, Value};

use super::history::{read_ledger, Ledger};

/// Key: `folder` + `\u{1f}` + the ledger key (`"Camera|remote/path"`).
/// Value: `{"folder", "camera", "remote", "local", "bytes"}` as JSON.
const CLIPS: TableDefinition<&str, &str> = TableDefinition::new("clips");
const SEP: char = '\u{1f}';

/// The most rows one search returns, so a one-letter search stays quick to show.
pub const MOST_RESULTS: usize = 200;

pub struct Index {
    db: Database,
}

fn err(e: impl std::fmt::Display) -> String {
    format!("The copy history index could not be read: {e}")
}

impl Index {
    /// Open (or create) the index at `path`.
    pub fn open(path: &Path) -> Result<Self, String> {
        let db = Database::create(path).map_err(err)?;
        let txn = db.begin_write().map_err(err)?;
        txn.open_table(CLIPS).map_err(err)?;
        txn.commit().map_err(err)?;
        Ok(Self { db })
    }

    /// Bring the index up to date with the ledgers of `folders` (path,
    /// reachable now). An unreadable ledger leaves that folder's rows alone.
    pub fn refresh(&self, folders: &[(String, bool)]) -> Result<(), String> {
        let txn = self.db.begin_write().map_err(err)?;
        {
            let mut table = txn.open_table(CLIPS).map_err(err)?;
            for (folder, available) in folders {
                if !available {
                    continue;
                }
                let entries = match read_ledger(Path::new(folder)) {
                    Ledger::Entries(map) => map,
                    Ledger::Empty => Default::default(),
                    Ledger::Unreadable => continue,
                };
                let prefix = format!("{folder}{SEP}");
                table.retain(|k, _| !k.starts_with(&prefix)).map_err(err)?;
                for (key, entry) in &entries {
                    let (camera, remote) = key.split_once('|').unwrap_or(("Unknown camera", key.as_str()));
                    let row = json!({
                        "folder": folder,
                        "camera": camera,
                        "remote": remote,
                        "local": entry.get("local").and_then(Value::as_str).unwrap_or(""),
                        "bytes": entry.get("bytes").and_then(Value::as_u64).unwrap_or(0),
                    });
                    table.insert(format!("{prefix}{key}").as_str(), row.to_string().as_str()).map_err(err)?;
                }
            }
        }
        txn.commit().map_err(err)
    }

    /// Clips whose file name, camera or saved path contains every word of
    /// `query` (case ignored), newest file name first. `reachable` marks
    /// which folders are plugged in now, so the screen can say which aren't.
    pub fn search(&self, query: &str, reachable: &[(String, bool)]) -> Result<Value, String> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let txn = self.db.begin_read().map_err(err)?;
        let table = txn.open_table(CLIPS).map_err(err)?;
        let mut rows = Vec::new();
        let mut total = 0usize;
        // How many saved copies each clip (file name and size) has, in any
        // folder: the same clip copied from another card, or twice.
        let mut copies: std::collections::HashMap<(String, u64), usize> = Default::default();
        for item in table.iter().map_err(err)? {
            let (_, v) = item.map_err(err)?;
            let Ok(mut row) = serde_json::from_str::<Value>(v.value()) else { continue };
            let name = row["remote"].as_str().unwrap_or("").rsplit('/').next().unwrap_or("").to_string();
            *copies.entry((name.to_lowercase(), row["bytes"].as_u64().unwrap_or(0))).or_default() += 1;
            row["name"] = json!(name);
            let hay = format!(
                "{} {} {}",
                row["remote"].as_str().unwrap_or(""),
                row["camera"].as_str().unwrap_or(""),
                row["local"].as_str().unwrap_or("")
            )
            .to_lowercase();
            if !words.iter().all(|w| hay.contains(w.as_str())) {
                continue;
            }
            total += 1;
            let folder = row["folder"].as_str().unwrap_or("");
            row["available"] = json!(reachable.iter().any(|(p, ok)| p == folder && *ok));
            rows.push(row);
        }
        for row in &mut rows {
            let key = (row["name"].as_str().unwrap_or("").to_lowercase(), row["bytes"].as_u64().unwrap_or(0));
            row["copies"] = json!(copies.get(&key).copied().unwrap_or(1));
        }
        rows.sort_by(|a, b| b["name"].as_str().cmp(&a["name"].as_str()));
        rows.truncate(MOST_RESULTS);
        Ok(json!({"total": total, "clips": rows}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::job::LEDGER;
    use std::path::PathBuf;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("offload-index-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn ledger(dir: &Path, entries: &[(&str, u64)]) {
        let map: serde_json::Map<String, Value> = entries
            .iter()
            .map(|(k, b)| (k.to_string(), json!({"local": format!("{}/{}", dir.display(), k.rsplit('/').next().unwrap()), "bytes": b})))
            .collect();
        std::fs::write(dir.join(LEDGER), Value::Object(map).to_string()).unwrap();
    }

    fn here(dir: &Path, ok: bool) -> (String, bool) {
        (dir.to_string_lossy().into_owned(), ok)
    }

    #[test]
    fn finds_clips_by_every_word_and_keeps_an_unplugged_drive() {
        let root = temp("search");
        let (a, b) = (root.join("a"), root.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        ledger(&a, &[("Osmo 360|DCIM/DJI_20261201_0001.MP4", 10), ("Osmo 360|DCIM/DJI_20261202_0002.MP4", 20)]);
        ledger(&b, &[("Pocket 4 Pro|DCIM/DJI_20261203_0003.MP4", 30)]);
        let index = Index::open(&root.join("history.redb")).unwrap();
        index.refresh(&[here(&a, true), here(&b, true)]).unwrap();

        let all = index.search("", &[here(&a, true), here(&b, true)]).unwrap();
        assert_eq!(all["total"], 3);
        assert_eq!(all["clips"][0]["name"], "DJI_20261203_0003.MP4", "newest name first");

        let osmo = index.search("osmo 0002", &[]).unwrap();
        assert_eq!(osmo["total"], 1);
        assert_eq!(osmo["clips"][0]["bytes"], 20);

        // Drive b is unplugged: its rows stay, marked not reachable.
        std::fs::remove_dir_all(&b).unwrap();
        index.refresh(&[here(&a, true), here(&b, false)]).unwrap();
        let pocket = index.search("pocket", &[here(&a, true), here(&b, false)]).unwrap();
        assert_eq!(pocket["total"], 1);
        assert_eq!(pocket["clips"][0]["available"], false);
    }

    #[test]
    fn a_reachable_folder_is_replaced_by_its_ledger() {
        let root = temp("replace");
        ledger(&root, &[("Osmo 360|DCIM/A.MP4", 1), ("Osmo 360|DCIM/B.MP4", 2)]);
        let index = Index::open(&root.join("history.redb")).unwrap();
        index.refresh(&[here(&root, true)]).unwrap();
        ledger(&root, &[("Osmo 360|DCIM/B.MP4", 2)]);
        index.refresh(&[here(&root, true)]).unwrap();
        assert_eq!(index.search("", &[]).unwrap()["total"], 1);

        // A broken ledger keeps the last good rows rather than emptying them.
        std::fs::write(root.join(LEDGER), "not json").unwrap();
        index.refresh(&[here(&root, true)]).unwrap();
        assert_eq!(index.search("", &[]).unwrap()["total"], 1);
    }

    #[test]
    fn counts_copies_of_one_clip_across_folders() {
        let root = temp("copies");
        let (a, b) = (root.join("a"), root.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        ledger(&a, &[("Osmo 360|DCIM/DJI_0001.MP4", 50)]);
        ledger(&b, &[("Osmo 360|SD2/DJI_0001.MP4", 50), ("Osmo 360|SD2/DJI_0002.MP4", 50)]);
        let index = Index::open(&root.join("history.redb")).unwrap();
        index.refresh(&[here(&a, true), here(&b, true)]).unwrap();
        let found = index.search("0001", &[]).unwrap();
        assert_eq!(found["total"], 2);
        assert_eq!(found["clips"][0]["copies"], 2);
        let other = index.search("0002", &[]).unwrap();
        assert_eq!(other["clips"][0]["copies"], 1, "same size, different name is a different clip");
    }
}
