use image::{ImageFormat, ImageReader, Limits};
use std::{io::Cursor, path::Path};

pub const MAX_FILE_SIZE: usize = 10 * 1024 * 1024;
pub const MAX_TEXT_CHARS: usize = 1000;
pub const MAX_BATCH_IMAGES: usize = 10;
const MAX_EDGE: u32 = 8192;
const MAX_PIXELS: u64 = 40_000_000;

pub fn validate_filename(filename: &str) -> Result<(), String> {
    if filename.len() > 255
        || filename.contains("..")
        || filename
            .chars()
            .any(|c| c == '/' || c == '\\' || c.is_control())
    {
        return Err("Invalid image filename".into());
    }
    match Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" | "png" => Ok(()),
        _ => Err("Only JPG and PNG images are allowed".into()),
    }
}

pub fn validate_file_size(size: usize) -> Result<(), String> {
    if size == 0 || size > MAX_FILE_SIZE {
        return Err("Images must contain between 1 byte and 10 MiB".into());
    }
    Ok(())
}

pub fn validate_text(text: &str) -> Result<(), String> {
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err("Description too long: maximum 1000 characters".into());
    }
    Ok(())
}

/// Decode within explicit limits before storing input or calling a provider.
/// Checking magic bytes alone accepts corrupt files and decompression bombs.
pub fn validate_image(filename: &str, data: &[u8]) -> Result<(), String> {
    validate_filename(filename)?;
    validate_file_size(data.len())?;
    let format = image::guess_format(data).map_err(|_| "Invalid image content")?;
    let expected = match Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => ImageFormat::Png,
        _ => ImageFormat::Jpeg,
    };
    if format != expected {
        return Err("Image content does not match its file extension".into());
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_EDGE);
    limits.max_image_height = Some(MAX_EDGE);
    limits.max_alloc = Some(256 * 1024 * 1024);
    let mut reader = ImageReader::with_format(Cursor::new(data), format);
    reader.limits(limits.clone());
    let (width, height) = reader
        .into_dimensions()
        .map_err(|_| "Invalid image or dimensions exceed limits")?;
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("Image exceeds the 40 megapixel limit".into());
    }
    let mut reader = ImageReader::with_format(Cursor::new(data), format);
    reader.limits(limits);
    reader
        .decode()
        .map_err(|_| "Invalid image or decoding limit exceeded")?;
    Ok(())
}

pub fn validate_content_type(content_type: Option<&str>) -> Result<(), String> {
    if content_type.is_some_and(|value| !["image/jpeg", "image/png", "image/jpg"].contains(&value))
    {
        return Err("Only image/jpeg and image/png content types are allowed".into());
    }
    Ok(())
}
