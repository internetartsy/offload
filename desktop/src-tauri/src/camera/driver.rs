//! Multi-brand camera driver abstraction.
//!
//! Provides a unified interface for disparate action and pocket camera architectures:
//! - DJI DUML over TCP/UDP (`DjiDriver`)
//! - Open GoPro REST API over HTTP (`OpenGoProDriver`)
//! - Generic HTTP streaming for HoverAir Versa, Feiyu Pocket 3, and AgfaPhoto (`GenericHttpDriver`)
//! - Local phone relay over TLS WebSockets (`PhoneRelayDriver`)
//!
//! **Not wired in yet.** The live copy still runs through `job::DjiSource`.
//! Until a driver talks to a real camera, every call answers
//! `DriverError::NotImplemented`, never made-up battery or storage numbers,
//! so nothing built on this can show a reading the camera never gave.

use std::fmt;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use super::models::CameraModel;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraDeviceStatus {
    pub brand: String,
    pub model: String,
    pub battery: Option<u8>,
    pub storage_free_bytes: Option<u64>,
    pub storage_total_bytes: Option<u64>,
    pub is_recording: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteClip {
    pub id: String,
    pub filename: String,
    pub size_bytes: u64,
    pub created_at: Option<String>,
    pub duration_seconds: Option<u32>,
    pub resolution: Option<String>,
    pub download_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriverError {
    Network(String),
    Protocol(String),
    Busy,
    Auth(String),
    /// This driver does not talk to the camera yet.
    NotImplemented(&'static str),
}

impl fmt::Display for DriverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DriverError::Network(s) => write!(f, "Network error: {s}"),
            DriverError::Protocol(s) => write!(f, "Protocol error: {s}"),
            DriverError::Busy => write!(f, "Camera is busy or recording"),
            DriverError::Auth(s) => write!(f, "Authentication or pairing failed: {s}"),
            DriverError::NotImplemented(brand) => write!(f, "{brand} cameras aren't supported by this driver yet"),
        }
    }
}

impl std::error::Error for DriverError {}

#[async_trait]
pub trait CameraDriver: Send + Sync {
    fn brand(&self) -> &'static str;
    fn model_name(&self) -> &str;
    async fn probe(&self, host: &str) -> Result<CameraDeviceStatus, DriverError>;
    async fn list_clips(&self, host: &str) -> Result<Vec<RemoteClip>, DriverError>;
    async fn stream_chunk(&self, url: &str, offset: u64, length: u32) -> Result<Vec<u8>, DriverError>;
}

// ---------------------------------------------------------------------------
// 1. DJI Driver (DUML / Datalink)
// ---------------------------------------------------------------------------
pub struct DjiDriver {
    pub model: CameraModel,
}

impl DjiDriver {
    pub fn new(model: CameraModel) -> Self {
        Self { model }
    }
}

#[async_trait]
impl CameraDriver for DjiDriver {
    fn brand(&self) -> &'static str {
        "dji"
    }

    fn model_name(&self) -> &str {
        &self.model.name
    }

    async fn probe(&self, _host: &str) -> Result<CameraDeviceStatus, DriverError> {
        Err(DriverError::NotImplemented("DJI"))
    }

    async fn list_clips(&self, _host: &str) -> Result<Vec<RemoteClip>, DriverError> {
        Err(DriverError::NotImplemented("DJI"))
    }

    async fn stream_chunk(&self, _url: &str, _offset: u64, _length: u32) -> Result<Vec<u8>, DriverError> {
        Err(DriverError::NotImplemented("DJI"))
    }
}

// ---------------------------------------------------------------------------
// 2. Open GoPro Driver (REST API on 10.5.5.9:8080)
// ---------------------------------------------------------------------------
pub struct OpenGoProDriver {
    pub model: CameraModel,
}

impl OpenGoProDriver {
    pub fn new(model: CameraModel) -> Self {
        Self { model }
    }
}

#[async_trait]
impl CameraDriver for OpenGoProDriver {
    fn brand(&self) -> &'static str {
        "gopro"
    }

    fn model_name(&self) -> &str {
        &self.model.name
    }

    async fn probe(&self, _host: &str) -> Result<CameraDeviceStatus, DriverError> {
        Err(DriverError::NotImplemented("GoPro"))
    }

    async fn list_clips(&self, _host: &str) -> Result<Vec<RemoteClip>, DriverError> {
        Err(DriverError::NotImplemented("GoPro"))
    }

    async fn stream_chunk(&self, _url: &str, _offset: u64, _length: u32) -> Result<Vec<u8>, DriverError> {
        Err(DriverError::NotImplemented("GoPro"))
    }
}

// ---------------------------------------------------------------------------
// 3. Generic HTTP Driver (HoverAir Versa, Feiyu Pocket 3, AgfaPhoto)
// ---------------------------------------------------------------------------
pub struct GenericHttpDriver {
    pub model: CameraModel,
}

impl GenericHttpDriver {
    pub fn new(model: CameraModel) -> Self {
        Self { model }
    }
}

#[async_trait]
impl CameraDriver for GenericHttpDriver {
    fn brand(&self) -> &'static str {
        self.model.brand
    }

    fn model_name(&self) -> &str {
        &self.model.name
    }

    async fn probe(&self, _host: &str) -> Result<CameraDeviceStatus, DriverError> {
        Err(DriverError::NotImplemented("HoverAir, Feiyu and AgfaPhoto"))
    }

    async fn list_clips(&self, _host: &str) -> Result<Vec<RemoteClip>, DriverError> {
        Err(DriverError::NotImplemented("HoverAir, Feiyu and AgfaPhoto"))
    }

    async fn stream_chunk(&self, _url: &str, _offset: u64, _length: u32) -> Result<Vec<u8>, DriverError> {
        Err(DriverError::NotImplemented("HoverAir, Feiyu and AgfaPhoto"))
    }
}

// ---------------------------------------------------------------------------
// 4. Phone Relay Driver (Insta360 / Fallback)
// ---------------------------------------------------------------------------
pub struct PhoneRelayDriver {
    pub model: CameraModel,
}

impl PhoneRelayDriver {
    pub fn new(model: CameraModel) -> Self {
        Self { model }
    }
}

#[async_trait]
impl CameraDriver for PhoneRelayDriver {
    fn brand(&self) -> &'static str {
        "relay"
    }

    fn model_name(&self) -> &str {
        &self.model.name
    }

    async fn probe(&self, _host: &str) -> Result<CameraDeviceStatus, DriverError> {
        Err(DriverError::NotImplemented("Phone relay"))
    }

    async fn list_clips(&self, _host: &str) -> Result<Vec<RemoteClip>, DriverError> {
        Err(DriverError::NotImplemented("Phone relay"))
    }

    async fn stream_chunk(&self, _url: &str, _offset: u64, _length: u32) -> Result<Vec<u8>, DriverError> {
        Err(DriverError::NotImplemented("Phone relay"))
    }
}

/// Instantiate the correct driver for a detected camera model.
pub fn driver_for(model: &CameraModel) -> Box<dyn CameraDriver> {
    match model.brand {
        "dji" => Box::new(DjiDriver::new(model.clone())),
        "gopro" => Box::new(OpenGoProDriver::new(model.clone())),
        "hoverair" | "feiyu" | "agfaphoto" => Box::new(GenericHttpDriver::new(model.clone())),
        _ => Box::new(PhoneRelayDriver::new(model.clone())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn driver_factory_selects_dji_for_osmo() {
        let m = CameraModel {
            name: "Osmo Pocket 4 Pro".into(),
            model_id: Some(0x0022),
            datalink_port: 9004,
            tcp_poke: true,
            verified: true,
            single_sd: false,
            pairing_token: "osmo",
            brand: "dji",
        };
        let driver = driver_for(&m);
        assert_eq!(driver.brand(), "dji");
        assert_eq!(driver.model_name(), "Osmo Pocket 4 Pro");
        // Not wired to a camera yet: it must say so, not invent a reading.
        assert!(matches!(driver.probe("192.168.2.1").await, Err(DriverError::NotImplemented(_))));
    }

    #[tokio::test]
    async fn driver_factory_selects_generic_http_for_hoverair_and_feiyu() {
        let hover = CameraModel {
            name: "HoverAir Versa".into(),
            model_id: Some(0x0201),
            datalink_port: 80,
            tcp_poke: false,
            verified: false,
            single_sd: true,
            pairing_token: "hoverair",
            brand: "hoverair",
        };
        let d_hover = driver_for(&hover);
        assert_eq!(d_hover.brand(), "hoverair");
        assert_eq!(d_hover.model_name(), "HoverAir Versa");

        let feiyu = CameraModel {
            name: "Feiyu Pocket 3".into(),
            model_id: Some(0x0103),
            datalink_port: 8080,
            tcp_poke: false,
            verified: false,
            single_sd: true,
            pairing_token: "feiyu",
            brand: "feiyu",
        };
        let d_feiyu = driver_for(&feiyu);
        assert_eq!(d_feiyu.brand(), "feiyu");
        assert_eq!(d_feiyu.model_name(), "Feiyu Pocket 3");
    }
}
