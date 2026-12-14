use crate::Measurement;
use crate::store::common::{BoxError, folder_name};
use crate::utils::constants::{RING_BUFFER_CAPACITY, RUSTFS_BUCKET};
use aws_sdk_s3::Client;
use chrono::{Duration, Utc};
use tracing::warn;

pub async fn restore(s3_client: &Client) -> Vec<Measurement> {
    match get_most_recent_measurements(s3_client).await {
        Ok(measurements) => measurements,
        Err(err) => {
            warn!(
                "Couldn't restore measurements from the bucket. The error was: {}",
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

    let mut keys_today = list_for_date(s3_client, &today).await?;
    keys_today.reverse();
    let mut keys_yesterday = list_for_date(s3_client, &yesterday).await?;
    keys_yesterday.reverse();

    let mut keys = Vec::new();
    keys.extend(keys_today);
    keys.extend(keys_yesterday);

    let measurements = newest_from_s3_in_chronological_order(s3_client, &keys).await?;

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

async fn newest_from_s3_in_chronological_order(
    s3_client: &Client,
    desc_ordered_keys: &[String],
) -> Result<Vec<Measurement>, BoxError> {
    let mut result = Vec::new();
    for key in desc_ordered_keys {
        let resp = s3_client
            .get_object()
            .bucket(RUSTFS_BUCKET)
            .key(key)
            .send()
            .await?;
        let bytes: Vec<u8> = resp.body.collect().await?.to_vec();
        let mut measurements: Vec<Measurement> = serde_json::from_slice(&bytes)?;
        measurements.reverse();
        result.extend(measurements);
        if result.len() >= RING_BUFFER_CAPACITY {
            break;
        }
    }
    result.reverse(); // chronological order
    Ok(result)
}
