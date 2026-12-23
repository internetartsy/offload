//! Offload's copy history for Claude and other AI agents, over the Model
//! Context Protocol (MCP) on stdio.
//!
//! Read only, by design: the server reads `settings.json` in the app's data
//! folder for the save folders, and each save folder's ledger for what was
//! copied. It never opens a clip, never writes a file, never talks to a
//! camera and never goes on the network. It does not open the app's
//! `history.redb` index either, because redb allows one open handle per file
//! and the app may be holding it.

use std::path::{Path, PathBuf};

use offload_core::camera::history::{self, read_ledger, Ledger};
use offload_core::camera::places::Places;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{tool, tool_handler, tool_router, ServerHandler};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

/// The bundle id the app's data folder is named after (`tauri.conf.json`).
pub const BUNDLE_ID: &str = "app.offload.desktop";

/// The most clips one search returns, the same cap as Find a clip in the app.
pub const MOST_RESULTS: usize = 200;

/// The app's data folder on this computer: `OFFLOAD_DATA_DIR` if set,
/// otherwise the folder Tauri's `app_data_dir` gives the app.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("OFFLOAD_DATA_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    dirs::data_dir().map(|d| d.join(BUNDLE_ID))
}

/// Every clip in the ledgers of `folders` whose file name, camera or saved
/// path contains every word of `query` (case ignored), newest name first.
pub fn search(folders: &[(String, bool)], query: &str) -> Value {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut rows = Vec::new();
    for (folder, available) in folders {
        if !available {
            continue;
        }
        let Ledger::Entries(entries) = read_ledger(Path::new(folder)) else { continue };
        for (key, entry) in &entries {
            let (camera, remote) = key.split_once('|').unwrap_or(("Unknown camera", key.as_str()));
            let local = entry.get("local").and_then(Value::as_str).unwrap_or("");
            let hay = format!("{remote} {camera} {local}").to_lowercase();
            if !words.iter().all(|w| hay.contains(w.as_str())) {
                continue;
            }
            rows.push(json!({
                "name": remote.rsplit('/').next().unwrap_or(remote),
                "camera": camera,
                "on_camera": remote,
                "saved_at": local,
                "bytes": entry.get("bytes").and_then(Value::as_u64).unwrap_or(0),
                "folder": folder,
            }));
        }
    }
    let total = rows.len();
    rows.sort_by(|a, b| b["name"].as_str().cmp(&a["name"].as_str()));
    rows.truncate(MOST_RESULTS);
    json!({"total": total, "shown": rows.len(), "clips": rows})
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchRequest {
    /// Words to look for in the clip's file name, camera or saved path, such
    /// as "pocket 20261203". Every word must match. Empty lists every clip.
    #[serde(default)]
    pub query: String,
}

#[derive(Debug, Clone)]
pub struct OffloadServer {
    settings: PathBuf,
    tool_router: ToolRouter<Self>,
}

#[tool_router(router = tool_router)]
impl OffloadServer {
    /// A server that reads the save folders from `settings` (the app's
    /// `settings.json`, which may not exist yet).
    pub fn new(settings: PathBuf) -> Self {
        Self { settings, tool_router: Self::tool_router() }
    }

    fn folders(&self) -> Vec<(String, bool)> {
        Places::new(self.settings.clone()).history_folders()
    }

    /// The save folders Offload copies into, and whether each one can be read
    /// right now (a folder on an unplugged drive can't).
    #[tool(name = "list_save_folders")]
    pub async fn list_save_folders(&self) -> Result<String, String> {
        let rows: Vec<Value> = self.folders().into_iter().map(|(path, available)| json!({"path": path, "available": available})).collect();
        Ok(json!({"folders": rows}).to_string())
    }

    /// Totals of what Offload has copied: clips and bytes, per camera and per
    /// save folder, from each folder's copy ledger.
    #[tool(name = "copy_summary")]
    pub async fn copy_summary(&self) -> Result<String, String> {
        Ok(history::summarise(&self.folders()).to_string())
    }

    /// Find copied clips by file name, camera or saved path. Returns up to 200
    /// clips, newest file name first, with where each one was saved and its size.
    #[tool(name = "search_clips")]
    pub async fn search_clips(&self, Parameters(SearchRequest { query }): Parameters<SearchRequest>) -> Result<String, String> {
        Ok(search(&self.folders(), &query).to_string())
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for OffloadServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("offload", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Offload copies footage from action cameras to this computer. These tools read what it has \
                 copied, from the copy ledger in each save folder. They are read only: they never open, move \
                 or delete a clip.",
            )
    }
}
