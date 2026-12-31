//! The camera engine, ported from `desktop/camera/` (Python).
//!
//! Protocol (pure, step 3): `duml`, `manifest`, `models`, `pairing`.
//! Engine (step 4): `ble` (scan + pairing over btleplug), `wifi` (join the
//! camera's network), `datalink` (UDP session + media list), `http`
//! (resumable downloads), `job` (the transfer), `places` (save folder).
//! `support` is the product-facing camera table (which body, which route) and
//! `host` what the running platform can do (desktop, tablet or phone).
//! The stand-in camera the tests use lives in `tests/support/`, not here.

pub mod awdl;
pub mod ble;
pub mod clip_info;
pub mod datalink;
pub mod drives;
pub mod duml;
pub mod fcpxml;
pub mod filmcraft;
pub mod gopro;
pub mod gopro_ble;
pub mod history;
pub mod index;
pub mod host;
pub mod http;
pub mod job;
pub mod manifest;
pub mod models;
pub mod netinfo;
pub mod pairing;
pub mod places;
pub mod power;
pub mod probe;
pub mod support;
pub mod telemetry;
pub mod gpx_file;
pub mod saved;
pub mod similar;
#[cfg(feature = "photo-labels")]
pub mod labels;
pub mod transcribe;
pub mod wifi;
pub mod wifi_cam;
pub mod xmeml;
pub mod waveform;
