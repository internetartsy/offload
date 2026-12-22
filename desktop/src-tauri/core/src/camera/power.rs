//! This computer's own battery, as opposed to the camera's (`Job::set_battery`).
//! A long wireless copy on a laptop that is low and unplugged can stop
//! halfway when the laptop sleeps, so a copy starts with a word about it.
//!
//! Read with starship-battery on macOS, Windows and Linux. iPadOS and Android
//! report nothing here: those builds have no such crate and the system shows
//! its own battery warnings.

use serde::Serialize;

/// Below this, unplugged, a copy start gets a warning.
pub const LOW_PERCENT: u8 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Battery {
    pub percent: u8,
    /// On power: charging, full or held at a charge limit.
    pub plugged_in: bool,
}

impl Battery {
    /// The line for the log and the window, when one is due.
    pub fn warning(&self) -> Option<String> {
        (!self.plugged_in && self.percent < LOW_PERCENT).then(|| {
            format!("this computer's battery is at {}% and not charging; plug it in so a long copy isn't cut short by sleep", self.percent)
        })
    }
}

/// The first battery, if this computer has one. Desktops and the test
/// machines have none, which is `None`, not an error.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn read() -> Option<Battery> {
    use starship_battery::units::ratio::percent;
    use starship_battery::State;
    let manager = starship_battery::Manager::new().ok()?;
    let battery = manager.batteries().ok()?.flatten().next()?;
    let level = battery.state_of_charge().get::<percent>().round().clamp(0.0, 100.0);
    let plugged_in = matches!(battery.state(), State::Charging | State::Full | State::Paused);
    // A float from 0 to 100 after the clamp, so the cast can't wrap.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(Battery { percent: level as u8, plugged_in })
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn read() -> Option<Battery> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_low_and_unplugged_gets_a_warning() {
        let low = Battery { percent: 12, plugged_in: false };
        assert!(low.warning().unwrap().contains("12%"));
        assert_eq!(Battery { percent: 12, plugged_in: true }.warning(), None);
        assert_eq!(Battery { percent: 20, plugged_in: false }.warning(), None);
    }

    #[test]
    fn reading_the_real_battery_never_panics() {
        let _ = read();
    }
}
