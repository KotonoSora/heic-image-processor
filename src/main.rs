mod models;
mod processor;
mod server;

use anyhow::Result;
use models::ProcessingConfig;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "image_processor=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("Starting image processor server...");

    // Create processing config
    let config = ProcessingConfig::default();

    // Start web server (no auto-processing)
    let app = server::create_router(config);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    tracing::info!("Server listening on http://0.0.0.0:3000");
    tracing::info!("API endpoints:");
    tracing::info!("  POST /process - Trigger image processing (async)");
    tracing::info!("  GET /process/status - Check if processing is in progress");
    tracing::info!("  GET /images - List all processed images");
    tracing::info!("  GET /health - Health check");
    tracing::info!("  GET /original/<filename> - Serve original converted images");
    tracing::info!("  GET /thumbnails/<filename> - Serve thumbnail images");
    tracing::info!("");
    tracing::info!("Place HEIC files in: assets/todo/");
    tracing::info!("Call POST /process to start conversion");

    axum::serve(listener, app).await?;

    Ok(())
}
