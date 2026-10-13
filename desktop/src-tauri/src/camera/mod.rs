//! The camera engine, ported from `desktop/camera/` (Python).
//!
//! Protocol (pure, step 3): `duml`, `manifest`, `models`, `pairing`.
//! Engine (step 4): `ble` (scan + pairing over btleplug), `wifi` (join the
//! camera's network), `datalink` (UDP session + media list), `http`
//! (resumable downloads), `job` (the transfer), `places` (save folder),
//! `simulator` (the demo camera, also used by the tests).

pub mod ble;
pub mod datalink;
pub mod duml;
pub mod http;
pub mod job;
pub mod manifest;
pub mod models;
pub mod pairing;
pub mod places;
pub mod simulator;
pub mod wifi;
