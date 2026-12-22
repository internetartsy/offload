//! The server end to end, over an in-memory pipe, against temp save folders.
//! Nothing here reads the person's own data folder.

use std::path::{Path, PathBuf};

use offload_core::camera::job::LEDGER;
use offload_mcp::OffloadServer;
use rmcp::model::CallToolRequestParams;
use rmcp::ServiceExt;
use serde_json::{json, Value};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("offload-mcp-{name}-{}", std::process::id()));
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

/// A data folder whose settings.json saves into `dest` and remembers `recent`.
fn settings(root: &Path, dest: &Path, recent: &[&Path]) -> PathBuf {
    let file = root.join("settings.json");
    let recent: Vec<String> = recent.iter().map(|p| p.display().to_string()).collect();
    std::fs::write(&file, json!({"destination": dest.display().to_string(), "recent": recent}).to_string()).unwrap();
    file
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

async fn call(client: &rmcp::service::RunningService<rmcp::RoleClient, ()>, tool: &str, args: Value) -> Value {
    let mut params = CallToolRequestParams::new(tool.to_string());
    if let Value::Object(map) = args {
        params = params.with_arguments(map);
    }
    let result = client.call_tool(params).await.unwrap();
    let text = result.content[0].as_text().unwrap().text.clone();
    serde_json::from_str(&text).unwrap()
}

#[tokio::test]
async fn lists_folders_sums_and_searches_without_writing() {
    let root = temp("e2e");
    let (a, b) = (root.join("a"), root.join("b"));
    std::fs::create_dir_all(&a).unwrap();
    ledger(&a, &[("Osmo 360|DCIM/DJI_20261201_0001.MP4", 10), ("Pocket 4 Pro|DCIM/DJI_20261203_0003.MP4", 30)]);
    // b is a drive that is not plugged in.
    let file = settings(&root, &a, &[&b]);
    let before = files_in(&a);

    let (server_io, client_io) = tokio::io::duplex(64 * 1024);
    let server = tokio::spawn(async move { OffloadServer::new(file).serve(server_io).await.unwrap().waiting().await });
    let client = ().serve(client_io).await.unwrap();

    let tools: Vec<String> = client.list_all_tools().await.unwrap().into_iter().map(|t| t.name.to_string()).collect();
    assert_eq!(tools.len(), 3, "{tools:?}");
    for name in ["list_save_folders", "copy_summary", "search_clips"] {
        assert!(tools.iter().any(|t| t == name), "{name} missing from {tools:?}");
    }

    let folders = call(&client, "list_save_folders", json!({})).await;
    assert_eq!(folders["folders"][0]["available"], true);
    assert_eq!(folders["folders"][1]["available"], false, "the unplugged drive is listed, not hidden");

    let pocket = call(&client, "search_clips", json!({"query": "pocket 0003"})).await;
    assert_eq!(pocket["total"], 1);
    assert_eq!(pocket["clips"][0]["name"], "DJI_20261203_0003.MP4");
    assert_eq!(pocket["clips"][0]["bytes"], 30);

    let all = call(&client, "search_clips", json!({})).await;
    assert_eq!(all["total"], 2);
    assert_eq!(all["clips"][0]["name"], "DJI_20261203_0003.MP4", "newest name first");

    let summary = call(&client, "copy_summary", json!({})).await;
    assert!(summary.is_object());

    client.cancel().await.unwrap();
    let _ = server.await;
    assert_eq!(files_in(&a), before, "the server wrote nothing into the save folder");
}

#[test]
fn search_caps_results_and_skips_unreadable_ledgers() {
    let root = temp("cap");
    let entries: Vec<(String, u64)> = (0..250).map(|i| (format!("Osmo 360|DCIM/DJI_{i:04}.MP4"), 1)).collect();
    let refs: Vec<(&str, u64)> = entries.iter().map(|(k, b)| (k.as_str(), *b)).collect();
    ledger(&root, &refs);
    let broken = root.join("broken");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join(LEDGER), "not json").unwrap();
    let found = offload_mcp::search(&[(root.display().to_string(), true), (broken.display().to_string(), true)], "");
    assert_eq!(found["total"], 250);
    assert_eq!(found["shown"], offload_mcp::MOST_RESULTS);
}

#[test]
fn data_dir_follows_the_override() {
    // Only checks the override path; never reads the real data folder.
    std::env::set_var("OFFLOAD_DATA_DIR", "/tmp/offload-mcp-override");
    assert_eq!(offload_mcp::data_dir().unwrap(), PathBuf::from("/tmp/offload-mcp-override"));
    std::env::remove_var("OFFLOAD_DATA_DIR");
}
