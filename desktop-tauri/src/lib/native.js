// The one place the interface talks to the Rust side. Outside Tauri (plain
// `npm run dev` in a browser) every call falls back, so the screens can be
// designed without the native shell.
const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function invoke(command, args) {
  const { invoke: tauriInvoke } = await import("@tauri-apps/api/core");
  return tauriInvoke(command, args);
}

/** The app's version from Cargo.toml (the browser preview says so instead). */
export async function appVersion() {
  if (!inTauri) return "browser preview";
  return invoke("app_version");
}
