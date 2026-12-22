//! Offload's engine, with no window attached: the camera transfer (`camera`),
//! paid cloud backup (`cloud`), offline licence checks (`license`), app
//! sign-in (`account`), log redaction before a support report leaves the
//! computer (`redact`), and the support bundle that carries the redacted log
//! (`bundle`).
//!
//! The Tauri app (`../src/lib.rs`) is a thin layer of commands over this
//! crate. Nothing here depends on Tauri, so the engine builds, tests and runs
//! from Terminal (`cargo run -p offload-core --example probe_camera`) on any
//! system without a webview.

pub mod account;
pub mod bundle;
pub mod camera;
pub mod cloud;
pub mod license;
pub mod redact;
pub mod usage;
