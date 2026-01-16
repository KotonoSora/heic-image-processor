use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessedImage {
    pub id: Uuid,
    pub original: String,
    pub thumbnail: String,
    pub sizes: ThumbnailSizes,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThumbnailSizes {
    pub s: String,
    pub m: String,
    pub l: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImagesResponse {
    pub images: Vec<ProcessedImage>,
    pub total: usize,
}

#[derive(Debug, Clone)]
pub struct ProcessingConfig {
    pub assets_dir: PathBuf,
    pub output_base_dir: PathBuf,
    pub original_quality: u8,
    pub thumbnail_quality: u8,
    pub batch_size: usize,
    pub thumbnail_sizes: ImageSizes,
}

#[derive(Debug, Clone)]
pub struct ImageSizes {
    pub small: u32,
    pub medium: u32,
    pub large: u32,
    pub default_thumbnail: u32,
}

impl Default for ProcessingConfig {
    fn default() -> Self {
        Self {
            assets_dir: PathBuf::from("assets"),
            output_base_dir: PathBuf::from("build/assets"),
            original_quality: 90,
            thumbnail_quality: 80,
            batch_size: 5,
            thumbnail_sizes: ImageSizes {
                small: 200,
                medium: 600,
                large: 1200,
                default_thumbnail: 600, // Default thumbnail same as medium
            },
        }
    }
}

#[derive(Debug)]
pub enum ImageFormat {
    Jpeg,
    Png,
}

impl ImageFormat {
    pub fn extension(&self) -> &str {
        match self {
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Png => "png",
        }
    }
}
