use std::io::Cursor;
use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::ImageFormat;
use sha2::{Digest, Sha256};

use crate::config::AppConfig;

const MAX_COVER_BYTES: usize = 5 * 1024 * 1024;
const THUMBNAIL_SIZE: u32 = 400;

pub fn resolve_covers_dir(config: &AppConfig, exe_dir: &Path, app_dir: &Path) -> PathBuf {
    if let Some(path) = &config.covers_dir {
        return PathBuf::from(path);
    }
    if config.portable {
        exe_dir.join("covers")
    } else {
        app_dir.join("covers")
    }
}

/// Stores a validated image and its thumbnail, returning its content-addressed filename.
pub fn save_cover(covers_dir: &Path, data_url: &str) -> Result<String, String> {
    let format = parse_mime(data_url)?;
    let encoded = data_url
        .split_once(',')
        .map(|(_, payload)| payload)
        .ok_or_else(|| "invalid image data URL".to_string())?;
    if encoded.len() > MAX_COVER_BYTES.div_ceil(3) * 4 {
        return Err("image must be between 1 byte and 5 MB".to_string());
    }
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|e| format!("invalid image base64: {e}"))?;
    if bytes.is_empty() || bytes.len() > MAX_COVER_BYTES {
        return Err("image must be between 1 byte and 5 MB".to_string());
    }

    let image = match format {
        ImageFormat::Png => decode_png(&bytes)?,
        _ => image::load_from_memory_with_format(&bytes, format)
            .map_err(|e| format!("invalid image data: {e}"))?,
    };
    let stored_bytes = if format == ImageFormat::Png {
        let mut encoded = Cursor::new(Vec::new());
        image
            .write_to(&mut encoded, ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        encoded.into_inner()
    } else {
        bytes
    };
    let extension = match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::WebP => "webp",
        _ => return Err("unsupported image format".to_string()),
    };
    let digest = Sha256::digest(&stored_bytes);
    let file_name = format!("{}.{}", encode_hex(&digest), extension);

    let thumbnail_dir = covers_dir.join("thumbs");
    std::fs::create_dir_all(&thumbnail_dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(covers_dir).map_err(|e| e.to_string())?;

    let cover_path = covers_dir.join(&file_name);
    let thumbnail_path = thumbnail_dir.join(&file_name);
    if !cover_path.exists() {
        write_atomically(&cover_path, &stored_bytes)?;
    }
    if !thumbnail_path.exists() {
        let thumbnail = image.thumbnail(THUMBNAIL_SIZE, THUMBNAIL_SIZE);
        let temp_path = thumbnail_path.with_extension(format!("{extension}.tmp"));
        thumbnail
            .save_with_format(&temp_path, format)
            .map_err(|e| e.to_string())?;
        std::fs::rename(&temp_path, &thumbnail_path).map_err(|e| {
            let _ = std::fs::remove_file(&temp_path);
            e.to_string()
        })?;
    }

    Ok(file_name)
}

/// Reads a stored image without allowing paths outside the cover directory.
pub fn read_cover(covers_dir: &Path, file_name: &str, thumbnail: bool) -> Result<Vec<u8>, String> {
    if file_name.is_empty()
        || file_name
            .chars()
            .any(|character| matches!(character, '/' | '\\' | ':'))
        || file_name == "."
        || file_name == ".."
    {
        return Err("invalid cover filename".to_string());
    }
    let base = if thumbnail {
        covers_dir.join("thumbs")
    } else {
        covers_dir.to_path_buf()
    };
    std::fs::read(base.join(file_name)).map_err(|e| e.to_string())
}

pub fn image_mime(file_name: &str) -> Result<&'static str, String> {
    match Path::new(file_name)
        .extension()
        .and_then(|extension| extension.to_str())
    {
        Some("png") => Ok("image/png"),
        Some("jpg" | "jpeg") => Ok("image/jpeg"),
        Some("webp") => Ok("image/webp"),
        _ => Err("unsupported image format".to_string()),
    }
}

fn decode_png(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    // Decode and re-encode to discard inconsistent source chunk checksums while
    // still validating the compressed pixel data before it is persisted.
    decoder.ignore_checksums(true);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("invalid PNG image: {e}"))?;
    let buffer_size = reader
        .output_buffer_size()
        .ok_or_else(|| "PNG image is too large".to_string())?;
    let mut buffer = vec![0; buffer_size];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|e| format!("invalid PNG image: {e}"))?;
    let pixels = &buffer[..info.buffer_size()];
    let width = info.width;
    let height = info.height;

    match info.color_type {
        png::ColorType::Rgba => image::RgbaImage::from_raw(width, height, pixels.to_vec())
            .map(image::DynamicImage::ImageRgba8),
        png::ColorType::Rgb => image::RgbImage::from_raw(width, height, pixels.to_vec())
            .map(image::DynamicImage::ImageRgb8),
        png::ColorType::Grayscale => image::GrayImage::from_raw(width, height, pixels.to_vec())
            .map(image::DynamicImage::ImageLuma8),
        png::ColorType::GrayscaleAlpha => {
            image::GrayAlphaImage::from_raw(width, height, pixels.to_vec())
                .map(image::DynamicImage::ImageLumaA8)
        }
        png::ColorType::Indexed => None,
    }
    .ok_or_else(|| "invalid PNG image dimensions".to_string())
}

fn parse_mime(data_url: &str) -> Result<ImageFormat, String> {
    let (header, _) = data_url
        .split_once(',')
        .ok_or_else(|| "invalid image data URL".to_string())?;
    match header {
        "data:image/png;base64" => Ok(ImageFormat::Png),
        "data:image/jpeg;base64" => Ok(ImageFormat::Jpeg),
        "data:image/webp;base64" => Ok(ImageFormat::WebP),
        _ => Err("unsupported image data URL".to_string()),
    }
}

fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let temp_path = path.with_extension("tmp");
    std::fs::write(&temp_path, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&temp_path, path).map_err(|e| {
        let _ = std::fs::remove_file(&temp_path);
        e.to_string()
    })
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}
