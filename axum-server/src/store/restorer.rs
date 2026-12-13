use crate::Measurement;
use crate::store::common::{BoxError, RUSTFS_BUCKET, folder_name};
use crate::utils::constants::RING_BUFFER_CAPACITY;
use aws_sdk_s3::Client;
use chrono::{Duration, Utc};
use tracing::warn;
pub async fn restore(s3_client: &Client) -> Vec<Measurement> {
    match get_most_recent_measurements(s3_client).await {
        Ok(measurements) => measurements,
        Err(err) => {
            warn!(
                "Couldn't restore measurements from the bucket. The error was {}",
                err
            );
            Vec::new()
        }
    }
}

async fn get_most_recent_measurements(s3_client: &Client) -> Result<Vec<Measurement>, BoxError> {
    let datetime = Utc::now();
    let today = folder_name(datetime);
    let yesterday = folder_name(datetime - Duration::days(1));

    let mut keys = list_for_date(s3_client, &today).await?;
    keys.extend(list_for_date(s3_client, &yesterday).await?);
    keys.reverse(); // iterate newest-first for early break

    let mut measurements = get_from_s3(s3_client, &keys).await?;
    measurements.reverse(); // chronological order

    Ok(measurements)
}

async fn list_for_date(s3_client: &Client, date_folder: &str) -> Result<Vec<String>, BoxError> {
    let resp = s3_client
        .list_objects_v2()
        .bucket(RUSTFS_BUCKET)
        .prefix(format!("{}/", date_folder))
        .send()
        .await?;

    let keys: Vec<String> = resp
        .contents()
        .iter()
        .flat_map(aws_sdk_s3::types::Object::key)
        .map(ToString::to_string)
        .collect();

    Ok(keys)
}

async fn get_from_s3(s3_client: &Client, keys: &[String]) -> Result<Vec<Measurement>, BoxError> {
    let mut result = Vec::new();
    for key in keys {
        if result.len() >= RING_BUFFER_CAPACITY {
            break;
        }
        let resp = s3_client
            .get_object()
            .bucket(RUSTFS_BUCKET)
            .key(key)
            .send()
            .await?;
        let bytes: Vec<u8> = resp.body.collect().await?.to_vec();
        let measurements: Vec<Measurement> = serde_json::from_slice(&bytes)?;
        result.extend(measurements);
    }
    Ok(result)
}
