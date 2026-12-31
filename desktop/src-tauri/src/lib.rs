//! Offload's native side: the camera engine (`camera`) and the commands the
//! window calls. The commands mirror the Python app's HTTP API one for one
//! (`app.py` in the `v1.1.1-python` tag), so the screens port unchanged; `pause`
//! and `resume` are new.

pub use offload_core::{account, bundle, camera, cloud, license, redact, usage};
pub mod feedback;

#[cfg(desktop)]
mod tray;
mod watch;

use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_prevent_default::Flags;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_deep_link::DeepLinkExt;

use camera::job::{real_environment, Offload};
use camera::models::{self, find_model, resolve};
use camera::places::Places;
use cloud::config::{Destination, Destinations, Keychain, Secrets};
use cloud::queue::{Batch, Uploader};

struct AppState {
    job: Option<Offload>,
    places: Places,
    data_dir: PathBuf,
    /// The cloud backup batch running (or finished) in this session.
    upload: Option<Uploader>,
    /// A license key from an offload:// link, waiting for the window to take
    /// it (a link can arrive before the window has loaded).
    link_key: Option<String>,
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
    let host = camera::host::current();
    json!({
        "bluetooth": permission != "unavailable",
        "bluetooth_permission": permission,
        "bluetooth_reason": if permission == "unavailable" { json!("This is a development build: macOS only lets the packaged Offload.app use Bluetooth.") } else { Value::Null },
        "platform": std::env::consts::OS,
        // What this platform can do, so the window never has to guess from
        // the user agent what the engine already knows (`src/lib/platform.js`).
        "host": host,
        "destination": st.places.destination().to_string_lossy(),
        "models": models::models().iter().map(|m| json!({"name": m.name, "verified": m.verified})).collect::<Vec<_>>(),
    })
}

/// Every camera Offload has an answer for, and how its clips get across.
/// One table serves the window, the docs and the site.
#[tauri::command]
fn supported_cameras() -> Value {
    json!({"cameras": camera::support::catalogue()})
}

/// Cameras nearby (a blocking Bluetooth scan, so it runs off the main thread).
#[tauri::command]
async fn scan(app: AppHandle, state: Shared<'_>, seconds: Option<f64>) -> Result<Value, String> {
    #[cfg(desktop)]
    tray::set_status(&app, "Looking for your camera…");
    let gopro = state.lock().unwrap().places.experimental_gopro();
    let found = tauri::async_runtime::spawn_blocking(move || camera::ble::scan_for(seconds.unwrap_or(6.0), gopro)).await;
    let (cameras, error) = match found {
        Ok(Ok(list)) => (list.into_iter().map(|c| serde_json::to_value(c).unwrap()).collect::<Vec<_>>(), Value::Null),
        Ok(Err(e)) => (Vec::new(), json!(e)),
        Err(e) => (Vec::new(), json!(e.to_string())),
    };
    #[cfg(desktop)]
    {
        let names: Vec<&str> = cameras.iter().filter_map(|c| c["name"].as_str()).collect();
        tray::set_status(&app, &tray::scan_status(&names, !error.is_null()));
    }
    #[cfg(mobile)]
    let _ = app;
    Ok(json!({"cameras": cameras, "error": error}))
}

/// The header's power button. A copy cut off here resumes on the next connect
/// (partial files are kept), and a cloud upload resumes from its saved queue.
#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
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
fn start(app: AppHandle, state: Shared, id: String, name: Option<String>, model: Option<String>) -> Result<Value, String> {
    let mut st = state.lock().unwrap();
    if st.job.as_ref().is_some_and(|j| !j.finished()) {
        return Err("an offload is already running".into());
    }
    let label: String = name.unwrap_or_else(|| "DJI camera".into()).chars().take(80).collect();
    let dest = st.places.ensure()?;
    // GoPro: only while `experimental_gopro` is set (untested on hardware).
    let gopro = st.places.experimental_gopro() && model.as_deref().unwrap_or(&label).to_lowercase().starts_with("gopro");
    let (camera_model, mut env) = if gopro {
        (camera::models::CameraModel::gopro(&label), camera::gopro::environment(dest, st.places.sort_mode()))
    } else {
        let camera_model = model.as_deref().and_then(find_model).or_else(|| resolve(None, Some(&label))).ok_or(format!("{label} is not a supported camera"))?;
        (camera_model, real_environment(dest, st.places.sort_mode(), install_identity(&st.data_dir)))
    };
    env.log_file = Some(st.data_dir.join("logs").join("last-connection.log"));
    if cfg!(target_os = "macos") && st.places.pause_awdl() {
        pause_awdl_while_copying(&mut env, &st.data_dir);
    }
    env.mirror = st.places.secondary_destination();
    // Paid features. "Check each copy" is one now, so on the free plan it is
    // forced off whatever the setting says. Without a running licence the
    // first offload starts the one-month free trial (unlimited copying); once
    // it is over the free plan copies up to the monthly cap (`usage`),
    // enforced in the job between files. All of it is counted on this machine.
    env.verify_checksum = st.places.verify_copies() && license::allows(&st.data_dir, license::Feature::Verify);
    let paid = license::allows(&st.data_dir, license::Feature::UnlimitedCopy);
    env.free_cap = camera::job::FreeCap::for_offload(paid, &st.data_dir, license::now());
    let job = Offload::new(&id, &label, camera_model, env);
    follow(app, job.clone());
    job.start();
    let snap = job.snapshot();
    st.job = Some(job);
    Ok(snap)
}

/// The window's event with a job's latest snapshot (same shape as
/// `offload_state`). Sent when something changed, not on a timer.
pub const OFFLOAD_EVENT: &str = "offload://state";

/// At most this many snapshots a second reach the window during a copy; a
/// burst of changes inside one window is sent once, as its final state.
const EVENTS_PER_SECOND: u64 = 20;

/// Send the job's snapshot to the window whenever it changes, until the job
/// finishes. The engine only flags a change (a one-slot channel, so a burst
/// collapses into one wake-up); this thread reads the snapshot and skips it
/// if it is identical to the last one sent.
fn follow(app: AppHandle, job: Offload) {
    let (changed, wake) = std::sync::mpsc::sync_channel::<()>(1);
    job.on_change(std::sync::Arc::new(move || {
        let _ = changed.try_send(());
    }));
    std::thread::spawn(move || {
        // Held for the whole job (choosing included): a computer that
        // idle-sleeps drops the camera's Wi-Fi and the copy with it.
        #[cfg(desktop)]
        let _awake = stay_awake(&job);
        let mut last = Value::Null;
        loop {
            // The timeout is only a backstop for the end of the job.
            let _ = wake.recv_timeout(std::time::Duration::from_secs(1));
            std::thread::sleep(std::time::Duration::from_millis(1000 / EVENTS_PER_SECOND));
            let snap = job.snapshot();
            if snap != last {
                let _ = app.emit(OFFLOAD_EVENT, &snap);
                #[cfg(desktop)]
                tray::set_status(&app, &tray::job_status(&snap));
                last = snap;
            }
            if job.finished() && wake.try_recv().is_err() {
                let snap = job.snapshot();
                if snap != last {
                    let _ = app.emit(OFFLOAD_EVENT, &snap);
                }
                #[cfg(desktop)]
                tray::set_status(&app, &tray::job_status(&snap));
                log::info!("copy from {} ended: {}", snap["camera"]["model"].as_str().unwrap_or("a camera"), snap["phase"].as_str().unwrap_or("?"));
                notify_finish(&app, &snap);
                break;
            }
        }
    });
}

/// Keep the computer from idle-sleeping until the guard drops. Failing to get
/// it is logged and the copy carries on: it only matters on a long copy.
#[cfg(desktop)]
fn stay_awake(job: &Offload) -> Option<keepawake::KeepAwake> {
    match keepawake::Builder::default()
        .idle(true)
        .reason("Copying footage from a camera")
        .app_name("Offload")
        .app_reverse_domain("app.offload.desktop")
        .create()
    {
        Ok(guard) => Some(guard),
        Err(e) => {
            job.log(&format!("keep awake: unavailable ({e})"));
            None
        }
    }
}

/// The system notification for a finished job: a title and one line, or
/// `None` when there is nothing to say (a copy the person cancelled). Never
/// carries the error text or file names: a notification can show on a
/// locked screen.
fn finish_notice(snap: &Value) -> Option<(String, String)> {
    let camera = snap["camera"]["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("the camera");
    let count = |key: &str| snap["totals"][key].as_u64().unwrap_or(0);
    let clips = |n: u64| if n == 1 { "1 clip".to_string() } else { format!("{n} clips") };
    let (copied, failed) = (count("copied"), count("failed"));
    match snap["phase"].as_str()? {
        "done" if failed > 0 => Some(("Copy finished with problems".into(), format!("{} copied from {camera}; {} couldn't be copied.", clips(copied), clips(failed)))),
        "done" if copied == 0 => Some(("Nothing new to copy".into(), format!("Everything on {camera} is already copied."))),
        "done" => Some(("Copy finished".into(), format!("{} copied from {camera}.", clips(copied)))),
        "error" => Some(("Copy stopped".into(), format!("The copy from {camera} stopped. Open Offload to see why."))),
        _ => None,
    }
}

/// Show [`finish_notice`] unless the window already has the person's
/// attention: a notification on top of the screen they're looking at is noise.
fn notify_finish(app: &AppHandle, snap: &Value) {
    use tauri_plugin_notification::NotificationExt;
    // Settings → Notifications: the person's own switch comes first.
    if !app.state::<Mutex<AppState>>().lock().unwrap().places.notifications() {
        return;
    }
    let focused = app.get_webview_window("main").and_then(|w| w.is_focused().ok()).unwrap_or(false);
    let Some((title, body)) = finish_notice(snap).filter(|_| !focused) else { return };
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        log::warn!("notification: {e}");
    }
}

/// Bring the open window forward: what a second launch does instead of
/// starting another copy of the app.
#[cfg(desktop)]
fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Whether Offload opens at login (Settings). Off unless the person turned it on.
#[tauri::command]
fn launch_at_login(app: AppHandle) -> Result<bool, String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::ManagerExt;
        app.autolaunch().is_enabled().map_err(|e| format!("can't read the login setting: {e}"))
    }
    #[cfg(mobile)]
    {
        let _ = app;
        Ok(false)
    }
}

#[tauri::command]
fn set_launch_at_login(app: AppHandle, enabled: bool) -> Result<bool, String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::ManagerExt;
        let launcher = app.autolaunch();
        let done = if enabled { launcher.enable() } else { launcher.disable() };
        done.map_err(|e| format!("can't change the login setting: {e}"))?;
        launcher.is_enabled().map_err(|e| format!("can't read the login setting: {e}"))
    }
    #[cfg(mobile)]
    {
        let _ = (app, enabled);
        Err("opening at login is only on Mac, Windows and Ubuntu".into())
    }
}

/// The app's own log file, `logs/offload.log` beside `last-connection.log`:
/// warnings from the libraries (Bluetooth, uploads, updates) plus a line per
/// copy. Rotates at 2 MB, keeping three files. Every line goes through
/// [`redact::redact`] before it is written, so nothing on disk needs cleaning
/// again before support sees it.
fn app_log(logs: PathBuf) -> tauri::plugin::TauriPlugin<tauri::Wry> {
    use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok();
    tauri_plugin_log::Builder::new()
        .clear_targets()
        .target(Target::new(TargetKind::Folder { path: logs, file_name: Some("offload".into()) }))
        .level(log::LevelFilter::Info)
        .max_file_size(2_000_000)
        .rotation_strategy(RotationStrategy::KeepSome(3))
        .format(move |out, message, record| {
            let line = format!("{} {} {}: {message}", TimezoneStrategy::UseLocal.get_now(), record.level(), record.target());
            out.finish(format_args!("{}", redact::redact(&line, home.as_deref(), &[])))
        })
        .build()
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
fn set_destination(app: AppHandle, state: Shared, path: String) -> Result<Value, String> {
    let st = state.lock().unwrap();
    st.places.set_destination(&path)?;
    rewatch(&app, &st);
    Ok(st.places.view())
}

#[tauri::command]
fn set_secondary_destination(app: AppHandle, state: Shared, path: Option<String>) -> Result<Value, String> {
    let st = state.lock().unwrap();
    st.places.set_secondary_destination(path.as_deref())?;
    rewatch(&app, &st);
    Ok(st.places.view())
}

#[tauri::command]
fn set_sorting(state: Shared, enabled: bool) -> Result<Value, String> {
    let st = state.lock().unwrap();
    st.places.set_sort_by_quality(enabled)?;
    Ok(st.places.view())
}

/// Turn the check of each copy on or off (Settings → Files).
#[tauri::command]
fn set_verify_copies(state: Shared, enabled: bool) -> Result<Value, String> {
    let st = state.lock().unwrap();
    st.places.set_verify_copies(enabled)?;
    Ok(st.places.view())
}

/// Settings → General: the name the app greets the person by (never sent).
#[tauri::command]
fn set_name(state: Shared, name: String) -> Result<Value, String> {
    let st = state.lock().unwrap();
    st.places.set_name(&name)?;
    Ok(st.places.view())
}

/// The "faster Wi-Fi" flag file of the job now running, if any.
static AWDL_FLAG: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// Ask to pause AWDL before joining the camera, and let it come back when the
/// job gives the Wi-Fi back. A refused prompt leaves the copy as it was.
fn pause_awdl_while_copying(env: &mut camera::job::Environment, data_dir: &std::path::Path) {
    // One flag per job: an earlier job's loop must not be kept alive by it.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let flag = data_dir.join(format!("awdl-pause-{stamp}"));
    let join = std::mem::replace(&mut env.join, Box::new(|_, _| false));
    env.join = Box::new(move |creds, log| {
        match camera::awdl::pause(&camera::wifi::run, &flag, std::process::id()) {
            Ok(()) => {
                *AWDL_FLAG.lock().unwrap() = Some(flag.clone());
                log("wifi: AirDrop and Handoff paused while copying");
            }
            Err(e) => log(&format!("wifi: not pausing AirDrop: {e}")),
        }
        join(creds, log)
    });
    let rejoin = std::mem::replace(&mut env.rejoin, Box::new(|_| {}));
    env.rejoin = Box::new(move |log| {
        resume_awdl();
        rejoin(log);
    });
}

fn resume_awdl() {
    if let Some(flag) = AWDL_FLAG.lock().unwrap().take() {
        camera::awdl::resume(&flag);
    }
}

/// Settings → General → Faster Wi-Fi (macOS). Off by default.
#[tauri::command]
fn set_pause_awdl(state: Shared, enabled: bool) -> Result<Value, String> {
    let st = state.lock().unwrap();
    st.places.set_pause_awdl(enabled)?;
    Ok(st.places.view())
}

/// Settings → General → Help us improve. Off by default; the window sends
/// usage events only while this is on.
#[tauri::command]
fn set_share_usage(state: Shared, enabled: bool) -> Result<Value, String> {
    let st = state.lock().unwrap();
    st.places.set_share_usage(enabled)?;
    Ok(st.places.view())
}

/// The key that brings Offload forward and looks for the camera.
#[cfg(desktop)]
const FIND_KEY: &str = "CommandOrControl+Shift+O";

/// Register or drop the find-my-camera key. Fails when another app already
/// holds that combination; the setting is then left off.
#[cfg(desktop)]
fn apply_find_shortcut(app: &AppHandle, enabled: bool) -> Result<(), String> {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
    let keys = app.global_shortcut();
    if !enabled {
        return if keys.is_registered(FIND_KEY) { keys.unregister(FIND_KEY).map_err(|e| e.to_string()) } else { Ok(()) };
    }
    if keys.is_registered(FIND_KEY) {
        return Ok(());
    }
    keys.on_shortcut(FIND_KEY, |app, _key, event| {
        if event.state == ShortcutState::Pressed {
            show_main(app);
            let _ = app.emit("offload://find-camera", ());
        }
    })
    .map_err(|_| "Another app already uses that key combination, so the shortcut is off.".to_string())
}

/// Settings → General: the find-my-camera key on or off. Saved only once
/// the key is actually registered (or dropped).
#[tauri::command]
fn set_find_shortcut(app: AppHandle, state: Shared, enabled: bool) -> Result<Value, String> {
    #[cfg(desktop)]
    apply_find_shortcut(&app, enabled)?;
    #[cfg(mobile)]
    {
        let _ = app;
        if enabled {
            return Err("The shortcut is only on Mac, Windows and Ubuntu.".into());
        }
    }
    let st = state.lock().unwrap();
    st.places.set_find_shortcut(enabled)?;
    Ok(st.places.view())
}

/// Settings → Notifications: the "copy finished" notification on or off.
#[tauri::command]
fn set_notifications(state: Shared, enabled: bool) -> Result<Value, String> {
    let st = state.lock().unwrap();
    st.places.set_notifications(enabled)?;
    Ok(st.places.view())
}

/// Settings → Connected apps: write an import file listing the clips in
/// `folder` (the save folder when empty) beside them: FCPXML for Final Cut Pro
/// and DaVinci Resolve, Final Cut Pro 7 XML for Premiere Pro. Final Cut Pro (on
/// a Mac) and Premiere Pro (on a Mac or Windows) then open it. Resolve is
/// started instead (`launched`), because it has no documented way to open a file it is handed
/// and its free edition can't be driven by another app; the person imports
/// the file with File → Import → Timeline. FilmCraft needs no file: it is
/// started with the clips themselves. `opened` is false when the editor
/// isn't installed or can't run here; the window then shows the file.
#[tauri::command]
async fn export_to_editor(state: Shared<'_>, folder: Option<String>, editor: String) -> Result<Value, String> {
    if editor == "filmcraft" {
        return send_to_filmcraft(state, folder).await;
    }
    let format = match editor.as_str() {
        "final_cut" | "davinci" => camera::fcpxml::Format::Fcpxml,
        "premiere" => camera::fcpxml::Format::Xmeml,
        _ => return Err(format!("{editor} is not an editor Offload can send to")),
    };
    let folder = match folder.filter(|f| !f.trim().is_empty()) {
        Some(f) => std::path::PathBuf::from(f),
        None => state.lock().unwrap().places.destination(),
    };
    let event = camera::fcpxml::event_name();
    let written = tauri::async_runtime::spawn_blocking(move || camera::fcpxml::write_as(&folder, &event, format)).await.map_err(|e| e.to_string())??;
    let opened = match editor.as_str() {
        "final_cut" => {
            cfg!(target_os = "macos")
                && std::process::Command::new("open").args(["-a", "Final Cut Pro"]).arg(&written.path).status().is_ok_and(|s| s.success())
        }
        "premiere" => open_in_premiere(&written.path),
        _ => false,
    };
    let launched = editor == "davinci" && start_resolve();
    Ok(json!({"path": written.path.to_string_lossy(), "clips": written.clips, "skipped": written.skipped, "opened": opened, "launched": launched}))
}

/// Start FilmCraft with the save folder's clips; it opens them as a new
/// project. No file is written. `opened` is `false` when FilmCraft isn't
/// installed where its installers put it.
async fn send_to_filmcraft(state: Shared<'_>, folder: Option<String>) -> Result<Value, String> {
    let folder = match folder.filter(|f| !f.trim().is_empty()) {
        Some(f) => std::path::PathBuf::from(f),
        None => state.lock().unwrap().places.destination(),
    };
    let shown = folder.to_string_lossy().into_owned();
    let found = tauri::async_runtime::spawn_blocking(move || camera::fcpxml::clips_in(&folder)).await.map_err(|e| e.to_string())?;
    if found.is_empty() {
        return Err("There are no clips in that folder.".into());
    }
    let (args, clips) = camera::filmcraft::launch_args(&found);
    let os = if cfg!(target_os = "macos") { "macos" } else if cfg!(windows) { "windows" } else { "linux" };
    let roots = camera::filmcraft::Roots {
        home: std::env::var_os("HOME").map(PathBuf::from),
        local_app_data: std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
        program_files: std::env::var_os("ProgramFiles").map(PathBuf::from),
    };
    // FilmCraft keeps running, so it is started, not waited for.
    let opened = camera::filmcraft::find(os, &roots).is_some_and(|exe| std::process::Command::new(exe).args(&args).spawn().is_ok());
    Ok(json!({"path": shown, "clips": clips, "skipped": found.len() - clips, "opened": opened, "launched": false, "app_missing": !opened}))
}

/// Start DaVinci Resolve (free or Studio) without a file. `false` when it
/// isn't installed where its installer puts it.
fn start_resolve() -> bool {
    if cfg!(target_os = "macos") {
        // By name, so the system finds it wherever it was installed.
        ["DaVinci Resolve", "DaVinci Resolve Studio"]
            .iter()
            .any(|name| std::process::Command::new("open").args(["-a", name]).status().is_ok_and(|s| s.success()))
    } else {
        let os = if cfg!(windows) { "windows" } else { "linux" };
        let program_files = std::env::var_os("ProgramFiles").map(PathBuf::from);
        // Resolve keeps running, so it is started, not waited for.
        camera::fcpxml::resolve_candidates(os, program_files.as_deref())
            .into_iter()
            .find(|exe| exe.exists())
            .is_some_and(|exe| std::process::Command::new(exe).spawn().is_ok())
    }
}

/// Open an export in the newest installed Premiere Pro. `false` when there is
/// none, or on Linux, where Premiere doesn't run.
fn open_in_premiere(file: &std::path::Path) -> bool {
    if cfg!(target_os = "macos") {
        let Some(folder) = camera::xmeml::premiere_folder(std::path::Path::new("/Applications")) else { return false };
        // `Adobe Premiere Pro 2026/Adobe Premiere Pro 2026.app`.
        let app = folder.join(format!("{}.app", folder.file_name().unwrap_or_default().to_string_lossy()));
        app.exists() && std::process::Command::new("open").arg("-a").arg(&app).arg(file).status().is_ok_and(|s| s.success())
    } else if cfg!(windows) {
        let root = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Program Files"));
        let Some(folder) = camera::xmeml::premiere_folder(&root.join("Adobe")) else { return false };
        let exe = folder.join("Adobe Premiere Pro.exe");
        // Premiere keeps running, so it is started, not waited for.
        exe.exists() && std::process::Command::new(&exe).arg(file).spawn().is_ok()
    } else {
        false
    }
}

/// Pick a folder layout: `flat`, `by_quality`, `by_date` or `by_date_and_quality`.
#[tauri::command]
fn set_sort_mode(state: Shared, mode: String) -> Result<Value, String> {
    let st = state.lock().unwrap();
    st.places.set_sort_mode(&mode)?;
    Ok(st.places.view())
}

// ---- copy history -----------------------------------------------------------

/// How much Offload has copied, per camera, per save folder and per shoot
/// month, from the ledger in the current and recent save folders. A folder
/// on a drive that is not connected is reported, not skipped.
/// A saved clip's own metadata (record time, length, frame size, GPS when the
/// camera wrote standard location tags). Read-only.
#[tauri::command]
fn clip_info(path: String) -> Result<camera::clip_info::ClipInfo, String> {
    camera::clip_info::read(std::path::Path::new(&path))
}

#[tauri::command]
fn copy_history(state: Shared) -> Value {
    let folders = state.lock().unwrap().places.history_folders();
    camera::history::summarise(&folders)
}

/// The copy index (`history.redb` in the data folder), opened once: redb
/// allows one open handle per file, and two Settings searches can overlap.
static INDEX: std::sync::OnceLock<Result<camera::index::Index, String>> = std::sync::OnceLock::new();

/// Search every clip Offload has copied, including ones on drives that are
/// not plugged in now. Each word must match the file name, camera or path.
#[tauri::command]
async fn search_history(state: Shared<'_>, query: String) -> Result<Value, String> {
    let (folders, path) = {
        let st = state.lock().unwrap();
        (st.places.history_folders(), st.data_dir.join("history.redb"))
    };
    tauri::async_runtime::spawn_blocking(move || {
        let index = INDEX.get_or_init(|| camera::index::Index::open(&path)).as_ref().map_err(Clone::clone)?;
        index.refresh(&folders)?;
        index.search(&query, &folders)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Groups of near-duplicate photos (bursts, or one shot copied from two
/// cards) in a save folder: the current one, or `folder` if it is one of the
/// save folders. Read only: it never deletes or moves a photo.
#[tauri::command]
async fn find_similar_photos(state: Shared<'_>, folder: Option<String>) -> Result<Value, String> {
    let (folders, current) = {
        let st = state.lock().unwrap();
        (save_folders(&st), st.places.destination())
    };
    let wanted = folder.map(PathBuf::from).unwrap_or(current);
    if !folders.iter().any(|f| f == &wanted) {
        return Err("That folder isn't one of Offload's save folders, or it isn't plugged in.".into());
    }
    tauri::async_runtime::spawn_blocking(move || camera::similar::find(&wanted, camera::similar::DEFAULT_DISTANCE))
        .await
        .map_err(|e| e.to_string())
}

/// Turn a saved clip's speech into a .srt subtitle file beside it, with a
/// Whisper model file the person picked. Only clips inside a save folder;
/// an existing .srt is never replaced. Builds without the `transcribe`
/// feature say so instead.
#[tauri::command]
async fn transcribe_clip(
    state: Shared<'_>,
    clip: String,
    model: String,
    language: Option<String>,
) -> Result<Value, String> {
    let folders = save_folders(&state.lock().unwrap());
    let clip = PathBuf::from(clip);
    if !folders.iter().any(|f| clip.starts_with(f)) || !clip.is_file() {
        return Err("That clip isn't in one of Offload's save folders.".into());
    }
    let model = PathBuf::from(model);
    if !model.is_file() || model.extension().and_then(|e| e.to_str()) != Some("bin") {
        return Err("Pick a Whisper model file that ends in .bin.".into());
    }
    #[cfg(feature = "transcribe")]
    {
        let done = tauri::async_runtime::spawn_blocking(move || {
            camera::transcribe::run(&clip, &model, language.as_deref())
        })
        .await
        .map_err(|e| e.to_string())??;
        serde_json::to_value(done).map_err(|e| e.to_string())
    }
    #[cfg(not(feature = "transcribe"))]
    {
        let _ = language;
        Err("This copy of Offload was built without speech to text.".into())
    }
}

/// Label the photos in a save folder with an ONNX image model the person
/// picked. Read only. Builds without the `photo-labels` feature say so.
#[tauri::command]
async fn label_photos(state: Shared<'_>, folder: Option<String>, model: String) -> Result<Value, String> {
    let (folders, current) = {
        let st = state.lock().unwrap();
        (save_folders(&st), st.places.destination())
    };
    let wanted = folder.map(PathBuf::from).unwrap_or(current);
    if !folders.iter().any(|f| f == &wanted) {
        return Err("That folder isn't one of Offload's save folders, or it isn't plugged in.".into());
    }
    let model = PathBuf::from(model);
    if !model.is_file() || model.extension().and_then(|e| e.to_str()) != Some("onnx") {
        return Err("Pick an image model file that ends in .onnx.".into());
    }
    #[cfg(feature = "photo-labels")]
    {
        tauri::async_runtime::spawn_blocking(move || camera::labels::label_folder(&wanted, &model))
            .await
            .map_err(|e| e.to_string())?
    }
    #[cfg(not(feature = "photo-labels"))]
    {
        let _ = (wanted, model);
        Err("This copy of Offload was built without photo labels.".into())
    }
}

// ---- paid plan (license) ----------------------------------------------------

/// How often a saved licence is checked with the license service again, so a
/// refund turns cloud backup off and a renewal extends it without re-entering
/// the key. Offline, nothing changes: a Worker (v1) licence keeps working
/// until its own end date, a site (v2) one until its `recheck_by`.
const LICENSE_RECHECK: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// What the site licence API is told about this computer.
fn this_computer(data_dir: &std::path::Path) -> license::Computer {
    let install_id = feedback::install_id(data_dir);
    license::Computer {
        device_hash: license::this_device().map(str::to_string).unwrap_or_else(|| license::device_hash(&install_id)),
        install_id,
        os: std::env::consts::OS.to_string(),
        os_version: Some(tauri_plugin_os::version().to_string()),
        app_version: app_version().to_string(),
    }
}

/// Keep a token only if it checks out and still runs on this computer.
fn keep_token(data_dir: &std::path::Path, token: &str) -> bool {
    license::verify(token, license::PUBLIC_KEY, license::now()).is_ok() && license::save(data_dir, token).is_ok()
}

async fn recheck_license(data_dir: &std::path::Path) {
    let Some(saved) = license::saved_license(data_dir, license::PUBLIC_KEY) else {
        return;
    };
    let found = match (license::SITE_LICENCE_API, saved.v >= 2) {
        (Some(site), true) => license::refresh(site, &this_computer(data_dir), &saved.key).await,
        (site, _) => {
            // A Worker (v1) licence moves to the site once the site holds its key.
            if let Some(site) = site {
                if let license::Activation::Token(token) = license::activate(site, &this_computer(data_dir), &saved.key).await {
                    if keep_token(data_dir, &token) {
                        return;
                    }
                }
            }
            let Some(endpoint) = license::LICENSE_ENDPOINT else { return };
            license::recheck(endpoint, &saved.key).await
        }
    };
    match found {
        license::Recheck::Renewed(token) => {
            keep_token(data_dir, &token);
        }
        license::Recheck::Withdrawn(why) => {
            let _ = license::withdraw(data_dir, &why);
        }
        license::Recheck::Unchanged => {}
    }
}

fn license_view(data_dir: &std::path::Path) -> Value {
    match license::current(data_dir, license::PUBLIC_KEY, license::now()) {
        Ok(l) => json!({"active": true, "plan": l.plan, "email": l.email, "expires_at": l.expires_at}),
        Err(e) => json!({"active": false, "message": e.message()}),
    }
}

#[tauri::command]
fn license_state(state: Shared) -> Value {
    license_view(&state.lock().unwrap().data_dir)
}

/// What the current plan buys, for the trial and usage notes and the
/// Settings lock badges. `paid` is a running licence (or a development
/// build, via `license::allows`). Without one, `trial` says where the
/// one-month free trial stands; while it runs `unlimited` is true, and once
/// it is over `cap` and `used` give the monthly limit. `features` says which
/// paid switches are unlocked. Nothing here needs the network.
#[tauri::command]
fn plan_state(state: Shared) -> Value {
    let data_dir = state.lock().unwrap().data_dir.clone();
    let now = license::now();
    let allows = |f| license::allows(&data_dir, f);
    let paid = allows(license::Feature::UnlimitedCopy);
    let trial = (!paid).then(|| usage::trial(&data_dir, now));
    let in_trial = trial.is_some_and(|t| t.active);
    let unlimited = paid || in_trial;
    let (cap, used) = if unlimited {
        (Value::Null, Value::Null)
    } else {
        let cap = usage::FREE_CLIPS_PER_MONTH;
        let used = usage::count(&data_dir, now);
        (json!(cap), json!(used.min(cap)))
    };
    json!({
        "paid": paid,
        "unlimited": unlimited,
        "trial": trial.map(|t| json!({
            "started": t.started_at.is_some(),
            "active": t.active,
            "ends_at": t.ends_at,
            "days_left": t.days_left,
            "days": usage::TRIAL_DAYS,
        })),
        "cap": cap,
        "used": used,
        "features": {
            "unlimited_copy": unlimited,
            "verify": allows(license::Feature::Verify),
            "cleanup": allows(license::Feature::Cleanup),
            "cloud": allows(license::Feature::Cloud),
        },
        "license": license_view(&data_dir),
    })
}

/// Turn on a paid plan: a license key (`OFFL-…`, turned on for this computer
/// at the site licence API, or swapped for a token at the checkout Worker when
/// the site can't answer for it) or a token pasted as is. Saved only once it
/// checks out.
#[tauri::command]
async fn license_activate(state: Shared<'_>, code: String) -> Result<Value, String> {
    let data_dir = state.lock().unwrap().data_dir.clone();
    let code = code.trim().to_string();
    let token = if code.contains('.') {
        code
    } else {
        let mut from_site = None;
        if let Some(site) = license::SITE_LICENCE_API {
            match license::activate(site, &this_computer(&data_dir), &code).await {
                license::Activation::Token(token) => from_site = Some(token),
                license::Activation::Refused(why) => return Err(why),
                license::Activation::Unavailable => {}
            }
        }
        match from_site {
            Some(token) => token,
            None => {
                let endpoint = license::LICENSE_ENDPOINT.ok_or("License keys can't be checked yet. Paste the license token from your email instead.")?;
                license::fetch_token(endpoint, &code).await?
            }
        }
    };
    license::verify(&token, license::PUBLIC_KEY, license::now()).map_err(|e| e.message())?;
    license::save(&data_dir, &token)?;
    Ok(license_view(&data_dir))
}

/// Turn the paid plan off on this computer, freeing its seat at the site so
/// the key can be used on another one. Needs the internet for a site (v2)
/// licence; a Worker (v1) licence holds no seat and is only forgotten here.
#[tauri::command]
async fn license_deactivate(state: Shared<'_>) -> Result<Value, String> {
    let data_dir = state.lock().unwrap().data_dir.clone();
    let saved = license::saved_license(&data_dir, license::PUBLIC_KEY).ok_or("No licence is turned on on this computer.")?;
    if saved.v >= 2 {
        let site = license::SITE_LICENCE_API.ok_or("Licences can't be turned off here yet.")?;
        license::deactivate(site, &this_computer(&data_dir), &saved.key).await?;
    }
    license::withdraw(&data_dir, "Turned off on this computer.")?;
    Ok(license_view(&data_dir))
}

// ---- feedback -----------------------------------------------------------------

/// The report `feedback_preview` shows and `feedback_send` sends: one helper,
/// so what the person reviewed is exactly what goes.
fn feedback_body(st: &AppState, message: &str, email: &str, include_log: bool) -> Result<Value, String> {
    // Secrets the app holds, removed from the log wherever they appear.
    let wifi_password = st.job.as_ref().and_then(|j| j.snapshot()["wifi"]["password"].as_str().map(str::to_string));
    let licence_key = license::current(&st.data_dir, license::PUBLIC_KEY, license::now()).ok().map(|l| l.key);
    let licence_token = license::saved_token(&st.data_dir);
    let owned: Vec<String> = [wifi_password, licence_key, licence_token].into_iter().flatten().collect();
    let secrets: Vec<&str> = owned.iter().map(String::as_str).collect();
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok();
    let log = if include_log {
        Some(std::fs::read_to_string(st.data_dir.join("logs").join("last-connection.log")).unwrap_or_else(|_| "(no connection log yet)".into()))
    } else {
        None
    };
    let install = feedback::install_id(&st.data_dir);
    feedback::build(
        &feedback::Report { message, email, log: log.as_deref() },
        &feedback::Context { install: &install, app_version: app_version(), os: std::env::consts::OS, home: home.as_deref(), secrets: &secrets },
    )
}

/// Whether reports can be sent from this build (the feedback Worker is set).
#[tauri::command]
fn feedback_state() -> Value {
    json!({ "configured": feedback::FEEDBACK_ENDPOINT.is_some() })
}

/// Exactly what Send would send, for the person to read first.
#[tauri::command]
fn feedback_preview(state: Shared, message: String, email: String, include_log: bool) -> Result<Value, String> {
    feedback_body(&state.lock().unwrap(), &message, &email, include_log)
}

#[tauri::command]
async fn feedback_send(state: Shared<'_>, message: String, email: String, include_log: bool) -> Result<(), String> {
    let endpoint = feedback::FEEDBACK_ENDPOINT.ok_or("Feedback can't be sent from this version yet.")?;
    let body = feedback_body(&state.lock().unwrap(), &message, &email, include_log)?;
    feedback::send(endpoint, &body).await
}

// ---- app sign-in (account) --------------------------------------------------
//
// The app can be gated behind an account (`require_login` in settings.json,
// off by default). A session token is checked offline exactly like a licence
// (`account.rs`, same Ed25519 key). The Worker that issues the token lives in
// offload-site and isn't built yet; until then a debug build signs in a local
// "dev" account so the gate can be exercised, and a release build reports that
// sign-in isn't set up. See `docs/ACCOUNT-LOGIN.md`.

fn account_view(data_dir: &std::path::Path, require_login: bool) -> Value {
    match account::current(data_dir, license::PUBLIC_KEY, license::now()) {
        Ok(a) => json!({"require_login": require_login, "signed_in": true, "email": a.email, "name": a.name, "provider": a.provider}),
        Err(e) => {
            #[cfg(debug_assertions)]
            if let Some(dev) = dev_session(data_dir) {
                return json!({"require_login": require_login, "signed_in": true, "email": dev["email"], "name": dev["name"], "provider": dev["provider"], "dev": true});
            }
            json!({"require_login": require_login, "signed_in": false, "message": e.message()})
        }
    }
}

/// A local "signed-in" marker for debug builds only (no Worker yet). Stored in
/// the same file a real session uses, so one sign-out clears either.
#[cfg(debug_assertions)]
fn dev_session(data_dir: &std::path::Path) -> Option<Value> {
    let v: Value = serde_json::from_slice(&std::fs::read(account::file(data_dir)).ok()?).ok()?;
    v.get("dev").filter(|d| d.is_object()).cloned()
}

#[cfg(debug_assertions)]
fn write_dev_session(data_dir: &std::path::Path, provider: &str) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(&json!({"dev": {"email": "dev@offload.local", "name": "Dev build", "provider": provider}})).map_err(|e| e.to_string())?;
    cloud::config::write_atomically(&account::file(data_dir), &bytes)
}

fn sign_in_with(data_dir: &std::path::Path, require_login: bool, provider: &str) -> Result<Value, String> {
    let _ = (data_dir, require_login, provider);
    // Real sign-in — OAuth loopback (as `cloud::gdrive`) → POST the code to the
    // auth Worker → `account::save(token)` — lands when `account::AUTH_ENDPOINT`
    // is set. See `docs/ACCOUNT-LOGIN.md`.
    #[cfg(debug_assertions)]
    if account::AUTH_ENDPOINT.is_none() {
        write_dev_session(data_dir, provider)?;
        return Ok(account_view(data_dir, require_login));
    }
    Err(account::NOT_SET_UP.into())
}

/// Who is signed in, and whether the app is gated at all.
#[tauri::command]
fn account_state(state: Shared) -> Value {
    let st = state.lock().unwrap();
    account_view(&st.data_dir, st.places.require_login())
}

#[tauri::command]
fn account_sign_in_google(state: Shared) -> Result<Value, String> {
    let st = state.lock().unwrap();
    sign_in_with(&st.data_dir, st.places.require_login(), "google")
}

/// Blocked on Apple Developer setup (a Services ID, an HTTPS return URL and the
/// signing entitlement), none of which the current build has — see
/// `docs/ACCOUNT-LOGIN.md`. The window shows the button as "coming soon".
#[tauri::command]
fn account_sign_in_apple() -> Result<Value, String> {
    Err("Sign in with Apple is coming soon.".into())
}

#[tauri::command]
fn account_sign_out(state: Shared) -> Result<Value, String> {
    let st = state.lock().unwrap();
    account::sign_out(&st.data_dir)?;
    Ok(account_view(&st.data_dir, st.places.require_login()))
}

// ---- cloud backup (paid plans) ---------------------------------------------

fn cloud_queue_file(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("cloud-queue.json")
}

fn require_cloud_plan(data_dir: &std::path::Path) -> Result<(), String> {
    let plan = cloud::plan(data_dir);
    if plan.cloud_backup { Ok(()) } else { Err(plan.reason) }
}

/// Everything the cloud panel shows: the plan, saved destinations (never
/// their secrets, only whether one is saved), the current or interrupted
/// batch, and how many finished files the last copy can offer.
#[tauri::command]
fn cloud_state(state: Shared) -> Value {
    let st = state.lock().unwrap();
    let plan = cloud::plan(&st.data_dir);
    // Paid accounts only: on the free plan the panel gets no cloud options at all.
    let destinations: Vec<Value> = if !plan.cloud_backup { Vec::new() } else { Destinations::new(&st.data_dir)
        .list()
        .into_iter()
        .map(|d| {
            let has_secret = !d.needs_secret() || Keychain.get(&d.id).ok().flatten().is_some();
            let mut v = serde_json::to_value(&d).unwrap_or_default();
            v["label"] = json!(d.label());
            v["has_secret"] = json!(has_secret);
            v
        })
        .collect() };
    let upload = match &st.upload {
        Some(up) => up.snapshot(),
        None => match Batch::load_unfinished(&cloud_queue_file(&st.data_dir)) {
            Some(b) => {
                let mut snap = cloud::queue::snapshot_of(&b, false, 0.0);
                snap["phase"] = json!("interrupted");
                snap
            }
            None => Value::Null,
        },
    };
    let offerable = st.job.as_ref().filter(|j| j.finished()).map(|j| cloud::choose(&j.snapshot(), &cloud::Selection::default()).len()).unwrap_or(0);
    json!({
        "plan": {"cloud_backup": plan.cloud_backup, "reason": plan.reason},
        "license": license_view(&st.data_dir),
        "destinations": destinations,
        // Whether this build can sign in to Google Drive (it needs Offload's
        // OAuth client, baked in at build time).
        "google_drive": cloud::gdrive::OAuthClient::built_in().is_some(),
        "upload": upload,
        "offerable": offerable,
        // Megabits per second, or null for no cap (applies to every destination).
        "upload_limit": cloud::throttle::UploadLimit::load(&st.data_dir).mbit_per_second,
    })
}

/// Cap cloud upload speed for every destination, in megabits per second, so a
/// backup doesn't slow the home internet. `None` or 0 removes the cap. Takes
/// effect from the next upload.
#[tauri::command]
fn cloud_set_upload_limit(state: Shared, mbit_per_second: Option<u32>) -> Result<Value, String> {
    let data_dir = state.lock().unwrap().data_dir.clone();
    let limit = cloud::throttle::UploadLimit::save(&data_dir, mbit_per_second)?;
    Ok(json!({"upload_limit": limit.mbit_per_second}))
}

/// Drives a second copy could go to, with free space; plugged-in ones first.
#[tauri::command]
async fn list_drives() -> Result<Value, String> {
    let drives = tauri::async_runtime::spawn_blocking(camera::drives::list).await.map_err(|e| e.to_string())?;
    Ok(json!({"drives": drives}))
}

/// This computer's battery, `null` on a desktop or a tablet build.
#[tauri::command]
fn computer_battery() -> Value {
    json!(camera::power::read().map(|b| json!({"percent": b.percent, "plugged_in": b.plugged_in, "warning": b.warning()})))
}

/// List WebDAV servers and SMB shares that answer on the local network, as
/// starting points for a new destination. Only asks; connects to nothing.
#[tauri::command]
async fn find_network_drives(seconds: Option<f64>) -> Result<Value, String> {
    let wait = std::time::Duration::from_secs_f64(seconds.unwrap_or(3.0).clamp(0.5, 10.0));
    let found = tauri::async_runtime::spawn_blocking(move || cloud::discover::find(wait)).await.map_err(|e| e.to_string())??;
    Ok(json!({"found": found}))
}

/// Add or update a destination. `secret` (password or secret key) goes to the
/// OS keychain; leave it empty when editing to keep the saved one.
#[tauri::command]
fn cloud_save_destination(state: Shared, mut destination: Destination, secret: Option<String>) -> Result<Value, String> {
    let st = state.lock().unwrap();
    require_cloud_plan(&st.data_dir)?;
    if destination.id.is_empty() {
        destination.id = uuid::Uuid::new_v4().to_string();
    }
    destination.validate()?;
    if let Some(secret) = secret.filter(|s| !s.is_empty()) {
        Keychain.set(&destination.id, &secret)?;
    }
    let id = destination.id.clone();
    Destinations::new(&st.data_dir).save(destination)?;
    Ok(json!({"id": id}))
}

#[tauri::command]
fn cloud_remove_destination(state: Shared, id: String) -> Result<Value, String> {
    let st = state.lock().unwrap();
    // Allowed on every plan, so a saved password can always be removed.
    Destinations::new(&st.data_dir).remove(&id)?;
    Keychain.delete(&id)?;
    cloud::ledger::Ledger::open(&st.data_dir).forget(&id);
    Ok(json!({"removed": id}))
}

/// Add a Google Drive: open Google's consent page in the browser, wait for it
/// to come back to Offload, and keep the sign-in in the keychain. The token
/// never reaches the window; it gets the new destination's id.
#[tauri::command]
async fn cloud_google_sign_in(app: tauri::AppHandle, state: Shared<'_>, name: String, root: String) -> Result<Value, String> {
    use tauri_plugin_opener::OpenerExt;
    let data_dir = state.lock().unwrap().data_dir.clone();
    require_cloud_plan(&data_dir)?;
    let client = cloud::gdrive::OAuthClient::built_in().ok_or(cloud::gdrive::NOT_IN_BUILD)?;
    let sign_in = cloud::gdrive::begin_sign_in(&cloud::gdrive::Endpoints::google(), &client)?;
    app.opener().open_url(&sign_in.url, None::<&str>).map_err(|e| format!("Couldn't open the browser: {e}"))?;
    let account = tauri::async_runtime::spawn_blocking(move || sign_in.finish(cloud::gdrive::SIGN_IN_WAIT)).await.map_err(|e| e.to_string())??;
    let name = if name.trim().is_empty() { "Google Drive".to_string() } else { name.trim().to_string() };
    let destination = Destination { id: uuid::Uuid::new_v4().to_string(), name, kind: cloud::config::Kind::GoogleDrive { account: account.email.clone(), root } };
    destination.validate()?;
    Keychain.set(&destination.id, &account.refresh_token)?;
    let id = destination.id.clone();
    if let Err(e) = Destinations::new(&data_dir).save(destination) {
        let _ = Keychain.delete(&id);
        return Err(e);
    }
    Ok(json!({"id": id, "account": account.email}))
}

fn open_destination(data_dir: &std::path::Path, id: &str) -> Result<(Destination, Box<dyn cloud::target::CloudTarget>), String> {
    let dest = Destinations::new(data_dir).get(id).ok_or("That destination no longer exists.")?;
    let secret = if dest.needs_secret() { Keychain.get(id)? } else { None };
    let target = cloud::target::open(&dest, secret.as_deref())?;
    Ok((dest, target))
}

/// Sign in and write a small test file, so a wrong password shows up now
/// rather than halfway through an upload.
#[tauri::command]
async fn cloud_test_destination(state: Shared<'_>, id: String) -> Result<Value, String> {
    let data_dir = state.lock().unwrap().data_dir.clone();
    require_cloud_plan(&data_dir)?;
    tauri::async_runtime::spawn_blocking(move || {
        let (dest, target) = open_destination(&data_dir, &id)?;
        target.check()?;
        Ok(json!({"ok": true, "destination": dest.label()}))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Upload the chosen files from the last finished copy, in the background.
#[tauri::command]
fn cloud_start(state: Shared, destination_id: String, selection: cloud::Selection) -> Result<Value, String> {
    let mut st = state.lock().unwrap();
    require_cloud_plan(&st.data_dir)?;
    if st.upload.as_ref().is_some_and(|u| u.is_running()) {
        return Err("A cloud upload is already running.".into());
    }
    let job = st.job.as_ref().filter(|j| j.finished()).ok_or("Copy files from the camera first; cloud backup sends what has been copied.")?;
    let items = cloud::choose(&job.snapshot(), &selection);
    if items.is_empty() {
        return Err("None of the copied files match that choice.".into());
    }
    let (dest, target) = open_destination(&st.data_dir, &destination_id)?;
    let target = cloud::throttle::Throttled::when_capped(target, cloud::throttle::UploadLimit::load(&st.data_dir));
    let ledger = cloud::ledger::Ledger::open(&st.data_dir);
    let up = Uploader::start(Batch::new(&dest.id, &dest.label(), items), target, cloud_queue_file(&st.data_dir), Some(ledger));
    let snap = up.snapshot();
    st.upload = Some(up);
    Ok(snap)
}

/// Pick up a batch that was interrupted by quitting the app.
#[tauri::command]
fn cloud_resume_interrupted(state: Shared) -> Result<Value, String> {
    let mut st = state.lock().unwrap();
    require_cloud_plan(&st.data_dir)?;
    if st.upload.as_ref().is_some_and(|u| u.is_running()) {
        return Err("A cloud upload is already running.".into());
    }
    let batch = Batch::load_unfinished(&cloud_queue_file(&st.data_dir)).ok_or("There is no unfinished upload.")?;
    let (_, target) = open_destination(&st.data_dir, &batch.destination_id)?;
    let target = cloud::throttle::Throttled::when_capped(target, cloud::throttle::UploadLimit::load(&st.data_dir));
    let ledger = cloud::ledger::Ledger::open(&st.data_dir);
    let up = Uploader::start(batch, target, cloud_queue_file(&st.data_dir), Some(ledger));
    let snap = up.snapshot();
    st.upload = Some(up);
    Ok(snap)
}

fn uploading(state: &Shared) -> Result<Uploader, String> {
    state.lock().unwrap().upload.clone().filter(|u| u.is_running()).ok_or_else(|| "No cloud upload is running.".into())
}

#[tauri::command]
fn cloud_pause(state: Shared) -> Result<Value, String> {
    let up = uploading(&state)?;
    up.pause();
    Ok(up.snapshot())
}

#[tauri::command]
fn cloud_resume(state: Shared) -> Result<Value, String> {
    let up = uploading(&state)?;
    up.resume();
    Ok(up.snapshot())
}

#[tauri::command]
fn cloud_cancel(state: Shared) -> Result<Value, String> {
    let up = uploading(&state)?;
    up.cancel();
    Ok(json!({"cancelling": true}))
}

/// What motion and GPS data a saved clip carries (telemetry-parser). Read only.
#[tauri::command]
async fn clip_telemetry(path: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || camera::telemetry::read(std::path::Path::new(&path)))
        .await
        .map_err(|e| e.to_string())?
        .map(|t| json!(t))
}

/// Put text on the system clipboard.
#[tauri::command]
fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

/// Save a support bundle (.zip) where the person chose: the last connection
/// log, redacted, and the app's version and system. Nothing is sent.
#[tauri::command]
fn save_support_bundle(state: Shared, path: String) -> Result<(), String> {
    let st = state.lock().unwrap();
    let log = std::fs::read_to_string(st.data_dir.join("logs").join("last-connection.log")).unwrap_or_default();
    let mut secrets: Vec<String> = Vec::new();
    if let Some(job) = &st.job {
        if let Some(pw) = job.snapshot()["wifi"]["password"].as_str() {
            secrets.push(pw.to_string());
        }
    }
    if let Some(key) = license::saved_key(&st.data_dir, license::PUBLIC_KEY) {
        secrets.push(key);
    }
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok();
    let about = json!({
        "app": "Offload",
        "version": env!("CARGO_PKG_VERSION"),
        "os": tauri_plugin_os::platform(),
        "os_type": tauri_plugin_os::type_().to_string(),
        "os_version": tauri_plugin_os::version().to_string(),
        "family": tauri_plugin_os::family(),
        "arch": tauri_plugin_os::arch(),
        "locale": tauri_plugin_os::locale(),
    });
    let refs: Vec<&str> = secrets.iter().map(String::as_str).collect();
    bundle::write(std::path::Path::new(&path), &log, &about, home.as_deref(), &refs)
}

/// Every folder the person saves to: those History reads (current and
/// recent) plus the backup copy folder.
fn save_folders(st: &AppState) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = st.places.history_folders().into_iter().filter(|(_, ok)| *ok).map(|(p, _)| PathBuf::from(p)).collect();
    folders.extend(st.places.secondary_destination());
    folders
}

fn rewatch(app: &AppHandle, st: &AppState) {
    if let Some(watch) = app.try_state::<watch::FolderWatch>() {
        watch.watch(app, save_folders(st));
    }
}

/// A saved clip's GPS route, for the map. Read only.
#[tauri::command]
async fn clip_route(state: Shared<'_>, path: String) -> Result<Value, String> {
    let clip = camera::saved::saved_clip(&save_folders(&state.lock().unwrap()), std::path::Path::new(&path))?;
    tauri::async_runtime::spawn_blocking(move || camera::telemetry::route(&clip)).await.map_err(|e| e.to_string())?.map(|r| json!(r))
}

/// Save a clip's GPS route as a new .gpx file beside it. Never replaces a
/// file; returns the new file's path.
#[tauri::command]
async fn save_clip_gpx(state: Shared<'_>, path: String) -> Result<String, String> {
    let clip = camera::saved::saved_clip(&save_folders(&state.lock().unwrap()), std::path::Path::new(&path))?;
    tauri::async_runtime::spawn_blocking(move || {
        let route = camera::telemetry::route(&clip)?;
        camera::gpx_file::write_beside(&clip, &route).map(|p| p.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Let the window play one saved clip: only that file is opened up to the
/// asset protocol (whose scope starts empty), and only after checking it is
/// a finished video in a save folder. Returns the path to load.
#[tauri::command]
fn allow_preview(app: AppHandle, state: Shared, path: String) -> Result<String, String> {
    let clip = camera::saved::saved_clip(&save_folders(&state.lock().unwrap()), std::path::Path::new(&path))?;
    app.asset_protocol_scope().allow_file(&clip).map_err(|e| e.to_string())?;
    Ok(clip.to_string_lossy().into_owned())
}

/// The peaks of a saved clip's audio for the preview's waveform. Read after
/// the copy, only when the preview opens; an error means no waveform.
#[tauri::command]
async fn clip_waveform(state: Shared<'_>, path: String) -> Result<camera::waveform::Waveform, String> {
    let clip = camera::saved::saved_clip(&save_folders(&state.lock().unwrap()), std::path::Path::new(&path))?;
    tauri::async_runtime::spawn_blocking(move || camera::waveform::of(&clip)).await.map_err(|e| e.to_string())?
}

/// Let the window show saved photos in the viewer: each is checked the same
/// way as a clip for the preview, then opened up to the asset protocol.
/// Returns the paths to load, in the same order; one that fails is left out.
#[tauri::command]
fn allow_photos(app: AppHandle, state: Shared, paths: Vec<String>) -> Vec<String> {
    let folders = save_folders(&state.lock().unwrap());
    paths
        .iter()
        .filter_map(|p| camera::saved::saved_photo(&folders, std::path::Path::new(p)).ok())
        .filter(|photo| app.asset_protocol_scope().allow_file(photo).is_ok())
        .map(|photo| photo.to_string_lossy().into_owned())
        .collect()
}

/// Drag a copied clip or photo out of Offload into Finder, Explorer or an
/// editor. Called as the mouse goes down on a row's handle; the operating
/// system then copies the file where it is dropped (never moves it).
#[tauri::command]
fn drag_out(app: AppHandle, window: tauri::Window, state: Shared, path: String) -> Result<(), String> {
    let file = camera::saved::saved_media(&save_folders(&state.lock().unwrap()), std::path::Path::new(&path))?;
    #[cfg(desktop)]
    {
        let icon = include_bytes!("../icons/64x64.png").to_vec();
        app.run_on_main_thread(move || {
            #[cfg(target_os = "linux")]
            let handle = window.gtk_window();
            #[cfg(not(target_os = "linux"))]
            let handle: tauri::Result<tauri::Window> = Ok(window.clone());
            let options = drag::Options { skip_animatation_on_cancel_or_failure: false, mode: drag::DragMode::Copy };
            match handle {
                Ok(h) => {
                    if let Err(e) = drag::start_drag(&h, drag::DragItem::Files(vec![file]), drag::Image::Raw(icon), |_, _| {}, options) {
                        log::warn!("drag out: {e}");
                    }
                }
                Err(e) => log::warn!("drag out: {e}"),
            }
        })
        .map_err(|e| e.to_string())
    }
    #[cfg(mobile)]
    {
        let _ = (app, window, file);
        Err("dragging files out is only on Mac, Windows and Ubuntu".into())
    }
}

/// The license key an offload:// link brought, once: the window fills it in
/// and the person still presses Activate.
#[tauri::command]
fn take_link_key(state: Shared) -> Option<String> {
    state.lock().unwrap().link_key.take()
}

/// `offload://license?key=OFFL-…` → the key, when it is shaped like one.
/// Anything else in a link is ignored: a link never starts a copy, changes
/// a setting or redeems a key.
fn license_key_from_link(url: &tauri::Url) -> Option<String> {
    if url.scheme() != "offload" || url.host_str() != Some("license") {
        return None;
    }
    let key = url.query_pairs().find(|(k, _)| k == "key")?.1.trim().to_ascii_uppercase();
    let shaped = key.starts_with("OFFL-") && key.len() <= 64 && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    shaped.then_some(key)
}

fn take_links(app: &AppHandle, urls: Vec<tauri::Url>) {
    let Some(key) = urls.iter().find_map(license_key_from_link) else { return };
    if let Some(state) = app.try_state::<Mutex<AppState>>() {
        state.lock().unwrap().link_key = Some(key.clone());
    }
    let _ = app.emit("offload://link", json!({"license_key": key}));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // Desktop only. Single-instance goes first, so a second launch hands over
    // before anything else starts (Bluetooth above all).
    #[cfg(desktop)]
    let builder = {
        use tauri_plugin_window_state::StateFlags;
        builder
            .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
            .plugin(tauri_plugin_window_state::Builder::new().with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED).build())
            // macOS uses a LaunchAgent, the plugin's default (its setter only exists on macOS).
            .plugin(tauri_plugin_autostart::Builder::new().app_name("Offload").build())
            .plugin(tauri_plugin_global_shortcut::Builder::new().build())
    };
    builder
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        // Browser shortcuts (reload, print, view source…) do nothing in the
        // shipped app; reload and devtools still work in a debug build.
        // Shift+Tab and Ctrl+F are left alone: keyboard users need the first
        // and the file search takes the second.
        .plugin(
            tauri_plugin_prevent_default::Builder::new()
                .with_flags(Flags::debug().difference(Flags::FOCUS_MOVE | Flags::FIND))
                .build(),
        )
        .manage(watch::FolderWatch::default())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            app.handle().plugin(app_log(data_dir.join("logs")))?;
            log::info!("Offload {} on {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS);
            let settings = data_dir.join("settings.json");
            camera::places::adopt_legacy_settings(&settings);
            let places = Places::new(settings);
            // The find-my-camera key, if the person turned it on. If another
            // app took the combination since, the switch goes back to off.
            #[cfg(desktop)]
            if places.find_shortcut() && apply_find_shortcut(app.handle(), true).is_err() {
                let _ = places.set_find_shortcut(false);
            }
            let st = AppState { job: None, places, data_dir: data_dir.clone(), upload: None, link_key: None };
            rewatch(app.handle(), &st);
            app.manage(Mutex::new(st));
            // Without the icon the app works as before, so a failure is only logged.
            #[cfg(desktop)]
            if let Err(e) = tray::create(app.handle()) {
                log::warn!("menu bar icon: {e}");
            }
            // A link that launched the app (Windows, Linux), then any that
            // arrive while it runs (macOS hands them over here).
            let handle = app.handle().clone();
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                take_links(&handle, urls);
            }
            app.deep_link().on_open_url(move |event| take_links(&handle, event.urls()));
            // This computer's hash for licence seats: the operating system's
            // machine id, or this install's id where there is none.
            license::set_device(license::device_hash(&license::machine_id().unwrap_or_else(|| feedback::install_id(&data_dir))));
            // Re-check a saved paid plan at launch and then once a day.
            tauri::async_runtime::spawn(async move {
                loop {
                    recheck_license(&data_dir).await;
                    tokio::time::sleep(LICENSE_RECHECK).await;
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_version,
            free_space,
            capabilities,
            supported_cameras,
            scan,
            open_bluetooth_settings,
            quit_app,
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
            set_secondary_destination,
            set_sorting,
            set_sort_mode,
            set_verify_copies,
            set_name,
            set_share_usage,
            set_pause_awdl,
            set_find_shortcut,
            set_notifications,
            export_to_editor,
            copy_history,
            search_history,
            find_similar_photos,
            transcribe_clip,
            label_photos,
            clip_info,
            launch_at_login,
            set_launch_at_login,
            cloud_state,
            cloud_set_upload_limit,
            find_network_drives,
            computer_battery,
            list_drives,
            cloud_save_destination,
            cloud_remove_destination,
            cloud_test_destination,
            cloud_google_sign_in,
            cloud_start,
            cloud_resume_interrupted,
            cloud_pause,
            cloud_resume,
            cloud_cancel,
            license_state,
            license_activate,
            license_deactivate,
            plan_state,
            account_state,
            account_sign_in_google,
            account_sign_in_apple,
            account_sign_out,
            clip_telemetry,
            copy_text,
            save_support_bundle,
            take_link_key,
            clip_route,
            save_clip_gpx,
            allow_preview,
            clip_waveform,
            allow_photos,
            drag_out,
            feedback_state,
            feedback_preview,
            feedback_send
        ])
        .build(tauri::generate_context!())
        .expect("error while running Offload")
        .run(|_app, event| {
            // Quitting mid-copy, or right after one, must not leave the
            // computer on the camera's network.
            if let tauri::RunEvent::Exit = event {
                resume_awdl();
                offload_core::camera::wifi::go_back_to_previous(&|m| log::info!("{m}"));
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_link_only_ever_yields_a_license_shaped_key() {
        let key = |u: &str| super::license_key_from_link(&tauri::Url::parse(u).unwrap());
        assert_eq!(key("offload://license?key=offl-ab12-cd34-ef56-gh78").as_deref(), Some("OFFL-AB12-CD34-EF56-GH78"));
        assert_eq!(key("offload://license?key=OFFL-AB12&key=other").as_deref(), Some("OFFL-AB12"));
        assert_eq!(key("offload://license?key=not-a-key"), None, "not shaped like a key");
        assert_eq!(key("offload://license?key=OFFL-AB12%3Cscript%3E"), None, "only letters, digits and dashes");
        assert_eq!(key("offload://start?key=OFFL-AB12"), None, "only the license link does anything");
        assert_eq!(key("https://license?key=OFFL-AB12"), None, "only offload:// links");
    }

    #[test]
    fn version_comes_from_cargo() {
        assert_eq!(super::app_version(), env!("CARGO_PKG_VERSION"));
    }

    fn snap(phase: &str, copied: u64, failed: u64) -> serde_json::Value {
        serde_json::json!({"phase": phase, "error": "Wi-Fi password hunter2 refused", "camera": {"name": "Osmo Pocket 3"}, "totals": {"copied": copied, "failed": failed}})
    }

    #[test]
    fn finish_notice_says_what_happened_in_one_line() {
        let say = |s| super::finish_notice(&s).map(|(t, b)| format!("{t}: {b}"));
        assert_eq!(say(snap("done", 12, 0)).unwrap(), "Copy finished: 12 clips copied from Osmo Pocket 3.");
        assert_eq!(say(snap("done", 1, 0)).unwrap(), "Copy finished: 1 clip copied from Osmo Pocket 3.");
        assert_eq!(say(snap("done", 3, 1)).unwrap(), "Copy finished with problems: 3 clips copied from Osmo Pocket 3; 1 clip couldn't be copied.");
        assert_eq!(say(snap("done", 0, 0)).unwrap(), "Nothing new to copy: Everything on Osmo Pocket 3 is already copied.");
        assert_eq!(say(snap("cancelled", 2, 0)), None);
        assert_eq!(say(snap("copying", 2, 0)), None);
    }

    #[test]
    fn finish_notice_never_shows_the_error_text() {
        let (_, body) = super::finish_notice(&snap("error", 0, 0)).unwrap();
        assert!(!body.contains("hunter2"), "{body}");
        assert!(body.contains("Osmo Pocket 3"));
    }

    #[test]
    fn free_space_walks_up_to_an_existing_folder() {
        let missing = std::env::temp_dir().join("offload-not-created-yet/Trips/2026");
        let free = super::free_space(missing.to_string_lossy().into_owned()).unwrap();
        assert!(free > 0);
    }
}
