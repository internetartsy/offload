// The words and spacing that differ between macOS, Windows and Ubuntu. The
// window, layout and features are the same everywhere; only names change.

const ua = typeof navigator === "undefined" ? "" : navigator.userAgent;

/** "mac", "windows" or "linux". */
export const platform = /Mac/i.test(ua) ? "mac" : /Windows/i.test(ua) ? "windows" : "linux";

/** What the system's file browser is called, for "Show in …" buttons. */
export const fileManager = { mac: "Finder", windows: "File Explorer", linux: "Files" }[platform];

/** What to do when Bluetooth is blocked or off, in the system's own words. */
export const bluetoothHint = {
  mac: "Switch Offload on in System Settings → Privacy & Security → Bluetooth, then search again.",
  windows: "Turn Bluetooth on in Settings → Bluetooth & devices, then search again.",
  linux: "Turn Bluetooth on in Settings → Bluetooth (and install bluez if it's missing), then search again.",
}[platform];
