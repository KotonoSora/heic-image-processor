use crate::models::{
    ImagesResponse, ProcessResponse, ProcessStatusResponse, ProcessedImage, ProcessingConfig,
};
use crate::processor::ImageProcessor;
use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use std::sync::{Arc, Mutex};
use tokio::sync::RwLock;
use tower_http::services::ServeDir;

#[derive(Clone)]
pub struct AppState {
    pub processed_images: Arc<Mutex<Vec<ProcessedImage>>>,
    pub processor: Arc<ImageProcessor>,
    pub is_processing: Arc<RwLock<bool>>,
}

pub fn create_router(config: ProcessingConfig) -> Router {
    let processor = ImageProcessor::new(config);

    // Ensure directories exist
    if let Err(e) = processor.ensure_directories() {
        tracing::error!("Failed to create directories: {}", e);
    }

    let state = AppState {
        processed_images: Arc::new(Mutex::new(Vec::new())),
        processor: Arc::new(processor),
        is_processing: Arc::new(RwLock::new(false)),
    };

    Router::new()
        .route("/images", get(list_images))
        .route("/process", post(process_images))
        .route("/process/status", get(process_status))
        .route("/health", get(health_check))
        .nest_service("/original", ServeDir::new("build/assets/original"))
        .nest_service("/thumbnails", ServeDir::new("build/assets/thumbnails"))
        .with_state(state)
}

async fn list_images(State(state): State<AppState>) -> impl IntoResponse {
    let images = state.processed_images.lock().unwrap();

    let response = ImagesResponse {
        total: images.len(),
        images: images.clone(),
    };

    (StatusCode::OK, Json(response))
}

async fn process_images(State(state): State<AppState>) -> impl IntoResponse {
    // Check if already processing
    let mut is_processing = state.is_processing.write().await;

    if *is_processing {
        let response = ProcessResponse {
            success: false,
            message: "Processing already in progress. Please wait for current batch to complete."
                .to_string(),
        };
        return (StatusCode::CONFLICT, Json(response));
    }

    // Set processing flag
    *is_processing = true;
    drop(is_processing); // Release write lock

    // Spawn background task for processing
    let state_clone = state.clone();
    tokio::spawn(async move {
        tracing::info!("Starting background image processing...");

        match state_clone.processor.process_all() {
            Ok((new_images, failed_count)) => {
                let processed_count = new_images.len();

                // Add new images to the list
                {
                    let mut images = state_clone.processed_images.lock().unwrap();
                    images.extend(new_images.clone());
                }

                tracing::info!(
                    "✅ Background processing complete: {} successful, {} failed",
                    processed_count,
                    failed_count
                );
            }
            Err(e) => {
                tracing::error!("❌ Background processing failed: {}", e);
            }
        }

        // Reset processing flag
        let mut is_processing = state_clone.is_processing.write().await;
        *is_processing = false;
        tracing::info!("Processing flag reset, ready for next batch");
    });

    let response = ProcessResponse {
        success: true,
        message: "Processing started in background. Check /process/status for progress."
            .to_string(),
    };

    (StatusCode::ACCEPTED, Json(response))
}

async fn process_status(State(state): State<AppState>) -> impl IntoResponse {
    let is_processing = state.is_processing.read().await;

    let response = ProcessStatusResponse {
        is_processing: *is_processing,
        message: if *is_processing {
            "Processing in progress...".to_string()
        } else {
            "No processing in progress. Ready to process new images.".to_string()
        },
    };

    (StatusCode::OK, Json(response))
}

async fn health_check() -> impl IntoResponse {
    (StatusCode::OK, "OK")
}
