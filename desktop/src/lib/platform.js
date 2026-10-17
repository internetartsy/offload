// The words and spacing that differ between macOS, Windows and Ubuntu. The
// window, layout and features are the same everywhere; only names change.

const ua = typeof navigator === "undefined" ? "" : navigator.userAgent;

/** "mac", "windows" or "linux". */
export const platform = /Mac/i.test(ua) ? "mac" : /Windows/i.test(ua) ? "windows" : "linux";

/** What the system's file browser is called, for "Show in …" buttons. */
export const fileManager = { mac: "Finder", windows: "File Explorer", linux: "Files" }[platform];

/** Where to allow Offload to use Bluetooth. */
export const bluetoothSettings = {
  mac: "System Settings → Privacy & Security → Bluetooth",
  windows: "Settings → Privacy & security → Bluetooth",
  linux: "Settings → Bluetooth",
}[platform];
