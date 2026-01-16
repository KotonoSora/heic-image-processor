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

    /// Ensure all required directories exist
    pub fn ensure_directories(&self) -> Result<()> {
        fs::create_dir_all(&self.config.todo_dir)?;
        fs::create_dir_all(&self.config.processing_dir)?;
        fs::create_dir_all(&self.config.done_dir)?;
        fs::create_dir_all(self.config.output_base_dir.join("original"))?;
        fs::create_dir_all(self.config.output_base_dir.join("thumbnails"))?;
        fs::create_dir_all(self.config.output_base_dir.join("thumbnails/s"))?;
        fs::create_dir_all(self.config.output_base_dir.join("thumbnails/m"))?;
        fs::create_dir_all(self.config.output_base_dir.join("thumbnails/l"))?;
        Ok(())
    }

    /// Find all HEIC/HEIF files in todo directory
    pub fn find_todo_images(&self) -> Result<Vec<PathBuf>> {
        let mut images = Vec::new();

        for entry in WalkDir::new(&self.config.todo_dir)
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

    /// Move file to processing directory
    fn move_to_processing(&self, source_path: &Path) -> Result<PathBuf> {
        let filename = source_path
            .file_name()
            .context("No filename")?
            .to_string_lossy();

        let dest_path = self.config.processing_dir.join(filename.as_ref());

        fs::rename(source_path, &dest_path).context("Failed to move file to processing")?;

        Ok(dest_path)
    }

    /// Move file to done directory
    fn move_to_done(&self, processing_path: &Path) -> Result<()> {
        let filename = processing_path
            .file_name()
            .context("No filename")?
            .to_string_lossy();

        let dest_path = self.config.done_dir.join(filename.as_ref());

        fs::rename(processing_path, dest_path).context("Failed to move file to done")?;

        Ok(())
    }

    /// Move file back to todo directory (on failure)
    fn move_back_to_todo(&self, processing_path: &Path) -> Result<()> {
        let filename = processing_path
            .file_name()
            .context("No filename")?
            .to_string_lossy();

        let dest_path = self.config.todo_dir.join(filename.as_ref());

        fs::rename(processing_path, dest_path).context("Failed to move file back to todo")?;

        Ok(())
    }

    /// Process all images in batches
    pub fn process_all(&self) -> Result<(Vec<ProcessedImage>, usize)> {
        let todo_images = self.find_todo_images()?;
        tracing::info!("Found {} HEIC/HEIF images in todo", todo_images.len());

        if todo_images.is_empty() {
            return Ok((Vec::new(), 0));
        }

        let mut processed_images = Vec::new();
        let mut failed_count = 0;
        let batches: Vec<_> = todo_images.chunks(self.config.batch_size).collect();

        for (batch_idx, batch) in batches.iter().enumerate() {
            tracing::info!(
                "Processing batch {}/{} ({} images)",
                batch_idx + 1,
                batches.len(),
                batch.len()
            );

            for image_path in batch.iter() {
                let filename = image_path
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or("unknown");

                // Move to processing directory
                let processing_path = match self.move_to_processing(image_path) {
                    Ok(path) => path,
                    Err(e) => {
                        tracing::warn!("✗ Failed to move {} to processing: {}", filename, e);
                        failed_count += 1;
                        continue;
                    }
                };

                // Process the image
                match self.process_single_image(&processing_path) {
                    Ok(processed) => {
                        tracing::info!("✓ Processed: {}", filename);

                        // Move to done directory
                        if let Err(e) = self.move_to_done(&processing_path) {
                            tracing::warn!("✗ Failed to move {} to done: {}", filename, e);
                        }

                        processed_images.push(processed);
                    }
                    Err(e) => {
                        tracing::warn!("✗ Failed to process {}: {}", filename, e);

                        // Move back to todo directory on failure
                        if let Err(e) = self.move_back_to_todo(&processing_path) {
                            tracing::error!("✗ Failed to move {} back to todo: {}", filename, e);
                        }

                        failed_count += 1;
                    }
                }
            }
        }

        tracing::info!(
            "Processing complete: {} successful, {} failed",
            processed_images.len(),
            failed_count
        );

        Ok((processed_images, failed_count))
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
}
