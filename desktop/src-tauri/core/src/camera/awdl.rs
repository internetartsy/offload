//! "Faster Wi-Fi" (macOS, off unless the person turns it on): keep AWDL, the
//! link AirDrop and Handoff use, down while a copy runs, so it stops taking
//! the radio away from the camera's network.
//!
//! `ifconfig awdl0 down` needs an administrator, and macOS brings AWDL back
//! by itself, so one admin prompt starts a small root loop that keeps it down
//! and brings it up again when the copy ends (the flag file goes) or Offload
//! does (its process goes), crash included. Saying no to the prompt changes
//! nothing and the copy carries on. Not yet measured with a real camera.

use std::path::Path;

use super::wifi::Runner;

/// `argv` is Offload's process id and the flag file; both are quoted by
/// AppleScript, never pasted into the source.
const SCRIPT: [&str; 3] = [
    "on run argv",
    r#"do shell script "(while /bin/kill -0 " & quoted form of (item 1 of argv) & " 2>/dev/null && [ -e " & quoted form of (item 2 of argv) & " ]; do /sbin/ifconfig awdl0 down; /bin/sleep 2; done; /sbin/ifconfig awdl0 up) >/dev/null 2>&1 &" with prompt "Offload wants to pause AirDrop and Handoff while it copies from your camera." with administrator privileges"#,
    "end run",
];

/// Ask for an administrator and keep AWDL down until [`resume`] removes
/// `flag` or process `pid` ends. Blocks while the prompt is open.
pub fn pause(run: &Runner, flag: &Path, pid: u32) -> Result<(), String> {
    std::fs::write(flag, b"").map_err(|e| format!("could not write {}: {e}", flag.display()))?;
    let pid = pid.to_string();
    let path = flag.to_string_lossy();
    let cmd = ["/usr/bin/osascript", "-e", SCRIPT[0], "-e", SCRIPT[1], "-e", SCRIPT[2], &pid, &path];
    match run(&cmd) {
        Ok(out) if out.ok => Ok(()),
        failed => {
            resume(flag);
            Err(match failed {
                Ok(out) => out.stderr.trim().to_string(),
                Err(e) => e.to_string(),
            })
        }
    }
}

/// Let AWDL come back: the root loop sees the flag gone within two seconds.
pub fn resume(flag: &Path) {
    let _ = std::fs::remove_file(flag);
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::super::wifi::Output;
    use super::*;

    #[test]
    fn the_flag_stays_while_paused_and_goes_on_resume_or_refusal() {
        let dir = std::env::temp_dir().join(format!("offload-awdl {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let flag = dir.join("flag");
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let record = seen.clone();
        let allowed = move |cmd: &[&str]| {
            *record.lock().unwrap() = cmd.iter().map(|s| s.to_string()).collect();
            Ok(Output { ok: true, ..Output::default() })
        };
        pause(&allowed, &flag, 42).unwrap();
        assert!(flag.exists());
        let cmd = seen.lock().unwrap().clone();
        assert_eq!(cmd[0], "/usr/bin/osascript");
        assert!(cmd.iter().any(|a| a.contains("with administrator privileges")));
        // The pid and path are arguments, not part of the script.
        assert_eq!(cmd[cmd.len() - 2..], ["42".to_string(), flag.to_string_lossy().into_owned()]);
        resume(&flag);
        assert!(!flag.exists());

        let refused = |_: &[&str]| Ok(Output { ok: false, stderr: "User canceled. (-128)\n".into(), ..Output::default() });
        assert_eq!(pause(&refused, &flag, 42).unwrap_err(), "User canceled. (-128)");
        assert!(!flag.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
