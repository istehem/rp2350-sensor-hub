use chrono::{DateTime, Utc};
use ringbuffer::AllocRingBuffer;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::Sender;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Measurement {
    pub date: DateTime<Utc>,
    pub temperature: f64,
    pub humidity: f64,
}

#[derive(PartialEq)]
pub enum Notification {
    MeasurementCreated,
    Shutdown,
}

#[derive(Clone)]
pub struct AppState {
    pub measurements: Arc<Mutex<AllocRingBuffer<Measurement>>>,
    pub notifier: Sender<Notification>,
}

#[derive(Deserialize)]
pub struct Params {
    pub downsample: Option<usize>,
}

pub mod utils {
    pub mod chunk;
    pub mod constants;
}

pub mod store {
    pub mod common;
    pub mod persister;
    pub mod restorer;
}

pub mod api {
    pub mod error;
    pub mod measurement_snapshots;
    pub mod measurements;
    pub mod version;
}

pub mod static_content;
