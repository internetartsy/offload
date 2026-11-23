//! What the platform Offload is running on can do.
//!
//! One engine and one window serve five platforms: macOS, Windows, Ubuntu,
//! iPadOS and Android. They differ in three places and no others — how the
//! camera's Wi-Fi is joined, how a save folder is chosen, and whether
//! Bluetooth has to be asked for at runtime — so every platform difference in
//! the engine is named here rather than spelled out again at each call site.
//! The window reads the same answers from `capabilities`; the words that go
//! with them live in `src/lib/platform.js`.
//!
//! Bluetooth, the datalink and the resumable HTTP copy need nothing
//! platform-specific: btleplug covers all five, and sockets are sockets.

use serde::Serialize;

/// How big the screen the window has to fit, which decides the layout the
/// interface picks. The desktop build is always `Desktop`; the iOS build is
/// for iPad (`TARGETED_DEVICE_FAMILY` in the generated Xcode project) and the
/// Android build for tablets (`sw600dp` and up), so both are `Tablet`. The
/// window narrows this further from the real window size
/// (`src/lib/tablets.js`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    Desktop,
    Tablet,
}

/// How this platform gets onto the camera's access point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Join {
    /// A system command does it: `networksetup`, `nmcli`, `netsh wlan`.
    Command,
    /// Only the OS's own API can: `NEHotspotConfiguration` on iPadOS,
    /// `WifiNetworkSpecifier` on Android. Until that native call is in the
    /// tree the person joins from Settings and the copy carries on by itself.
    Native,
}

/// Where a copy is allowed to land.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveTo {
    /// Any folder the person picks, remembered between runs.
    AnyFolder,
    /// A folder inside the app's own space, visible in Files (iPadOS) or the
    /// gallery and Downloads (Android). No arbitrary path exists to pick.
    AppFolder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Host {
    pub os: &'static str,
    pub form: Form,
    pub join: Join,
    pub save_to: SaveTo,
    /// The OS asks the person for Bluetooth the first time Offload scans.
    pub asks_for_bluetooth: bool,
    /// Offload has copied from a real camera on this platform.
    pub verified: bool,
}

/// The platform this build is running on.
pub fn current() -> Host {
    of(std::env::consts::OS)
}

/// The answers for a named platform, so tests cover all five from anywhere.
pub fn of(os: &str) -> Host {
    match os {
        "macos" => Host { os: "macos", form: Form::Desktop, join: Join::Command, save_to: SaveTo::AnyFolder, asks_for_bluetooth: true, verified: true },
        "windows" => Host { os: "windows", form: Form::Desktop, join: Join::Command, save_to: SaveTo::AnyFolder, asks_for_bluetooth: false, verified: false },
        "linux" => Host { os: "linux", form: Form::Desktop, join: Join::Command, save_to: SaveTo::AnyFolder, asks_for_bluetooth: false, verified: false },
        "ios" => Host { os: "ios", form: Form::Tablet, join: Join::Native, save_to: SaveTo::AppFolder, asks_for_bluetooth: true, verified: false },
        "android" => Host { os: "android", form: Form::Tablet, join: Join::Native, save_to: SaveTo::AppFolder, asks_for_bluetooth: true, verified: false },
        // Something the app was never built for (a BSD, say). It still has
        // folders, so the picker stays; what it cannot be trusted with is the
        // Wi-Fi join, which falls through to the manual one.
        _ => Host { os: "unknown", form: Form::Desktop, join: Join::Native, save_to: SaveTo::AnyFolder, asks_for_bluetooth: false, verified: false },
    }
}

impl Host {
    /// True where a tap on "Connect" can put the device on the camera's
    /// network without the person leaving Offload.
    pub fn joins_wifi_itself(self) -> bool {
        self.join == Join::Command
    }
}

/// Every platform the app is built for, for the docs and the platform table.
pub const PLATFORMS: [&str; 5] = ["macos", "windows", "linux", "ios", "android"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_platform_has_an_answer_for_all_three_differences() {
        for os in PLATFORMS {
            let host = of(os);
            assert_eq!(host.os, os);
            // A tablet never gets a free-folder picker, and a desktop always does.
            match host.form {
                Form::Desktop => assert_eq!(host.save_to, SaveTo::AnyFolder),
                Form::Tablet => assert_eq!(host.save_to, SaveTo::AppFolder),
            }
        }
    }

    #[test]
    fn only_the_desktops_join_wifi_by_command() {
        assert!(of("macos").joins_wifi_itself());
        assert!(of("windows").joins_wifi_itself());
        assert!(of("linux").joins_wifi_itself());
        assert!(!of("ios").joins_wifi_itself());
        assert!(!of("android").joins_wifi_itself());
    }

    #[test]
    fn macos_is_the_only_platform_tested_on_hardware() {
        let tested: Vec<&str> = PLATFORMS.into_iter().filter(|os| of(os).verified).collect();
        assert_eq!(tested, ["macos"]);
    }

    #[test]
    fn an_unknown_platform_still_answers() {
        let host = of("freebsd");
        assert_eq!(host.os, "unknown");
        // No automatic Wi-Fi join, nothing claimed as tested, but a desktop's
        // folder picker still works — so the same invariant holds.
        assert!(!host.joins_wifi_itself());
        assert!(!host.verified);
        assert_eq!((host.form, host.save_to), (Form::Desktop, SaveTo::AnyFolder));
    }
}
