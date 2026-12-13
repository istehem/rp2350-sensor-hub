use crate::Measurement;
use aws_sdk_s3::{Client, Config, config::Credentials, error::SdkError};
use aws_types::region::Region;
use chrono::Utc;
use ringbuffer::{AllocRingBuffer, RingBuffer};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::Receiver;
use tracing::{debug, warn};

const RUSTFS_ACCESS_KEY: &str = env!("RUSTFS_ACCESS_KEY");
const RUSTFS_SECRET_KEY: &str = env!("RUSTFS_SECRET_KEY");
const RUSTFS_BUCKET: &str = "measurements";

type BoxError = Box<dyn std::error::Error + Send + Sync>;

struct ObjectKey {
    folder_name: String,
    file_base_name: i64,
}

impl ObjectKey {
    pub fn create() -> Self {
        let utc = Utc::now();
        Self {
            folder_name: utc.format("%Y-%m-%d").to_string(),
            file_base_name: utc.timestamp_millis(),
        }
    }
    pub fn key(&self) -> String {
        format!("{}/{}.json", self.folder_name, self.file_base_name)
    }
}

pub async fn event_handler(
    mut receiver: Receiver<()>,
    measurements: Arc<Mutex<AllocRingBuffer<Measurement>>>,
) {
    let s3_client = s3_client();
    let ensure_bucket_result = ensure_bucket(&s3_client, RUSTFS_BUCKET).await;
    if let Err(err) = ensure_bucket_result {
        warn!(
            "Couldn't find or create a bucket. Data will not be persisted. The error was: {}",
            err
        );
        return;
    }

    let dump_every = 10; //360;
    let mut counter = 0;
    while receiver.recv().await.is_some() {
        counter += 1;
        debug!("Got a notification, counter reached {}.", counter);
        if counter >= dump_every {
            let new_measurements = {
                let lock_result = measurements.lock();
                match lock_result {
                    Ok(measurements) => {
                        let new_measurements = new_measurements(&measurements, &counter);
                        counter = 0;
                        Some(new_measurements)
                    }
                    Err(_) => {
                        warn!("Couldn't acquire the data lock.");
                        None
                    }
                }
            };
            if let Some(new_measurements) = new_measurements {
                dump(&s3_client, new_measurements).await;
            }
        }
    }
}

fn s3_client() -> Client {
    Client::from_conf(s3_config())
}

fn s3_config() -> Config {
    aws_sdk_s3::Config::builder()
        .region(Region::new("us-east-1"))
        .endpoint_url("http://rustfs:9000")
        .credentials_provider(Credentials::new(
            RUSTFS_ACCESS_KEY,
            RUSTFS_SECRET_KEY,
            None,
            None,
            "rustfs",
        ))
        .force_path_style(true)
        .build()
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

async fn ensure_bucket(client: &Client, bucket: &str) -> Result<(), BoxError> {
    match client.head_bucket().bucket(bucket).send().await {
        Ok(_) => {}
        Err(e) => {
            if let SdkError::ServiceError(ref se) = e
                && se.raw().status().as_u16() == 404
            {
                client.create_bucket().bucket(bucket).send().await?;
                return Ok(());
            }
            return Err(Box::new(e));
        }
    }
    Ok(())
}

async fn dump(s3_client: &Client, measurements: Vec<Measurement>) {
    debug!(
        "The threshold is reached, going to dump {} new data sets.",
        measurements.len()
    );
    let result = upload(s3_client, measurements).await;
    match result {
        Ok(_) => debug!("Data was uploaded successfully."),
        Err(err) => warn!("Failed to upload data with error: {}", err),
    }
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
