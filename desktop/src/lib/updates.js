// In-app updates: Offload asks the public releases repo for a newer signed
// build (endpoint and public key in tauri.conf.json), downloads it, swaps the
// app in place and restarts. Settings, pairing, licence and cloud
// destinations live outside the app, so they carry over.
import { inTauri } from "$lib/native.js";

/** A newer version, or null (also null outside the app or when offline). */
export async function checkForUpdate() {
  if (!inTauri) return null;
  const { check } = await import("@tauri-apps/plugin-updater");
  return await check(); // throws when the releases repo can't be reached
}

/** Download, install and restart. `progress(fraction | null)` while downloading. */
export async function installAndRestart(update, progress) {
  let total = 0;
  let received = 0;
  await update.downloadAndInstall((event) => {
    if (event.event === "Started") total = event.data.contentLength || 0;
    if (event.event === "Progress") {
      received += event.data.chunkLength;
      progress(total ? received / total : null);
    }
    if (event.event === "Finished") progress(1);
  });
  const { relaunch } = await import("@tauri-apps/plugin-process");
  await relaunch();
}
