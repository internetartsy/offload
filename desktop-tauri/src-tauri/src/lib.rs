//! Offload's native side. The camera protocol lives in `camera` (step 3);
//! Bluetooth, Wi-Fi and the transfer job move here from Python in step 4
//! (see ../../desktop/camera/ for the code being ported).

pub mod camera;

/// The version from Cargo.toml, shown in the window's footer and Settings.
#[tauri::command]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Free bytes on the disk that holds `path` (or its nearest existing parent,
/// since a save folder may not exist until the first copy creates it).
#[tauri::command]
fn free_space(path: String) -> Result<u64, String> {
    let mut dir = std::path::PathBuf::from(path);
    while !dir.exists() {
        if !dir.pop() {
            return Err("no existing folder on that path".into());
        }
    }
    fs4::available_space(&dir).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![app_version, free_space])
        .run(tauri::generate_context!())
        .expect("error while running Offload");
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_comes_from_cargo() {
        assert_eq!(super::app_version(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn free_space_walks_up_to_an_existing_folder() {
        let missing = std::env::temp_dir().join("offload-not-created-yet/Trips/2026");
        let free = super::free_space(missing.to_string_lossy().into_owned()).unwrap();
        assert!(free > 0);
    }
}
