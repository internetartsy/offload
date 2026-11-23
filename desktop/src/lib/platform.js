// The words and spacing that differ between the five platforms Offload runs
// on: macOS, Windows, Ubuntu, iPadOS and Android. The screens, the engine and
// every feature are the same everywhere; names, tap targets and how the Wi-Fi
// is joined are what change.
//
// The engine knows the real answer and sends it in `capabilities.host`
// (`camera::host` in Rust). What is here is the guess the window starts from,
// read off the user agent, so the first paint is right before that arrives.

const ua = typeof navigator === "undefined" ? "" : navigator.userAgent;
const touch = typeof navigator === "undefined" ? 0 : navigator.maxTouchPoints || 0;

// An iPad's WKWebView claims to be a Mac, as Safari has since iPadOS 13; the
// touch points are what gives it away.
const isIpad = /iPad/i.test(ua) || (/Macintosh/i.test(ua) && touch > 1);

/** "mac", "windows", "linux", "ipad" or "android". */
export const platform = /Android/i.test(ua) ? "android" : isIpad ? "ipad" : /Mac/i.test(ua) ? "mac" : /Windows/i.test(ua) ? "windows" : "linux";

/** The same platform in the engine's words (`std::env::consts::OS`). */
export const os = { mac: "macos", windows: "windows", linux: "linux", ipad: "ios", android: "android" }[platform];

/** What the system's file browser is called, for "Show in …" buttons. */
export const fileManager = { mac: "Finder", windows: "File Explorer", linux: "Files", ipad: "Files", android: "Files" }[platform];

/** What to do when Bluetooth is blocked or off, in the system's own words. */
export const bluetoothHint = {
  mac: "Switch Offload on in System Settings → Privacy & Security → Bluetooth, then search again.",
  windows: "Turn Bluetooth on in Settings → Bluetooth & devices, then search again.",
  linux: "Turn Bluetooth on in Settings → Bluetooth (and install bluez if it's missing), then search again.",
  ipad: "Allow Bluetooth in Settings → Offload, then search again.",
  android: "Allow Nearby devices in Settings → Apps → Offload → Permissions, then search again.",
}[platform];

/**
 * How to get onto the camera's own network when the app can't do it itself.
 * Only the desktops have a command for it; on a tablet the person taps the
 * camera's network in Settings and the copy carries on by itself.
 */
export const wifiHint = {
  ipad: "Open Settings → Wi-Fi, tap the camera's network, then come back to Offload.",
  android: "Open Settings → Network & internet → Internet, tap the camera's network, then come back to Offload.",
}[platform];
