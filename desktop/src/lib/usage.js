// "Share usage data" (Settings → General → Help us improve). Off by default.
// While it is on, the window sends Umami a bare event name with the app
// version and the computer's system: never a file, folder, camera, name,
// email or network detail. While it is off, nothing is sent at all.
//
// Nothing is sent from a build either way unless VITE_UMAMI_HOST and
// VITE_UMAMI_SITE were set when it was built. Umami Cloud
// (https://cloud.umami.is) is allowed by the window's connect-src; any other
// host also needs adding there, in tauri.conf.json.

/// <reference types="vite/client" />
export const UMAMI_HOST = String(import.meta.env?.VITE_UMAMI_HOST ?? "").replace(/\/+$/, "");
export const UMAMI_SITE = String(import.meta.env?.VITE_UMAMI_SITE ?? "");

/** The events Offload may send. Anything else is dropped. */
export const EVENTS = ["app_opened", "copy_finished", "copy_failed"];

/** What one event sends, so Settings can show it word for word. */
export function payload(name, { version = "", os = "" } = {}) {
  return {
    type: "event",
    payload: { website: UMAMI_SITE, hostname: "app.offload.desktop", url: "/app", name, data: { version, os } },
  };
}

/**
 * Send one event, only when the person turned sharing on, the event is one
 * of EVENTS and the Umami site is set. Never throws.
 */
export async function track(name, { enabled = false, version = "", os = "", send = globalThis.fetch } = {}) {
  if (!enabled || !EVENTS.includes(name) || !UMAMI_HOST || !UMAMI_SITE || typeof send !== "function") return false;
  try {
    await send(`${UMAMI_HOST}/api/send`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload(name, { version, os })),
    });
    return true;
  } catch {
    return false;
  }
}
