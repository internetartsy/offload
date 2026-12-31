//! Where copied footage goes: the current folder, the last few used, and the
//! quality-folders switch, kept in `settings.json` in the app's data folder.
//! Port of the Python app's `places.py` (the folder picker itself is Tauri's dialog).

use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use super::job::SortMode;

pub const RECENT_LIMIT: usize = 5;

fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

/// Where a copy lands until the person picks somewhere else: the folder each
/// system already keeps video in. Only new installs see this — an existing
/// `destination` in settings.json wins — so it is safe for it to differ by
/// platform.
pub fn default_destination() -> PathBuf {
    default_destination_on(std::env::consts::OS)
}

fn default_destination_on(os: &str) -> PathBuf {
    match os {
        // Windows and Ubuntu call it Videos; only macOS has Movies.
        "windows" | "linux" => home().join("Videos").join("Offload"),
        // A tablet has no folder outside the app: iPadOS shows Documents in
        // the Files app, and the Android build exports the same folder.
        "ios" | "android" => home().join("Documents").join("Offload"),
        _ => home().join("Movies").join("Offload"),
    }
}

pub fn display_path(path: &Path) -> String {
    match path.strip_prefix(home()) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// An absolute, writable folder (created if missing).
pub fn validate_folder(raw: &str) -> Result<PathBuf, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Err("Choose a folder.".into());
    }
    let expanded = match text.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None if text == "~" => home(),
        None => PathBuf::from(text),
    };
    if !expanded.is_absolute() {
        return Err("Use a full folder path.".into());
    }
    if expanded.exists() && !expanded.is_dir() {
        return Err(format!("{} is a file, not a folder.", display_path(&expanded)));
    }
    let probe = expanded.join(".osmorelay-write-test");
    std::fs::create_dir_all(&expanded)
        .and_then(|_| std::fs::write(&probe, b""))
        .and_then(|_| std::fs::remove_file(&probe))
        .map_err(|e| format!("Can't save to {}: {e}", display_path(&expanded)))?;
    Ok(expanded.canonicalize().unwrap_or(expanded))
}

/// Where the Python app (1.x) kept its settings.
pub fn legacy_settings_file() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        home().join("Library").join("Application Support")
    } else if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| home().join("AppData").join("Local"))
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local").join("share"))
    };
    base.join("Offload").join("settings.json")
}

/// First start after replacing the Python app: carry over its save folder,
/// recent folders and sorting switch. Never overwrites settings this app has.
pub fn adopt_legacy_settings(settings: &Path) {
    adopt_settings_from(&legacy_settings_file(), settings);
}

fn adopt_settings_from(legacy: &Path, settings: &Path) {
    if settings.exists() || !legacy.exists() || legacy == settings {
        return;
    }
    let Some(old) = std::fs::read_to_string(legacy).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { return };
    let mut kept = Map::new();
    for key in ["destination", "recent", "sort_by_quality", "sort_mode"] {
        if let Some(v) = old.get(key) {
            kept.insert(key.into(), v.clone());
        }
    }
    if let Some(dir) = settings.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(settings, serde_json::to_string_pretty(&Value::Object(kept)).unwrap_or_default());
}

pub struct Places {
    pub file: PathBuf,
    pub default: PathBuf,
}

impl Places {
    pub fn new(file: PathBuf) -> Self {
        Self { file, default: default_destination() }
    }

    fn load(&self) -> Map<String, Value> {
        std::fs::read_to_string(&self.file)
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
    }

    fn save(&self, data: Map<String, Value>) -> Result<(), String> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = self.file.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&Value::Object(data)).unwrap_or_default()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.file).map_err(|e| e.to_string())
    }

    pub fn destination(&self) -> PathBuf {
        self.load().get("destination").and_then(Value::as_str).map(PathBuf::from).unwrap_or_else(|| self.default.clone())
    }

    pub fn secondary_destination(&self) -> Option<PathBuf> {
        self.load().get("secondary_destination").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(PathBuf::from)
    }

    pub fn set_secondary_destination(&self, raw: Option<&str>) -> Result<Option<PathBuf>, String> {
        let mut data = self.load();
        match raw {
            Some(text) if !text.trim().is_empty() => {
                let path = validate_folder(text)?;
                let main = self.destination();
                let (a, b) = (std::fs::canonicalize(&path).unwrap_or(path.clone()), std::fs::canonicalize(&main).unwrap_or(main));
                if a.starts_with(&b) || b.starts_with(&a) {
                    return Err("Pick a folder outside your save folder, ideally on another drive.".into());
                }
                let chosen = path.to_string_lossy().into_owned();
                data.insert("secondary_destination".into(), json!(chosen));
                self.save(data)?;
                Ok(Some(path))
            }
            _ => {
                data.remove("secondary_destination");
                self.save(data)?;
                Ok(None)
            }
        }
    }

    /// Recently used folders that still exist, newest first; the default is always offered.
    /// Every folder the copy history reads: the current one, then the saved
    /// recent list, each with whether it can be read right now. Unlike
    /// `recent()`, a folder on a drive that is not connected stays in the
    /// list, so its copies are reported as unavailable rather than silently
    /// left out of the totals.
    pub fn history_folders(&self) -> Vec<(String, bool)> {
        let mut seen = vec![self.destination().to_string_lossy().into_owned()];
        for p in self.load().get("recent").and_then(Value::as_array).cloned().unwrap_or_default() {
            if let Some(p) = p.as_str() {
                if !seen.iter().any(|s| s == p) {
                    seen.push(p.into());
                }
            }
        }
        seen.into_iter().map(|p| { let ok = Path::new(&p).is_dir(); (p, ok) }).collect()
    }

    pub fn recent(&self) -> Vec<String> {
        let mut seen = vec![self.destination().to_string_lossy().into_owned()];
        for p in self.load().get("recent").and_then(Value::as_array).cloned().unwrap_or_default() {
            if let Some(p) = p.as_str() {
                if !seen.iter().any(|s| s == p) && Path::new(p).is_dir() {
                    seen.push(p.into());
                }
            }
        }
        seen.truncate(RECENT_LIMIT);
        let default = self.default.to_string_lossy().into_owned();
        if !seen.contains(&default) {
            seen.push(default);
        }
        seen
    }

    pub fn set_destination(&self, raw: &str) -> Result<PathBuf, String> {
        let path = validate_folder(raw)?;
        let mut data = self.load();
        let previous = data.get("destination").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| self.default.to_string_lossy().into());
        let chosen = path.to_string_lossy().into_owned();
        let mut history = vec![chosen.clone(), previous.clone()];
        for p in data.get("recent").and_then(Value::as_array).cloned().unwrap_or_default() {
            if let Some(p) = p.as_str() {
                if p != chosen && p != previous {
                    history.push(p.into());
                }
            }
        }
        history.dedup();
        history.truncate(RECENT_LIMIT);
        data.insert("destination".into(), json!(chosen));
        data.insert("recent".into(), json!(history));
        self.save(data)?;
        Ok(path)
    }

    /// Save into `4K 60fps Landscape/`, `1080p 30fps Portrait/`, `Photos/` … (on unless turned off).
    pub fn sort_by_quality(&self) -> bool {
        self.load().get("sort_by_quality").and_then(Value::as_bool).unwrap_or(true)
    }

    pub fn set_sort_by_quality(&self, enabled: bool) -> Result<(), String> {
        let mut data = self.load();
        data.insert("sort_by_quality".into(), json!(enabled));
        self.save(data)
    }

    /// Check each copy: hash what the camera sent and compare it with the file
    /// read back from disk before it counts as saved (`Environment.verify_checksum`).
    /// On unless the person turned it off.
    pub fn verify_copies(&self) -> bool {
        self.load().get("verify_copies").and_then(Value::as_bool).unwrap_or(true)
    }

    /// GoPro support, while it is untested on hardware: only when
    /// `"experimental_gopro": true` is put in settings.json by hand. There is
    /// deliberately no switch for it in the app.
    pub fn experimental_gopro(&self) -> bool {
        self.load().get("experimental_gopro").and_then(Value::as_bool).unwrap_or(false)
    }

    /// Whether the app is gated behind an account (`account.rs`). Off until
    /// the auth Worker exists and sign-in can actually complete — set by hand
    /// (`"require_login": true`) so turning it on never locks anyone out of a
    /// build where they can't sign in. See `docs/ACCOUNT-LOGIN.md`.
    pub fn require_login(&self) -> bool {
        self.load().get("require_login").and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn set_verify_copies(&self, enabled: bool) -> Result<(), String> {
        let mut data = self.load();
        data.insert("verify_copies".into(), json!(enabled));
        self.save(data)
    }

    /// The name the person gave in Settings → General, trimmed; empty when
    /// none. Only shown in the app; never sent anywhere.
    pub fn name(&self) -> String {
        self.load().get("name").and_then(Value::as_str).unwrap_or("").to_string()
    }

    /// At most 60 characters, so a pasted paragraph can't land in settings.
    pub fn set_name(&self, name: &str) -> Result<(), String> {
        let name: String = name.trim().chars().take(60).collect();
        let mut data = self.load();
        data.insert("name".into(), json!(name));
        self.save(data)
    }

    /// "Share usage data": off until the person turns it on, and only ever by
    /// their own switch (Settings → General → Help us improve).
    pub fn share_usage(&self) -> bool {
        self.load().get("share_usage").and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn set_share_usage(&self, enabled: bool) -> Result<(), String> {
        let mut data = self.load();
        data.insert("share_usage".into(), json!(enabled));
        self.save(data)
    }

    /// "Faster Wi-Fi" (macOS): pause AirDrop's link while copying, after an
    /// administrator prompt. Off until the person turns it on.
    pub fn pause_awdl(&self) -> bool {
        self.load().get("pause_awdl").and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn set_pause_awdl(&self, enabled: bool) -> Result<(), String> {
        let mut data = self.load();
        data.insert("pause_awdl".into(), json!(enabled));
        self.save(data)
    }

    /// The "copy finished" system notification. On unless turned off; the
    /// system's own permission still applies on top.
    pub fn notifications(&self) -> bool {
        self.load().get("notifications").and_then(Value::as_bool).unwrap_or(true)
    }

    pub fn set_notifications(&self, enabled: bool) -> Result<(), String> {
        let mut data = self.load();
        data.insert("notifications".into(), json!(enabled));
        self.save(data)
    }

    /// Settings → General: the key anywhere on the computer that brings
    /// Offload forward and looks for the camera. Off unless turned on, since
    /// it takes a key combination from every other app.
    pub fn find_shortcut(&self) -> bool {
        self.load().get("find_shortcut").and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn set_find_shortcut(&self, enabled: bool) -> Result<(), String> {
        let mut data = self.load();
        data.insert("find_shortcut".into(), json!(enabled));
        self.save(data)
    }

    /// How copies are foldered. Newer setting; when it is absent the older
    /// `sort_by_quality` switch still decides, so an existing install keeps
    /// the behaviour it had. Only an install with neither key — a fresh one,
    /// with nothing adopted from the Python app — starts by day then quality.
    pub fn sort_mode(&self) -> SortMode {
        let data = self.load();
        match data.get("sort_mode").and_then(Value::as_str) {
            Some("flat") => SortMode::Flat,
            Some("by_quality") => SortMode::ByQuality,
            Some("by_date") => SortMode::ByDate,
            Some("by_date_and_quality") => SortMode::ByDateAndQuality,
            _ => match data.get("sort_by_quality").and_then(Value::as_bool) {
                Some(true) => SortMode::ByQuality,
                Some(false) => SortMode::Flat,
                None => SortMode::ByDateAndQuality,
            },
        }
    }

    pub fn set_sort_mode(&self, mode: &str) -> Result<(), String> {
        if !matches!(mode, "flat" | "by_quality" | "by_date" | "by_date_and_quality") {
            return Err(format!("{mode} is not a sorting option"));
        }
        let mut data = self.load();
        data.insert("sort_mode".into(), json!(mode));
        // Keep the old switch in step so a downgrade still sorts sensibly.
        data.insert("sort_by_quality".into(), json!(mode != "flat"));
        self.save(data)
    }

    /// The destination, created if missing (the default does not exist on a fresh Mac).
    pub fn ensure(&self) -> Result<PathBuf, String> {
        let dest = self.destination();
        std::fs::create_dir_all(&dest).map_err(|e| format!("Can't create {}: {e}", display_path(&dest)))?;
        Ok(dest)
    }

    /// The same shape as Python's `Places.to_dict()`.
    pub fn view(&self) -> Value {
        let dest = self.destination();
        let sec = self.secondary_destination();
        json!({
            "destination": dest.to_string_lossy(),
            "display": display_path(&dest),
            "secondary_destination": sec.as_ref().map(|p| p.to_string_lossy()),
            "secondary_display": sec.as_ref().map(|p| display_path(p)),
            // False while the drive is unplugged: the job skips the second copy then.
            "secondary_connected": sec.as_ref().is_some_and(|p| p.is_dir()),
            "default": self.default.to_string_lossy(),
            "default_display": display_path(&self.default),
            "recent": self.recent().iter().map(|p| json!({"path": p, "display": display_path(Path::new(p))})).collect::<Vec<_>>(),
            // A tablet has no path outside the app to offer, so the window
            // hides the folder picker rather than opening one that can't work.
            "can_choose": super::host::current().save_to == super::host::SaveTo::AnyFolder,
            "sort_by_quality": self.sort_by_quality(),
            "verify_copies": self.verify_copies(),
            "name": self.name(),
            "share_usage": self.share_usage(),
            "pause_awdl": self.pause_awdl(),
            "notifications": self.notifications(),
            "find_shortcut": self.find_shortcut(),
            "sort_mode": match self.sort_mode() {
                SortMode::Flat => "flat",
                SortMode::ByQuality => "by_quality",
                SortMode::ByDate => "by_date",
                SortMode::ByDateAndQuality => "by_date_and_quality",
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_usage_and_notifications_start_blank_off_and_on() {
        let dir = std::env::temp_dir().join(format!("offload-general-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let places = Places::new(dir.join("settings.json"));
        assert_eq!((places.name(), places.share_usage(), places.notifications()), (String::new(), false, true));
        places.set_name("  Hari  ").unwrap();
        places.set_share_usage(true).unwrap();
        places.set_notifications(false).unwrap();
        let again = Places::new(dir.join("settings.json"));
        assert_eq!((again.name(), again.share_usage(), again.notifications()), ("Hari".to_string(), true, false));
        assert_eq!(again.view()["share_usage"], true);
        assert!(!again.find_shortcut(), "the system-wide key starts off");
        again.set_find_shortcut(true).unwrap();
        assert_eq!(Places::new(dir.join("settings.json")).view()["find_shortcut"], true);
        again.set_name(&"x".repeat(200)).unwrap();
        assert_eq!(again.name().chars().count(), 60, "a pasted paragraph is cut");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn each_platform_defaults_to_its_own_video_folder() {
        assert!(default_destination_on("macos").ends_with("Movies/Offload"));
        assert!(default_destination_on("windows").ends_with("Videos/Offload"));
        assert!(default_destination_on("linux").ends_with("Videos/Offload"));
        for tablet in ["ios", "android"] {
            assert!(default_destination_on(tablet).ends_with("Documents/Offload"), "{tablet}");
        }
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("offload-places-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn second_copy_folder_must_sit_outside_the_save_folder() {
        let dir = temp("second");
        let mut places = Places::new(dir.join("settings.json"));
        places.default = dir.join("Default");
        places.set_destination(dir.join("Main").to_str().unwrap()).unwrap();
        assert!(places.set_secondary_destination(Some(dir.join("Main/inside").to_str().unwrap())).is_err());
        assert!(places.set_secondary_destination(Some(dir.to_str().unwrap())).is_err(), "a parent of the save folder");
        let ssd = places.set_secondary_destination(Some(dir.join("SSD").to_str().unwrap())).unwrap();
        assert_eq!(places.secondary_destination(), ssd);
        assert_eq!(places.view()["secondary_connected"], true);
        places.set_secondary_destination(None).unwrap();
        assert_eq!(places.secondary_destination(), None);
        assert_eq!(places.view()["secondary_connected"], false);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn gopro_stays_off_unless_settings_json_turns_it_on() {
        let dir = temp("gopro");
        let places = Places::new(dir.join("settings.json"));
        assert!(!places.experimental_gopro(), "off for everyone by default");
        std::fs::write(dir.join("settings.json"), r#"{"experimental_gopro": true}"#).unwrap();
        assert!(Places::new(dir.join("settings.json")).experimental_gopro());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn copies_are_checked_unless_turned_off_and_the_choice_is_kept() {
        let dir = temp("verify");
        let places = Places::new(dir.join("settings.json"));
        assert!(places.verify_copies(), "on for a fresh install");
        assert_eq!(places.view()["verify_copies"], true);
        places.set_verify_copies(false).unwrap();
        assert!(!Places::new(dir.join("settings.json")).verify_copies(), "off survives a restart");
        places.set_verify_copies(true).unwrap();
        assert!(Places::new(dir.join("settings.json")).verify_copies());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn history_keeps_a_folder_whose_drive_is_not_connected() {
        let dir = temp("history");
        let main = dir.join("Main");
        let other = dir.join("Other");
        std::fs::create_dir_all(&main).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        let gone = dir.join("Unplugged drive");
        let file = dir.join("settings.json");
        let s = |p: &PathBuf| p.to_string_lossy().into_owned();
        std::fs::write(&file, json!({"destination": s(&main), "recent": [s(&main), s(&gone), s(&other)]}).to_string()).unwrap();
        let places = Places { file, default: dir.join("Default") };

        assert_eq!(places.history_folders(), vec![(s(&main), true), (s(&gone), false), (s(&other), true)]);
        assert!(!places.recent().contains(&s(&gone)), "recent() still hides it, for the save dialog");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn destination_recent_and_sorting_persist() {
        let dir = temp("persist");
        let mut places = Places::new(dir.join("settings.json"));
        places.default = dir.join("Default");
        assert_eq!(places.destination(), dir.join("Default"));
        assert!(places.sort_by_quality());
        let trips = dir.join("Trips");
        let chosen = places.set_destination(trips.to_str().unwrap()).unwrap();
        assert_eq!(places.destination(), chosen);
        assert_eq!(places.recent()[0], chosen.to_string_lossy());
        assert!(places.recent().contains(&dir.join("Default").to_string_lossy().into_owned()));
        places.set_sort_by_quality(false).unwrap();
        assert!(!Places { file: dir.join("settings.json"), default: places.default.clone() }.sort_by_quality());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_fresh_install_sorts_by_day_then_quality_an_existing_one_keeps_its_switch() {
        let dir = temp("sortmode");
        let file = dir.join("settings.json");
        let places = Places { file: file.clone(), default: dir.join("Default") };
        // Nothing stored at all: the new default.
        assert_eq!(places.sort_mode(), SortMode::ByDateAndQuality);
        // An install carrying only the old switch keeps what it had.
        std::fs::write(&file, r#"{"sort_by_quality": true}"#).unwrap();
        assert_eq!(places.sort_mode(), SortMode::ByQuality);
        std::fs::write(&file, r#"{"sort_by_quality": false}"#).unwrap();
        assert_eq!(places.sort_mode(), SortMode::Flat);
        // An explicit choice always wins, and keeps the old switch in step.
        places.set_sort_mode("by_date").unwrap();
        assert_eq!(places.sort_mode(), SortMode::ByDate);
        assert!(places.sort_by_quality(), "a non-flat mode leaves the old switch on");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn adopts_the_python_apps_folder_once() {
        let dir = temp("adopt");
        let legacy = dir.join("old/settings.json");
        std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        std::fs::write(&legacy, r#"{"destination": "/Volumes/Card/Footage", "recent": ["/x"], "sort_by_quality": false, "beta_phone": true}"#).unwrap();
        let new = dir.join("new/settings.json");
        adopt_settings_from(&legacy, &new);
        let got: Value = serde_json::from_str(&std::fs::read_to_string(&new).unwrap()).unwrap();
        assert_eq!(got["destination"], "/Volumes/Card/Footage");
        assert_eq!(got["sort_by_quality"], false);
        assert!(got.get("beta_phone").is_none(), "only folder settings carry over");
        std::fs::write(&legacy, r#"{"destination": "/elsewhere"}"#).unwrap();
        adopt_settings_from(&legacy, &new); // already has settings: left alone
        let again: Value = serde_json::from_str(&std::fs::read_to_string(&new).unwrap()).unwrap();
        assert_eq!(again["destination"], "/Volumes/Card/Footage");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rejects_relative_paths_and_files() {
        assert_eq!(validate_folder("").unwrap_err(), "Choose a folder.");
        assert_eq!(validate_folder("relative/dir").unwrap_err(), "Use a full folder path.");
        let dir = temp("file");
        let file = dir.join("a.txt");
        std::fs::write(&file, b"x").unwrap();
        assert!(validate_folder(file.to_str().unwrap()).unwrap_err().contains("is a file"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
