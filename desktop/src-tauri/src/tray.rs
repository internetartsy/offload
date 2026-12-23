//! The menu bar icon (the system tray on Windows and Ubuntu): a line saying
//! what the camera is doing, Find my camera, Open save folder and Quit.
//! Closing the window still quits Offload, and the icon goes with it.

use std::sync::Mutex;

use serde_json::Value;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_opener::OpenerExt;

/// The menu's first line, kept so it can be rewritten as things change.
struct StatusLine(MenuItem<Wry>);

const IDLE: &str = "No camera connected";

/// Put the icon up. The status line is greyed out: it says, it doesn't do.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "status", IDLE, false, None::<&str>)?;
    let find = MenuItem::with_id(app, "find", "Find my camera", true, None::<&str>)?;
    let folder = MenuItem::with_id(app, "folder", "Open save folder", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Offload", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&status, &PredefinedMenuItem::separator(app)?, &find, &folder, &PredefinedMenuItem::separator(app)?, &quit])?;
    let mut tray = TrayIconBuilder::with_id("offload").menu(&menu).tooltip("Offload").on_menu_event(|app, event| match event.id().as_ref() {
        "find" => {
            crate::show_main(app);
            let _ = app.emit("offload://find-camera", ());
        }
        "folder" => open_save_folder(app),
        "quit" => app.exit(0),
        _ => {}
    });
    // macOS draws a template image in the menu bar's own colour, light or
    // dark; elsewhere the tray shows the app's icon.
    if cfg!(target_os = "macos") {
        tray = tray.icon(template_icon()).icon_as_template(true);
    } else if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(StatusLine(status));
    Ok(())
}

fn open_save_folder(app: &AppHandle) {
    let folder = app.state::<Mutex<crate::AppState>>().lock().unwrap().places.ensure();
    let opened = folder.map_err(|e| e.to_string()).and_then(|dir| app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| e.to_string()));
    if let Err(e) = opened {
        log::warn!("menu bar: can't open the save folder: {e}");
    }
}

/// Rewrite the status line; a no-op where there is no icon.
pub fn set_status(app: &AppHandle, text: &str) {
    if let Some(line) = app.try_state::<StatusLine>() {
        if line.0.text().is_ok_and(|now| now != text) {
            let _ = line.0.set_text(text);
        }
    }
}

/// The app's mark as a menu bar template: a rounded square with its record
/// dot cut out. Only the alpha channel matters to macOS.
fn template_icon() -> Image<'static> {
    const SIZE: u32 = 44;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            // Distance outside a 36×36 square with 10px corners, centred.
            let dx = ((px - 22.0).abs() - 8.0).max(0.0);
            let dy = ((py - 22.0).abs() - 8.0).max(0.0);
            let square = (10.5 - dx.hypot(dy)).clamp(0.0, 1.0);
            let dot = (6.5 - (px - 29.0).hypot(py - 15.0)).clamp(0.0, 1.0);
            rgba.extend([0, 0, 0, (square * (1.0 - dot) * 255.0).round() as u8]);
        }
    }
    Image::new_owned(rgba, SIZE, SIZE)
}

/// The status line for a job's snapshot (`Offload::snapshot`).
pub fn job_status(snap: &Value) -> String {
    let camera = snap["camera"]["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("camera");
    let total = |key: &str| snap["totals"][key].as_u64().unwrap_or(0);
    let percent = total("received").saturating_mul(100).checked_div(total("bytes")).unwrap_or(0).min(100);
    match snap["phase"].as_str().unwrap_or("idle") {
        "starting" | "pairing" => format!("Connecting to {camera}…"),
        "approve" => "Approve on the camera's screen".into(),
        "joining" => "Joining the camera's Wi-Fi…".into(),
        "listing" => format!("Reading {camera}'s card…"),
        "choosing" => "Choose clips in Offload".into(),
        "copying" if snap["paused"] == true => format!("Copy paused at {percent}%"),
        "copying" => format!("Copying {} of {} · {percent}%", (total("copied") + 1).min(total("new")), total("new")),
        "done" if total("failed") > 0 => "Copy finished with problems".into(),
        "done" => "Copy finished".into(),
        "error" => "Copy stopped".into(),
        "cancelled" => "Copy cancelled".into(),
        _ => IDLE.into(),
    }
}

/// The status line after a search for cameras; `names` are those found.
pub fn scan_status(names: &[&str], failed: bool) -> String {
    match names {
        _ if failed => "Couldn't search for cameras".into(),
        [] => "No camera found".into(),
        [one] => format!("{one} found"),
        many => format!("{} cameras found", many.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn snap(phase: &str, paused: bool, copied: u64, failed: u64) -> Value {
        json!({"phase": phase, "paused": paused, "camera": {"name": "Osmo Pocket 3"}, "totals": {"new": 12, "copied": copied, "failed": failed, "bytes": 200, "received": 90}})
    }

    #[test]
    fn the_status_line_follows_the_copy() {
        assert_eq!(job_status(&json!({"phase": "idle"})), IDLE);
        assert_eq!(job_status(&snap("pairing", false, 0, 0)), "Connecting to Osmo Pocket 3…");
        assert_eq!(job_status(&snap("copying", false, 2, 0)), "Copying 3 of 12 · 45%");
        assert_eq!(job_status(&snap("copying", false, 12, 0)), "Copying 12 of 12 · 45%");
        assert_eq!(job_status(&snap("copying", true, 2, 0)), "Copy paused at 45%");
        assert_eq!(job_status(&snap("done", false, 12, 0)), "Copy finished");
        assert_eq!(job_status(&snap("done", false, 11, 1)), "Copy finished with problems");
        assert_eq!(job_status(&snap("error", false, 0, 0)), "Copy stopped");
    }

    #[test]
    fn the_status_line_reports_a_search() {
        assert_eq!(scan_status(&[], false), "No camera found");
        assert_eq!(scan_status(&["Osmo Action 4"], false), "Osmo Action 4 found");
        assert_eq!(scan_status(&["a", "b"], false), "2 cameras found");
        assert_eq!(scan_status(&[], true), "Couldn't search for cameras");
    }

    #[test]
    fn the_menu_bar_icon_has_a_shape_and_a_hole() {
        let icon = template_icon();
        let alpha = |x: u32, y: u32| icon.rgba()[((y * 44 + x) * 4 + 3) as usize];
        assert_eq!((alpha(0, 0), alpha(22, 22), alpha(29, 15)), (0, 255, 0));
    }
}
