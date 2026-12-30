//! Fixture builders for the agnt-media test suite.

use std::io::Cursor;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};

pub type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Functions

/// A `width` x `height` image encoded in `format`.
pub fn encode(width: u32, height: u32, format: ImageFormat) -> Result<Vec<u8>> {
    let image = DynamicImage::ImageRgb8(RgbImage::from_fn(width, height, |x, y| {
        Rgb([(x % 251) as u8, (y % 241) as u8, ((x + y) % 239) as u8])
    }));
    let mut cursor = Cursor::new(Vec::new());
    image.write_to(&mut cursor, format)?;
    Ok(cursor.into_inner())
}

/// The pixel size the image `bytes` decode to in `format`.
pub fn decoded_size(bytes: &[u8], format: ImageFormat) -> Result<(u32, u32)> {
    let image = image::load_from_memory_with_format(bytes, format)?;
    Ok((image.width(), image.height()))
}

// endregion: --- Functions
