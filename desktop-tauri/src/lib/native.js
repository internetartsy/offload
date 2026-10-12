// The one place the interface talks to the engine. Same calls as the Python
// app's api.js, so the screens port one to one.
//
// Step 2: camera, settings and phone calls go to the pretend camera
// (mock/camera.js), inside Tauri and in a plain browser alike. Native-only
// pieces that already work are real when running in Tauri: the version, the
// folder picker and Show in Finder. Steps 3–4 move each call to Rust.
import { mock } from "./mock/camera.js";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function invoke(command, args) {
  const { invoke: tauriInvoke } = await import("@tauri-apps/api/core");
  return tauriInvoke(command, args);
}

export const api = {
  capabilities: () => mock.capabilities(),
  scan: () => mock.scan(),
  offload: () => mock.offload(),
  start: (camera) => mock.start(camera),
  cancel: () => mock.cancel(),
  select: (paths) => mock.select(paths),
  stopFile: (path) => mock.stopFile(path),
  resumeFile: (path) => mock.resumeFile(path),
  pause: () => mock.pause(),
  resume: () => mock.resume(),
  settings: () => mock.settings(),
  setDestination: (path) => mock.setDestination(path),
  setSorting: (enabled) => mock.setSorting(enabled),
  phone: () => mock.phone(),
  setPhone: (enabled) => mock.setPhone(enabled),

  /** The system folder picker; resolves to the new settings, or {cancelled: true}. */
  async chooseDestination() {
    let path = null;
    if (inTauri) {
      const { open } = await import("@tauri-apps/plugin-dialog");
      path = await open({ directory: true, multiple: false, title: "Where should the files go?" });
    } else {
      path = window.prompt("Folder path (browser preview)", "/Users/you/Movies/Offload/Trips");
    }
    if (!path) return { ...(await mock.settings()), cancelled: true };
    return mock.setDestination(String(path));
  },

  /** Show a folder or a file in Finder / Explorer / Files. */
  async reveal(path) {
    const target = path || (await mock.settings()).destination;
    if (!inTauri) throw new Error(`Show in Finder works in the app (${target})`);
    const { revealItemInDir } = await import("@tauri-apps/plugin-opener");
    await revealItemInDir(target);
  },
};

/**
 * Free bytes where the files will land. Real in the app (Rust, fs4); the
 * browser preview pretends to be a nearly full Mac to show the warning.
 */
export async function freeSpace(path) {
  if (!inTauri) return 4.4e9;
  return invoke("free_space", { path });
}

/** The app's version from Cargo.toml (the browser preview says so instead). */
export async function appVersion() {
  if (!inTauri) return "browser preview";
  return invoke("app_version");
}
