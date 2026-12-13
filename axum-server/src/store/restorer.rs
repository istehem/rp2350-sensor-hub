use crate::Measurement;
use aws_sdk_s3::Client;

pub async fn restore(_s3_client: &Client) -> Vec<Measurement> {
    Vec::new()
}
