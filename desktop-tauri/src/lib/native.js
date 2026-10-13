// The one place the interface talks to the engine. Same calls as the Python
// app's api.js (plus pause/resume and freeSpace), so the screens port one to one.
//
// Inside the app every call goes to the Rust engine (src-tauri/src/lib.rs).
// In a plain browser (`npm run dev`) the pretend camera answers instead
// (mock/camera.js), so the screens can be designed without the native shell.
import { mock } from "./mock/camera.js";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function invoke(command, args) {
  const { invoke: tauriInvoke } = await import("@tauri-apps/api/core");
  try {
    return await tauriInvoke(command, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : e?.message || String(e)); // Rust errors arrive as strings
  }
}

const native = {
  capabilities: () => invoke("capabilities"),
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
  setSorting: (enabled) => invoke("set_sorting", { enabled }),
  phone: () => invoke("phone"),
  setPhone: (enabled) => invoke("set_phone", { enabled }),
};

const engine = inTauri ? native : mock;

export const api = {
  ...engine,

  /** The system folder picker; resolves to the new settings, or {cancelled: true}. */
  async chooseDestination() {
    let path = null;
    if (inTauri) {
      const { open } = await import("@tauri-apps/plugin-dialog");
      path = await open({ directory: true, multiple: false, title: "Where should the files go?" });
    } else {
      path = window.prompt("Folder path (browser preview)", "/Users/you/Movies/Offload/Trips");
    }
    if (!path) return { ...(await engine.settings()), cancelled: true };
    return engine.setDestination(String(path));
  },

  /** Show a folder or a file in Finder / Explorer / Files. */
  async reveal(path) {
    const target = path || (await engine.settings()).destination;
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
