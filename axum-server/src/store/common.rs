use aws_sdk_s3::error::SdkError;
use aws_sdk_s3::{Client, Config, config::Credentials};
use aws_types::region::Region;
use chrono::{DateTime, Utc};

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

const RUSTFS_ACCESS_KEY: &str = env!("RUSTFS_ACCESS_KEY");
const RUSTFS_SECRET_KEY: &str = env!("RUSTFS_SECRET_KEY");
pub const RUSTFS_BUCKET: &str = "measurements";

pub struct ObjectKey {
    pub folder_name: String,
    file_base_name: i64,
}

pub fn folder_name(datetime: DateTime<Utc>) -> String {
    datetime.format("%Y-%m-%d").to_string()
}

impl ObjectKey {
    pub fn create() -> Self {
        let utc = Utc::now();
        Self {
            folder_name: folder_name(utc),
            file_base_name: utc.timestamp_millis(),
        }
    }

    pub fn key(&self) -> String {
        format!("{}/{}.json", self.folder_name, self.file_base_name)
    }
}

pub fn s3_client() -> Client {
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

pub async fn ensure_bucket(client: &Client, bucket: &str) -> Result<(), BoxError> {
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
