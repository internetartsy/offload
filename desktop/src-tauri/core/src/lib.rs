//! Offload's engine, with no window attached: the camera transfer (`camera`),
//! paid cloud backup (`cloud`) and offline licence checks (`license`).
//!
//! The Tauri app (`../src/lib.rs`) is a thin layer of commands over this
//! crate. Nothing here depends on Tauri, so the engine builds, tests and runs
//! from Terminal (`cargo run -p offload-core --example probe_camera`) on any
//! system without a webview.

pub mod camera;
pub mod cloud;
pub mod license;
