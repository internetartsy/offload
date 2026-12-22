//! `offload-mcp`: Offload's copy history over MCP on stdio, for Claude
//! Desktop, Claude Code or any other MCP client. Read only.
//!
//! The client starts it; it reads the app's data folder (or `OFFLOAD_DATA_DIR`).

use rmcp::{transport::stdio, ServiceExt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(dir) = offload_mcp::data_dir() else {
        return Err("Offload's data folder could not be found on this computer. Set OFFLOAD_DATA_DIR.".into());
    };
    let server = offload_mcp::OffloadServer::new(dir.join("settings.json"));
    // stdout carries the protocol, so nothing else may print to it.
    server.serve(stdio()).await?.waiting().await?;
    Ok(())
}
