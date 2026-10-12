//! The camera protocol, ported from `desktop/camera/` (Python).
//!
//! Step 3 holds the pure parts: DUML framing, the media-list decoder, camera
//! models and the pairing state machine. Bluetooth, Wi-Fi, the UDP datalink
//! and the transfer job arrive in step 4.

pub mod duml;
pub mod manifest;
pub mod models;
pub mod pairing;
