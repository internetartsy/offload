//! Offload's native side: the camera engine (`camera`) and the commands the
//! window calls. The commands mirror the Python app's HTTP API one for one
//! (`app.py` on the `python` branch), so the screens port unchanged; `pause`
//! and `resume` are new.

pub mod camera;

use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{json, Value};
use tauri::{Manager, State};

use camera::job::{real_environment, Offload};
use camera::models::{self, find_model, resolve};
use camera::places::Places;

struct AppState {
    job: Option<Offload>,
    places: Places,
    data_dir: PathBuf,
}

type Shared<'a> = State<'a, Mutex<AppState>>;

/// The version from Cargo.toml, shown in the window's footer and Settings.
#[tauri::command]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Free bytes on the disk that holds `path` (or its nearest existing parent,
/// since a save folder may not exist until the first copy creates it).
#[tauri::command]
fn free_space(path: String) -> Result<u64, String> {
    let mut dir = PathBuf::from(path);
    while !dir.exists() {
        if !dir.pop() {
            return Err("no existing folder on that path".into());
        }
    }
    fs4::available_space(&dir).map_err(|e| e.to_string())
}

#[tauri::command]
fn capabilities(state: Shared) -> Value {
    let st = state.lock().unwrap();
    let permission = camera::ble::permission();
    json!({
        "bluetooth": permission != "unavailable",
        "bluetooth_permission": permission,
        "bluetooth_reason": if permission == "unavailable" { json!("This is a development build: macOS only lets the packaged Offload.app use Bluetooth.") } else { Value::Null },
        "platform": std::env::consts::OS,
        "destination": st.places.destination().to_string_lossy(),
        "models": models::models().iter().map(|m| json!({"name": m.name, "verified": m.verified})).collect::<Vec<_>>(),
    })
}

/// Cameras nearby (a blocking Bluetooth scan, so it runs off the main thread).
#[tauri::command]
async fn scan(seconds: Option<f64>) -> Value {
    let found = tauri::async_runtime::spawn_blocking(move || camera::ble::scan(seconds.unwrap_or(6.0))).await;
    let (cameras, error) = match found {
        Ok(Ok(list)) => (list.into_iter().map(|c| serde_json::to_value(c).unwrap()).collect::<Vec<_>>(), Value::Null),
        Ok(Err(e)) => (Vec::new(), json!(e)),
        Err(e) => (Vec::new(), json!(e.to_string())),
    };
    json!({"cameras": cameras, "error": error})
}

#[tauri::command]
fn open_bluetooth_settings() -> Result<(), String> {
    camera::ble::open_settings()
}

#[tauri::command]
fn offload_state(state: Shared) -> Value {
    match &state.lock().unwrap().job {
        Some(job) => job.snapshot(),
        None => json!({"phase": "idle"}),
    }
}

/// Start pulling from one camera. One offload at a time.
#[tauri::command]
fn start(state: Shared, id: String, name: Option<String>, model: Option<String>) -> Result<Value, String> {
    let mut st = state.lock().unwrap();
    if st.job.as_ref().is_some_and(|j| !j.finished()) {
        return Err("an offload is already running".into());
    }
    let label: String = name.unwrap_or_else(|| "DJI camera".into()).chars().take(80).collect();
    let camera_model = model.as_deref().and_then(find_model).or_else(|| resolve(None, Some(&label))).ok_or(format!("{label} is not a supported camera"))?;
    let dest = st.places.ensure()?;
    let identity = install_identity(&st.data_dir);
    let mut env = real_environment(dest, st.places.sort_mode(), identity);
    env.log_file = Some(st.data_dir.join("logs").join("last-connection.log"));
    let job = Offload::new(&id, &label, camera_model, env);
    job.start();
    let snap = job.snapshot();
    st.job = Some(job);
    Ok(snap)
}

fn running(state: &Shared) -> Result<Offload, String> {
    state.lock().unwrap().job.clone().filter(|j| !j.finished()).ok_or_else(|| "nothing is running".into())
}

/// This install's pairing identity: minted on first connect, then kept, so
/// the camera's approval is remembered (a new one would ask every time).
fn install_identity(data_dir: &std::path::Path) -> String {
    let path = data_dir.join("pairing-identity");
    if let Ok(saved) = std::fs::read_to_string(&path) {
        let saved = saved.trim();
        if saved.len() == 32 {
            return saved.to_string();
        }
    }
    let fresh = camera::pairing::new_install_identity();
    let _ = std::fs::write(&path, &fresh);
    fresh
}

#[tauri::command]
fn cancel(state: Shared) -> Result<Value, String> {
    running(&state)?.cancel();
    Ok(json!({"cancelling": true}))
}

#[tauri::command]
fn select(state: Shared, paths: Vec<String>) -> Result<Value, String> {
    Ok(json!({"selected": running(&state)?.select(&paths)?}))
}

#[tauri::command]
fn stop_file(state: Shared, path: String) -> Result<Value, String> {
    if running(&state)?.stop_file(&path) { Ok(json!({"stop": path})) } else { Err("That file has already finished.".into()) }
}

#[tauri::command]
fn resume_file(state: Shared, path: String) -> Result<Value, String> {
    if running(&state)?.resume_file(&path) {
        Ok(json!({"resume": path}))
    } else {
        Err("That file can't be resumed now; connect again to get it.".into())
    }
}

#[tauri::command]
fn pause(state: Shared) -> Result<Value, String> {
    running(&state)?.pause()?;
    Ok(json!({"paused": true}))
}

#[tauri::command]
fn resume(state: Shared) -> Result<Value, String> {
    running(&state)?.resume()?;
    Ok(json!({"paused": false}))
}

#[tauri::command]
fn settings(state: Shared) -> Value {
    state.lock().unwrap().places.view()
}

#[tauri::command]
fn set_destination(state: Shared, path: String) -> Result<Value, String> {
    let st = state.lock().unwrap();
    st.places.set_destination(&path)?;
    Ok(st.places.view())
}

#[tauri::command]
fn set_sorting(state: Shared, enabled: bool) -> Result<Value, String> {
    let st = state.lock().unwrap();
    st.places.set_sort_by_quality(enabled)?;
    Ok(st.places.view())
}

/// Pick a folder layout: `flat`, `by_quality`, `by_date` or `by_date_and_quality`.
#[tauri::command]
fn set_sort_mode(state: Shared, mode: String) -> Result<Value, String> {
    let st = state.lock().unwrap();
    st.places.set_sort_mode(&mode)?;
    Ok(st.places.view())
}

/// Receiving from a phone (the Python app's beta) is not in the Tauri app yet.
#[tauri::command]
fn phone() -> Value {
    json!({"enabled": false, "running": false, "available": false})
}

#[tauri::command]
fn set_phone(enabled: bool) -> Result<Value, String> {
    let _ = enabled;
    Err("Receiving from a phone isn't in this version yet; it's still in the Python app's beta.".into())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let settings = data_dir.join("settings.json");
            camera::places::adopt_legacy_settings(&settings);
            let places = Places::new(settings);
            app.manage(Mutex::new(AppState { job: None, places, data_dir }));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_version,
            free_space,
            capabilities,
            scan,
            open_bluetooth_settings,
            offload_state,
            start,
            cancel,
            select,
            stop_file,
            resume_file,
            pause,
            resume,
            settings,
            set_destination,
            set_sorting,
            set_sort_mode,
            phone,
            set_phone
        ])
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
