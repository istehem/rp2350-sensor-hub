use crate::store::common::{BoxError, ObjectKey, ensure_bucket};
use crate::utils::constants::{PERSIST_DATA_EVERY, RUSTFS_BUCKET};
use crate::{Measurement, Notification};
use aws_sdk_s3::Client;
use ringbuffer::{AllocRingBuffer, RingBuffer};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::Receiver;
use tracing::{debug, warn};

pub async fn event_handler(
    s3_client: Client,
    mut receiver: Receiver<Notification>,
    measurements: Arc<Mutex<AllocRingBuffer<Measurement>>>,
) {
    let ensure_bucket_result = ensure_bucket(&s3_client, RUSTFS_BUCKET).await;
    if let Err(err) = ensure_bucket_result {
        warn!(
            "Couldn't find or create a bucket. Data will not be persisted. The error was: {}",
            err
        );
        return;
    }

    let mut counter = 0;
    while let Some(notification) = receiver.recv().await {
        if notification == Notification::MeasurementCreated {
            counter += 1;
            debug!(
                "Got a measurement created notification, counter reached: {}.",
                counter
            );
        }
        if counter >= PERSIST_DATA_EVERY || notification == Notification::Shutdown {
            let new_measurements = {
                let lock_result = measurements.lock();
                match lock_result {
                    Ok(measurements) => {
                        let new_measurements = new_measurements(&measurements, &counter);
                        Some(new_measurements)
                    }
                    Err(_) => {
                        warn!("Couldn't acquire the data lock.");
                        None
                    }
                }
            };
            if let Some(new_measurements) = new_measurements
                && dump(&s3_client, new_measurements).await
            {
                counter = 0;
            }
        }
        if notification == Notification::Shutdown {
            return;
        }
    }
}

fn new_measurements(
    measurements: &AllocRingBuffer<Measurement>,
    new_data_count: &i32,
) -> Vec<Measurement> {
    let new_measurements: Vec<Measurement> = (1..=*new_data_count)
        .rev()
        .filter_map(|i| measurements.get_signed(-(i as isize)).copied())
        .collect();
    new_measurements
}

async fn dump(s3_client: &Client, measurements: Vec<Measurement>) -> bool {
    debug!("Going to dump {} new data sets.", measurements.len());
    let result = upload(s3_client, measurements).await;
    match result {
        Ok(_) => debug!("Data was uploaded successfully."),
        Err(err) => {
            warn!("Failed to upload data with error: {}", err);
            return false;
        }
    }
    true
}

async fn upload(s3_client: &Client, measurements: Vec<Measurement>) -> Result<(), BoxError> {
    let json_bytes = serde_json::to_vec(&measurements)?;

    s3_client
        .put_object()
        .bucket(RUSTFS_BUCKET)
        .key(ObjectKey::create().key())
        .body(json_bytes.into())
        .send()
        .await?;
    Ok(())
}
