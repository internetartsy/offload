// The one place the interface talks to the engine: every call is a Tauri
// command in src-tauri/src/lib.rs, working on real cameras and real folders.
// There is no stand-in data; outside the app (a plain browser) calls fail
// with a message saying so.

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const OUTSIDE_APP = "Offload's screens only work inside the Offload app.";

async function invoke(command, args) {
  if (!inTauri) throw new Error(OUTSIDE_APP);
  const { invoke: tauriInvoke } = await import("@tauri-apps/api/core");
  try {
    return await tauriInvoke(command, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : e?.message || String(e), { cause: e }); // Rust errors arrive as strings
  }
}

/**
 * Follow the running offload: `onSnapshot` gets the same snapshot as
 * `api.offload()` each time the engine reports a change (event
 * `offload://state`, src-tauri/src/lib.rs `follow`). Returns a function that
 * stops listening. Outside the app it does nothing.
 * @param {(snapshot: any) => void} onSnapshot
 * @returns {Promise<() => void>}
 */
export async function followOffload(onSnapshot) {
  if (!inTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen("offload://state", (event) => onSnapshot(event.payload));
}

const native = {
  capabilities: () => invoke("capabilities"),
  /** Every camera Offload has an answer for, and how its clips get across. */
  supportedCameras: () => invoke("supported_cameras"),
  scan: () => invoke("scan", { seconds: 6 }),
  offload: () => invoke("offload_state"),
  start: ({ id, name, model }) => invoke("start", { id, name, model }),
  cancel: () => invoke("cancel"),
  select: (paths) => invoke("select", { paths }),
  stopFile: (path) => invoke("stop_file", { path }),
  resumeFile: (path) => invoke("resume_file", { path }),
  pause: () => invoke("pause"),
  resume: () => invoke("resume"),
  settings: () => invoke("settings"),
  setDestination: (path) => invoke("set_destination", { path }),
  setSecondaryDestination: (path) => invoke("set_secondary_destination", { path }),
  setSorting: (enabled) => invoke("set_sorting", { enabled }),
  setSortMode: (mode) => invoke("set_sort_mode", { mode }),
  setVerifyCopies: (enabled) => invoke("set_verify_copies", { enabled }),
  /** The name shown in Settings → General; resolves to the new settings. */
  setName: (name) => invoke("set_name", { name }),
  /** Opt in or out of anonymous usage data; off until the person turns it on. */
  setShareUsage: (enabled) => invoke("set_share_usage", { enabled }),
  setPauseAwdl: (enabled) => invoke("set_pause_awdl", { enabled }),
  /** Turn the "copy finished" notification on or off. */
  setNotifications: (enabled) => invoke("set_notifications", { enabled }),
  /**
   * Write an import file of the clips in a folder (the save folder when empty)
   * for Final Cut Pro, DaVinci Resolve (FCPXML) or Premiere Pro (Final Cut Pro 7
   * XML); resolves to {path, clips, skipped, opened}.
   * Never overwrites: a second export gets -1, -2.
   */
  exportToEditor: (folder, editor) => invoke("export_to_editor", { folder, editor }),
  feedbackState: () => invoke("feedback_state"),
  // Tauri maps includeLog to the command's include_log.
  feedbackPreview: (message, email, includeLog) => invoke("feedback_preview", { message, email, includeLog }),
  feedbackSend: (message, email, includeLog) => invoke("feedback_send", { message, email, includeLog }),
  copyHistory: () => invoke("copy_history"),
  /** Find copied clips by name, camera or path, even on unplugged drives; resolves to {total, clips}. */
  searchHistory: (query) => invoke("search_history", { query }),
  /** A saved clip's record time, length, frame size and GPS (when the camera wrote it). */
  clipInfo: (path) => invoke("clip_info", { path }),
  /** Whether Offload opens at login (Mac, Windows, Ubuntu); off unless turned on. */
  launchAtLogin: () => invoke("launch_at_login"),
  setLaunchAtLogin: (enabled) => invoke("set_launch_at_login", { enabled }),
  openBluetoothSettings: () => invoke("open_bluetooth_settings"),
  quit: () => invoke("quit_app"),
  // Cloud backup (paid plans): sends finished copies on to the person's cloud.
  cloudState: () => invoke("cloud_state"),
  cloudSaveDestination: (destination, secret) => invoke("cloud_save_destination", { destination, secret }),
  cloudRemoveDestination: (id) => invoke("cloud_remove_destination", { id }),
  cloudTestDestination: (id) => invoke("cloud_test_destination", { id }),
  /** Opens Google's sign-in in the browser; resolves with { id, account } once it comes back. */
  cloudGoogleSignIn: (name, root) => invoke("cloud_google_sign_in", { name, root }),
  cloudStart: (destinationId, selection) => invoke("cloud_start", { destinationId, selection }),
  cloudResumeInterrupted: () => invoke("cloud_resume_interrupted"),
  cloudPause: () => invoke("cloud_pause"),
  cloudResume: () => invoke("cloud_resume"),
  cloudCancel: () => invoke("cloud_cancel"),
  /** Cap cloud uploads at this many megabits a second; null or 0 lifts the cap. */
  /** WebDAV servers and SMB shares answering on this network: {found: [{name, kind, host, port, url}]}. */
  /** This computer's battery: {percent, plugged_in, warning} or null when it has none. */
  /** Drives for a second copy: {drives: [{name, mount_point, file_system, total_bytes, free_bytes, removable}]}. */
  listDrives: () => invoke("list_drives"),
  computerBattery: () => invoke("computer_battery"),
  findNetworkDrives: (seconds) => invoke("find_network_drives", { seconds }),
  findSimilarPhotos: (folder) => invoke("find_similar_photos", { folder }),
  transcribeClip: (clip, model, language) => invoke("transcribe_clip", { clip, model, language }),
  labelPhotos: (folder, model) => invoke("label_photos", { folder, model }),
  cloudSetUploadLimit: (mbitPerSecond) => invoke("cloud_set_upload_limit", { mbitPerSecond }),
  licenseState: () => invoke("license_state"),
  licenseActivate: (code) => invoke("license_activate", { code }),
  /** Frees this computer's seat so the key can be used on another one; answers like licenseState. */
  licenseDeactivate: () => invoke("license_deactivate"),
  /** What the plan buys: { paid, unlimited, trial:{active, days_left, …}|null, cap, used, features:{…}, license }. For the trial and usage notes and Settings lock badges. */
  planState: () => invoke("plan_state"),
  // App sign-in (account). `accountState` also says whether the app is gated
  // (`require_login`), so the window only shows the login screen when it is.
  accountState: () => invoke("account_state"),
  accountSignInGoogle: () => invoke("account_sign_in_google"),
  accountSignInApple: () => invoke("account_sign_in_apple"),
  accountSignOut: () => invoke("account_sign_out"),
  /** Motion (gyro) and GPS data in a saved clip; null when it carries none. */
  clipTelemetry: (path) => invoke("clip_telemetry", { path }),
  /** A license key an offload:// link brought, once (null when none). */
  takeLinkKey: () => invoke("take_link_key"),
  saveSupportBundle: (path) => invoke("save_support_bundle", { path }),
  /** A saved clip's GPS route: [{lat, lon, alt, unix}], empty when it has none. */
  clipRoute: (path) => invoke("clip_route", { path }),
  /** Save the route as a new .gpx beside the clip; resolves to its path. Never replaces a file. */
  saveClipGpx: (path) => invoke("save_clip_gpx", { path }),
  /** Let the window play one saved clip; resolves to the checked path. */
  allowPreview: (path) => invoke("allow_preview", { path }),
  clipWaveform: (path) => invoke("clip_waveform", { path }),
  allowPhotos: (paths) => invoke("allow_photos", { paths }),
  dragOut: (path) => invoke("drag_out", { path }),
  /** Settings → General: the find-my-camera key (desktop only). */
  setFindShortcut: (enabled) => invoke("set_find_shortcut", { enabled }),
};

const engine = native;

export const api = {
  ...engine,

  /** The system folder picker; resolves to the new settings, or {cancelled: true}. */
  async chooseDestination() {
    if (!inTauri) throw new Error(OUTSIDE_APP);
    const { open } = await import("@tauri-apps/plugin-dialog");
    const path = await open({ directory: true, multiple: false, title: "Where should the files go?" });
    if (!path) return { ...(await engine.settings()), cancelled: true };
    return engine.setDestination(String(path));
  },

  /** Pick a secondary shuttle SSD or mirror backup folder. */
  async chooseSecondaryDestination() {
    if (!inTauri) throw new Error(OUTSIDE_APP);
    const { open } = await import("@tauri-apps/plugin-dialog");
    const path = await open({ directory: true, multiple: false, title: "Select Secondary Backup / Shuttle SSD" });
    if (!path) return { ...(await engine.settings()), cancelled: true };
    return engine.setSecondaryDestination(String(path));
  },

  /** Pick a folder for a cloud backup destination (a NAS share, a synced folder). */
  async chooseCloudFolder() {
    if (!inTauri) throw new Error(OUTSIDE_APP);
    const { open } = await import("@tauri-apps/plugin-dialog");
    const path = await open({ directory: true, multiple: false, title: "Back up to which folder?" });
    return path ? String(path) : null;
  },

  /** Show a folder or a file in Finder / Explorer / Files. */
  async reveal(path) {
    const target = path || (await engine.settings()).destination;
    const { revealItemInDir } = await import("@tauri-apps/plugin-opener");
    await revealItemInDir(target);
  },

  /**
   * Save a support file (.zip): the last connection log with passwords, keys,
   * emails and home folders removed, plus the app version. Resolves to the
   * path, or null when the person cancelled the save dialog. Nothing is sent.
   */
  async saveSupportBundle() {
    if (!inTauri) throw new Error(OUTSIDE_APP);
    const { save } = await import("@tauri-apps/plugin-dialog");
    const path = await save({ title: "Save a support file", defaultPath: "offload-support.zip", filters: [{ name: "Zip", extensions: ["zip"] }] });
    if (!path) return null;
    await engine.saveSupportBundle(String(path));
    return String(path);
  },

  /** Open a URL in the system browser. */
  async openUrl(url) {
    if (!inTauri) throw new Error(OUTSIDE_APP);
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url);
  },
};

/** Free bytes on the disk the files will land on (Rust, fs4). */
export async function freeSpace(path) {
  return invoke("free_space", { path });
}

/** The app's version from Cargo.toml. */
export async function appVersion() {
  return invoke("app_version");
}

/**
 * Put text on the clipboard. Inside the app it goes through Rust (the
 * clipboard plugin), which works in every webview; navigator.clipboard is
 * unreliable in WebKitGTK on Linux.
 */
export async function copyText(text) {
  if (inTauri) return invoke("copy_text", { text });
  await navigator.clipboard.writeText(text);
}

/**
 * A license key from an offload:// link: `onKey` gets the one that opened
 * the app (if any) and each one that arrives while it runs. The key is only
 * filled in; the person still presses Activate. Returns a stop function.
 * @param {(key: string) => void} onKey
 */
export async function followLinkKeys(onKey) {
  if (!inTauri) return () => {};
  const waiting = await native.takeLinkKey().catch(() => null);
  if (waiting) onKey(waiting);
  const { listen } = await import("@tauri-apps/api/event");
  return listen("offload://link", async () => {
    const key = await native.takeLinkKey().catch(() => null);
    if (key) onKey(key);
  });
}

/**
 * A URL the window can play a saved clip from. Rust checks the clip is a
 * finished video in a save folder and opens just that file to the window.
 */
export async function previewUrl(path) {
  if (!inTauri) throw new Error(OUTSIDE_APP);
  const checked = await native.allowPreview(path);
  const { convertFileSrc } = await import("@tauri-apps/api/core");
  return convertFileSrc(checked);
}

/**
 * Window-loadable addresses for saved photos (JPEG and PNG in a save
 * folder); any the engine refuses are left out.
 * @param {string[]} paths
 */
export async function photoUrls(paths) {
  if (!inTauri) throw new Error(OUTSIDE_APP);
  const checked = await native.allowPhotos(paths);
  const { convertFileSrc } = await import("@tauri-apps/api/core");
  return checked.map((p) => ({ path: p, src: convertFileSrc(p) }));
}

/**
 * Footage moved, renamed or deleted in a save folder outside Offload:
 * `onChange` runs once per burst. Returns a stop function.
 * @param {() => void} onChange
 */
export async function followFolderChanges(onChange) {
  if (!inTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen("offload://folder-changed", () => onChange());
}

/**
 * The find-my-camera key was pressed (Settings → General): `onPress` runs
 * each time. Returns a stop function.
 * @param {() => void} onPress
 */
export async function followFindKey(onPress) {
  if (!inTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen("offload://find-camera", () => onPress());
}
