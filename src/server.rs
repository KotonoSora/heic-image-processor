use crate::models::{ImagesResponse, ProcessedImage};
use axum::{extract::State, http::StatusCode, response::IntoResponse, routing::get, Json, Router};
use std::sync::Arc;
use tower_http::services::ServeDir;

#[derive(Clone)]
pub struct AppState {
    pub processed_images: Arc<Vec<ProcessedImage>>,
}

pub fn create_router(processed_images: Vec<ProcessedImage>) -> Router {
    let state = AppState {
        processed_images: Arc::new(processed_images),
    };

    Router::new()
        .route("/images", get(list_images))
        .route("/health", get(health_check))
        .nest_service("/original", ServeDir::new("build/assets/original"))
        .nest_service("/thumbnails", ServeDir::new("build/assets/thumbnails"))
        .with_state(state)
}

async fn list_images(State(state): State<AppState>) -> impl IntoResponse {
    let response = ImagesResponse {
        total: state.processed_images.len(),
        images: state.processed_images.as_ref().clone(),
    };

    (StatusCode::OK, Json(response))
}

async fn health_check() -> impl IntoResponse {
    (StatusCode::OK, "OK")
}
