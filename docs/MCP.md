# Offload for AI agents (MCP)

`offload-mcp` lets Claude Desktop, Claude Code or any other MCP client ask
Offload what it has copied. It runs on your computer, talks to the client over
stdio, and is read only: it never opens, moves or deletes a clip and never goes
on the network.

| Tool | What it answers |
| --- | --- |
| `list_save_folders` | The folders Offload copies into, and which are plugged in now |
| `copy_summary` | Clips and bytes copied, per camera and per folder |
| `search_clips` | Clips whose name, camera or saved path match every word, up to 200 |

## Build it

From `desktop/src-tauri`:

```
cargo build --release -p offload-mcp
```

The program is `target/release/offload-mcp` (`offload-mcp.exe` on Windows).
It is not bundled inside Offload.app yet.

## Add it to Claude Desktop

Settings → Developer → Edit Config, then add (use the full path to the program):

```
{
  "mcpServers": {
    "offload": { "command": "/full/path/to/offload-mcp" }
  }
}
```

## Add it to Claude Code

```
claude mcp add offload -- /full/path/to/offload-mcp
```

## Where it reads from

The app's data folder (`app.offload.desktop` in Application Support on a Mac,
`%APPDATA%` on Windows, `~/.local/share` on Ubuntu), or the folder in
`OFFLOAD_DATA_DIR` if that is set. Offload can stay open while it runs.
