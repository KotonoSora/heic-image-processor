use crate::models::{ImageFormat, ProcessedImage, ProcessingConfig, ThumbnailSizes};
use anyhow::{Context, Result};
use image::{DynamicImage, GenericImageView, ImageFormat as ImageLibFormat};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use uuid::Uuid;
use walkdir::WalkDir;

pub struct ImageProcessor {
    config: ProcessingConfig,
}

impl ImageProcessor {
    pub fn new(config: ProcessingConfig) -> Self {
        Self { config }
    }

    /// Find all HEIC/HEIF files in assets directory
    pub fn find_source_images(&self) -> Result<Vec<PathBuf>> {
        let mut images = Vec::new();

        for entry in WalkDir::new(&self.config.assets_dir)
            .follow_links(true)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if entry.file_type().is_file() {
                if let Some(ext) = entry.path().extension() {
                    let ext_lower = ext.to_string_lossy().to_lowercase();
                    if ext_lower == "heic" || ext_lower == "heif" {
                        images.push(entry.path().to_path_buf());
                    }
                }
            }
        }

        Ok(images)
    }

    /// Process all images in batches
    pub fn process_all(&self) -> Result<Vec<ProcessedImage>> {
        let source_images = self.find_source_images()?;
        tracing::info!("Found {} HEIC/HEIF images to process", source_images.len());

        let mut processed_images = Vec::new();
        let batches: Vec<_> = source_images.chunks(self.config.batch_size).collect();

        for (batch_idx, batch) in batches.iter().enumerate() {
            tracing::info!(
                "Processing batch {}/{} ({} images)",
                batch_idx + 1,
                batches.len(),
                batch.len()
            );

            for image_path in batch.iter() {
                match self.process_single_image(image_path) {
                    Ok(processed) => {
                        tracing::info!("✓ Processed: {:?}", image_path.file_name());
                        processed_images.push(processed);
                    }
                    Err(e) => {
                        tracing::warn!("✗ Failed to process {:?}: {}", image_path, e);
                        // Skip and continue with next image
                        continue;
                    }
                }
            }
        }

        tracing::info!(
            "Processing complete: {}/{} images successful",
            processed_images.len(),
            source_images.len()
        );

        Ok(processed_images)
    }

    /// Process a single image: decode HEIC, convert, create thumbnails
    fn process_single_image(&self, source_path: &Path) -> Result<ProcessedImage> {
        // Create a temporary file for the converted image
        let temp_dir = tempfile::tempdir()?;
        let temp_png = temp_dir.path().join("converted.png");

        // Use ImageMagick to convert HEIC to PNG (preserves transparency)
        let output = Command::new("magick")
            .arg("convert")
            .arg(source_path)
            .arg(&temp_png)
            .output()
            .context("Failed to execute ImageMagick. Is it installed?")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("ImageMagick conversion failed: {}", stderr);
        }

        // Load the converted image
        let img = image::open(&temp_png).context("Failed to open converted image")?;

        // Determine format based on transparency
        let has_transparency = self.has_transparency(&img);
        let format = if has_transparency {
            ImageFormat::Png
        } else {
            ImageFormat::Jpeg
        };

        // Generate UUID for this image
        let id = Uuid::new_v4();
        let filename = format!("{}.{}", id, format.extension());

        // Create output directories if they don't exist
        self.ensure_output_dirs()?;

        // Save converted original
        let original_path = self.config.output_base_dir.join("original").join(&filename);
        self.save_image(&img, &original_path, &format, self.config.original_quality)?;

        // Save default thumbnail (medium size)
        let thumbnail_path = self
            .config
            .output_base_dir
            .join("thumbnails")
            .join(&filename);
        let thumbnail_img = self.resize_image(&img, self.config.thumbnail_sizes.default_thumbnail);
        self.save_image(
            &thumbnail_img,
            &thumbnail_path,
            &format,
            self.config.thumbnail_quality,
        )?;

        // Save small thumbnail
        let small_path = self
            .config
            .output_base_dir
            .join("thumbnails/s")
            .join(&filename);
        let small_img = self.resize_image(&img, self.config.thumbnail_sizes.small);
        self.save_image(
            &small_img,
            &small_path,
            &format,
            self.config.thumbnail_quality,
        )?;

        // Save medium thumbnail
        let medium_path = self
            .config
            .output_base_dir
            .join("thumbnails/m")
            .join(&filename);
        let medium_img = self.resize_image(&img, self.config.thumbnail_sizes.medium);
        self.save_image(
            &medium_img,
            &medium_path,
            &format,
            self.config.thumbnail_quality,
        )?;

        // Save large thumbnail
        let large_path = self
            .config
            .output_base_dir
            .join("thumbnails/l")
            .join(&filename);
        let large_img = self.resize_image(&img, self.config.thumbnail_sizes.large);
        self.save_image(
            &large_img,
            &large_path,
            &format,
            self.config.thumbnail_quality,
        )?;

        Ok(ProcessedImage {
            id,
            original: format!("/original/{}", filename),
            thumbnail: format!("/thumbnails/{}", filename),
            sizes: ThumbnailSizes {
                s: format!("/thumbnails/s/{}", filename),
                m: format!("/thumbnails/m/{}", filename),
                l: format!("/thumbnails/l/{}", filename),
            },
        })
    }

    /// Check if image has transparency
    fn has_transparency(&self, img: &DynamicImage) -> bool {
        match img {
            DynamicImage::ImageRgba8(rgba_img) => {
                // Check if any pixel has alpha < 255
                rgba_img.pixels().any(|p| p[3] < 255)
            }
            DynamicImage::ImageRgba16(rgba_img) => rgba_img.pixels().any(|p| p[3] < 65535),
            _ => false,
        }
    }

    /// Resize image maintaining aspect ratio
    fn resize_image(&self, img: &DynamicImage, max_dimension: u32) -> DynamicImage {
        let (width, height) = img.dimensions();
        let ratio = width as f32 / height as f32;

        let (new_width, new_height) = if width > height {
            (max_dimension, (max_dimension as f32 / ratio) as u32)
        } else {
            ((max_dimension as f32 * ratio) as u32, max_dimension)
        };

        // Ensure dimensions don't exceed original
        let new_width = new_width.min(width);
        let new_height = new_height.min(height);

        img.resize(new_width, new_height, image::imageops::FilterType::Lanczos3)
    }

    /// Save image to disk
    fn save_image(
        &self,
        img: &DynamicImage,
        path: &Path,
        format: &ImageFormat,
        quality: u8,
    ) -> Result<()> {
        match format {
            ImageFormat::Jpeg => {
                let rgb_img = img.to_rgb8();
                let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(
                    fs::File::create(path)?,
                    quality,
                );
                encoder.encode(
                    &rgb_img,
                    rgb_img.width(),
                    rgb_img.height(),
                    image::ExtendedColorType::Rgb8,
                )?;
            }
            ImageFormat::Png => {
                img.save_with_format(path, ImageLibFormat::Png)?;
            }
        }
        Ok(())
    }

    /// Ensure all output directories exist
    fn ensure_output_dirs(&self) -> Result<()> {
        fs::create_dir_all(self.config.output_base_dir.join("original"))?;
        fs::create_dir_all(self.config.output_base_dir.join("thumbnails"))?;
        fs::create_dir_all(self.config.output_base_dir.join("thumbnails/s"))?;
        fs::create_dir_all(self.config.output_base_dir.join("thumbnails/m"))?;
        fs::create_dir_all(self.config.output_base_dir.join("thumbnails/l"))?;
        Ok(())
    }
}
