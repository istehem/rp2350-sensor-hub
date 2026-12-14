use axum::{
    Router,
    http::{Method, StatusCode, Uri},
    response::IntoResponse,
    routing::{get, post},
};
use axum_server::Measurement;
use axum_server::api::{measurement_snapshots, measurements, version};
use axum_server::static_content;
use axum_server::store::{common::s3_client, persister, restorer};
use axum_server::utils::constants::RING_BUFFER_CAPACITY;
use axum_server::{AppState, Notification};
use ringbuffer::AllocRingBuffer;
use ringbuffer::RingBuffer;
use std::sync::{Arc, Mutex};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::mpsc;
use tokio::sync::mpsc::Sender;
use tokio::task::JoinHandle;
use tower_http::cors::{Any, CorsLayer};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let s3_client = s3_client();
    let restored_measurements = restorer::restore(&s3_client).await;

    let mut initial_measurements: AllocRingBuffer<Measurement> =
        AllocRingBuffer::new(RING_BUFFER_CAPACITY);
    for measurement in restored_measurements {
        initial_measurements.enqueue(measurement);
    }

    let measurements = Arc::new(Mutex::new(initial_measurements));

    let (tx, rx) = mpsc::channel(5);
    let event_listener_handle = tokio::spawn(persister::event_handler(
        s3_client,
        rx,
        measurements.clone(),
    ));

    let state = AppState {
        measurements,
        notifier: tx.clone(),
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET]);

    let app = Router::new()
        .route("/", get(static_content::index))
        .route(
            "/static-content/{*param}",
            get(static_content::static_content),
        )
        .route("/api/version", get(version::version))
        .route(
            "/api/measurements/latest",
            get(measurements::latest_measurement),
        )
        .route("/api/measurements", get(measurements::query_measurements))
        .route(
            "/api/measurement-snapshots",
            get(measurement_snapshots::query_measurement_snapshots),
        )
        .route("/api/measurements", post(measurements::create_measurement))
        .with_state(state)
        .fallback(fallback)
        .layer(cors);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:5000").await.unwrap();

    info!("⚡️Server will listen to port: 5000");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal(tx, event_listener_handle))
        .await
        .unwrap();
}

async fn shutdown_signal(sender: Sender<Notification>, event_listener_handle: JoinHandle<()>) {
    let mut sigterm = signal(SignalKind::terminate()).expect("failed to install signal handler");
    sigterm.recv().await;
    info!("SIGTERM received.");

    if sender.send(Notification::Shutdown).await.is_err() {
        warn!("Failed to send a shutdown notification.");
        info!("Shutting down.");
        return;
    }
    info!("Awaiting the event listener to process the shutdown event.");
    if let Err(err) = event_listener_handle.await {
        warn!(
            "Awaiting the event listener to process the shutdown event failed: {}",
            err
        );
    };

    info!("Shutting down.");
}

async fn fallback(uri: Uri) -> impl IntoResponse {
    let message = format!("No such route: {}", uri.path());
    (
        StatusCode::NOT_FOUND,
        axum::Json(serde_json::json!({ "message": message })),
    )
}
