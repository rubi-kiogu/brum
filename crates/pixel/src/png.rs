//! PNG in and out. Encoding is the fast setting: it runs on every preview of a stroke.

use crate::{Surface, SurfaceError};

pub fn encode(s: &Surface) -> Result<Vec<u8>, SurfaceError> {
    use image::ImageEncoder;
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::NoFilter)
        .write_image(&s.to_rgba(), s.width(), s.height(), image::ExtendedColorType::Rgba8)
        .map_err(|e| SurfaceError::Decode(e.to_string()))?;
    Ok(out)
}

/// The size an image file says it has, read from its header without decoding it.
pub fn header_size(bytes: &[u8]) -> Option<(u32, u32)> {
    image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok()
}

/// Decodes PNG, JPEG, WebP, GIF (first frame) and other formats the image crate reads. The size is checked
/// from the header first, so a huge file is refused before it is decoded.
pub fn decode(bytes: &[u8]) -> Result<Surface, SurfaceError> {
    if let Some((w, h)) = header_size(bytes) {
        Surface::check_size(w, h)?;
    }
    let img = image::load_from_memory(bytes).map_err(|e| SurfaceError::Decode(e.to_string()))?.into_rgba8();
    Surface::from_rgba(img.width(), img.height(), img.as_raw())
}
