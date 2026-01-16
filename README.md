# Image Processor - Development Setup Guide

A Rust-based web server that converts HEIC/HEIF images to JPG/PNG and generates optimized thumbnails in multiple sizes (S/M/L).

## Prerequisites

- **Rust**: Latest stable version
- **Homebrew**: Package manager for macOS
- **System Libraries**: ImageMagick, libheif, pkg-config

## Setup Instructions

### 1. Install Rust

If you don't have Rust installed:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env
```

Verify installation:

```bash
rustc --version
cargo --version
```

### 2. Install System Dependencies

Install required libraries via Homebrew:

```bash
brew install pkgconf libheif imagemagick
```

**Verify installations:**

```bash
# Check pkg-config
pkg-config --version

# Check libheif
pkg-config --modversion libheif

# Check ImageMagick and HEIC support
magick --version
magick identify -list format | grep -i heic
```

You should see `HEIC` and `HEIF` in the ImageMagick format list.

### 3. Clone and Setup Project

```bash
# Clone the repository
git clone <your-repo-url>
cd image_processor

# Create necessary directories
mkdir -p assets
mkdir -p build/assets/original
mkdir -p build/assets/thumbnails/s
mkdir -p build/assets/thumbnails/m
mkdir -p build/assets/thumbnails/l
```

### 4. Build the Project

```bash
# Clean build (optional, for first time)
cargo clean

# Check for errors without building
cargo check

# Build in debug mode (faster compilation)
cargo build

# Build in release mode (optimized)
cargo build --release
```

### 5. Prepare Test Images

Place your HEIC/HEIF test images in the `assets/` directory:

```bash
# Example structure
assets/
├── photo1.heic
├── photo2.heif
└── subfolder/
    └── photo3.heic
```

The processor will recursively scan all subdirectories.

## Running the Project

### Development Mode

```bash
# Run with debug logging
RUST_LOG=image_processor=debug cargo run

# Run with auto-reload on file changes (requires cargo-watch)
cargo install cargo-watch
cargo watch -x run
```

### Production Mode

```bash
cargo run --release
```

### What Happens on Startup

1. Server scans `assets/` directory for HEIC/HEIF files
2. Processes images in batches of 5 (sequential)
3. For each image, creates:
   - 1 converted original (JPG or PNG based on transparency)
   - 1 default thumbnail (600px)
   - 3 sized thumbnails: S (200px), M (600px), L (1200px)
4. All files are saved with random UUID filenames
5. Web server starts on `http://localhost:3000`

### Output Structure

```
build/assets/
├── original/
│   └── <uuid>.jpg (or .png)
└── thumbnails/
    ├── <uuid>.jpg (default, 600px)
    ├── s/
    │   └── <uuid>.jpg (200px)
    ├── m/
    │   └── <uuid>.jpg (600px)
    └── l/
        └── <uuid>.jpg (1200px)
```

## API Endpoints

Once the server is running, you can access:

### `GET /images`
Returns JSON list of all processed images.

**Example request:**
```bash
curl http://localhost:3000/images | jq
```

**Example response:**
```json
{
  "images": [
    {
      "id": "550e8400-e29b-41d4-a816-446655440000",
      "original": "/original/550e8400-e29b-41d4-a816-446655440000.jpg",
      "thumbnail": "/thumbnails/550e8400-e29b-41d4-a816-446655440000.jpg",
      "sizes": {
        "s": "/thumbnails/s/550e8400-e29b-41d4-a816-446655440000.jpg",
        "m": "/thumbnails/m/550e8400-e29b-41d4-a816-446655440000.jpg",
        "l": "/thumbnails/l/550e8400-e29b-41d4-a816-446655440000.jpg"
      }
    }
  ],
  "total": 1
}
```

### `GET /health`
Health check endpoint.

```bash
curl http://localhost:3000/health
```

### `GET /original/<filename>`
Serve original converted images.

```bash
curl http://localhost:3000/original/550e8400-e29b-41d4-a816-446655440000.jpg --output image.jpg
```

### `GET /thumbnails/<size>/<filename>`
Serve thumbnails of specific sizes.

```bash
# Default thumbnail
curl http://localhost:3000/thumbnails/550e8400-e29b-41d4-a816-446655440000.jpg --output thumb.jpg

# Small thumbnail
curl http://localhost:3000/thumbnails/s/550e8400-e29b-41d4-a816-446655440000.jpg --output thumb-small.jpg
```

## Development Tools

### Code Quality

```bash
# Format code
cargo fmt

# Lint and catch common mistakes
cargo clippy

# Run with specific log levels
RUST_LOG=debug cargo run          # Debug level
RUST_LOG=trace cargo run          # Trace level (very verbose)
RUST_LOG=image_processor=info cargo run  # Info level for app only
```

### Useful Commands

```bash
# Clean build artifacts
cargo clean

# Update dependencies
cargo update

# Check outdated dependencies
cargo install cargo-outdated
cargo outdated
```

## Configuration

Default configuration is in `src/models.rs`:

- **Original quality**: 90%
- **Thumbnail quality**: 80%
- **Batch size**: 5 images per batch
- **Sizes**: S=200px, M=600px, L=1200px, Default=600px
- **Assets directory**: `./assets`
- **Output directory**: `./build/assets`

To modify, edit `ProcessingConfig::default()` in `src/models.rs`.

## Troubleshooting

### ImageMagick not found
```bash
brew install imagemagick
```

### HEIC format not supported by ImageMagick
```bash
brew install libheif
brew reinstall imagemagick
```

### Compilation errors with pkg-config
```bash
brew install pkgconf
export PKG_CONFIG_PATH="$(brew --prefix)/lib/pkgconfig:$PKG_CONFIG_PATH"
```

### Port 3000 already in use
Kill the process using port 3000:
```bash
lsof -ti:3000 | xargs kill -9
```

Or modify the port in `src/main.rs`:
```rust
let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await?;
```

## Project Structure

```
image_processor/
├── Cargo.toml          # Dependencies and project metadata
├── README.md           # This file
├── assets/             # Input HEIC/HEIF images (gitignored)
├── build/              # Output processed images (gitignored)
│   └── assets/
│       ├── original/
│       └── thumbnails/
└── src/
    ├── main.rs         # Entry point and server initialization
    ├── models.rs       # Data structures and types
    ├── processor.rs    # Image processing logic
    └── server.rs       # Web server and routes
```

## Notes

- The server processes images **once on startup only**
- Files are skipped if they're corrupted (with warning logs)
- All output filenames are random UUIDs to avoid duplicates
- Images with transparency are saved as PNG, others as JPG
- Thumbnails maintain aspect ratio (fit within max dimension)

## Next Steps

For production deployment, consider:
- Environment variables for configuration
- Database for image metadata tracking
- File upload endpoint for dynamic processing
- Caching strategy for frequently accessed images
- Docker containerization
```