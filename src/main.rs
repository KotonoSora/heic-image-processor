mod models;
mod processor;
mod server;

use anyhow::Result;
use models::ProcessingConfig;
use processor::ImageProcessor;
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

    tracing::info!("Starting image processor...");

    // Create processing config
    let config = ProcessingConfig::default();

    // Process all images on startup
    let processor = ImageProcessor::new(config);
    let processed_images = processor.process_all()?;

    tracing::info!(
        "Image processing complete. {} images processed successfully.",
        processed_images.len()
    );

    // Start web server
    let app = server::create_router(processed_images);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    tracing::info!("Server listening on http://0.0.0.0:3000");
    tracing::info!("API endpoints:");
    tracing::info!("  GET /images - List all processed images");
    tracing::info!("  GET /health - Health check");
    tracing::info!("  GET /original/<filename> - Serve original converted images");
    tracing::info!("  GET /thumbnails/<filename> - Serve thumbnail images");

    axum::serve(listener, app).await?;

    Ok(())
}
