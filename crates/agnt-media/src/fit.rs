//! Decode, downscale and re-encode an image to fit an `ImageBudget`.

use std::io::Cursor;

use crate::{Fit, ImageBudget, MediaType, Refusal, dimensions};

// region:    --- Constants

/// The edge cap used for a decode whose header names no readable size.
const FALLBACK_DECODE_EDGE_PX: u32 = 16_384;

// endregion: --- Constants

// region:    --- Functions

/// Fit the image bytes into `budget`.
///
/// Answers `PassThrough` when the bytes already fit; otherwise decodes the
/// image under explicit limits, downscales it to the edge and the pixel area
/// together, and re-encodes it — PNG stays PNG and every other format becomes
/// JPEG. A decode failure is a `Refused` answer; an `Err` means the format
/// could not be handled at all.
pub fn fit(bytes: &[u8], media_type: MediaType, budget: &ImageBudget) -> Result<Fit, Refusal> {
    let header = dimensions(bytes);
    if let Some((width, height)) = header
        && fits(bytes.len(), width, height, budget)
    {
        return Ok(Fit::PassThrough);
    }

    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), media_type.to_format());
    reader.limits(decode_limits(header));
    let image = match reader.decode() {
        Ok(image) => image,
        Err(error) => return Ok(Fit::Refused(Refusal::DecodeFailed(error.to_string()))),
    };

    let (target_width, target_height) = target_dimensions(image.width(), image.height(), budget);
    let resized = image.resize(
        target_width,
        target_height,
        image::imageops::FilterType::Lanczos3,
    );
    let output_type = match media_type {
        MediaType::Png => MediaType::Png,
        MediaType::Jpeg | MediaType::Gif | MediaType::Webp => MediaType::Jpeg,
    };

    let mut encoded = Cursor::new(Vec::new());
    resized
        .write_to(&mut encoded, output_type.to_format())
        .map_err(|_| Refusal::UnsupportedFormat)?;

    Ok(Fit::Resized {
        bytes: encoded.into_inner(),
        media_type: output_type,
        width: resized.width(),
        height: resized.height(),
    })
}

// endregion: --- Functions

// region:    --- Support

/// Whether the bytes and the pixel size already fit the budget.
fn fits(bytes_len: usize, width: u32, height: u32, budget: &ImageBudget) -> bool {
    bytes_len as u64 <= budget.max_bytes
        && width <= budget.max_edge_px
        && height <= budget.max_edge_px
        && u64::from(width) * u64::from(height) <= budget.max_pixels
}

/// The decode limits: the header's own pixel size, or a fallback edge when the
/// header named no readable size, with the library's default allocation cap.
fn decode_limits(header: Option<(u32, u32)>) -> image::Limits {
    let (max_width, max_height) =
        header.unwrap_or((FALLBACK_DECODE_EDGE_PX, FALLBACK_DECODE_EDGE_PX));
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(max_width);
    limits.max_image_height = Some(max_height);
    limits
}

/// The downscale target: the largest size inside the edge cap and the pixel
/// area together, keeping the aspect ratio.
fn target_dimensions(width: u32, height: u32, budget: &ImageBudget) -> (u32, u32) {
    let max_edge = budget.max_edge_px.max(1);
    let max_pixels = budget.max_pixels.max(1);
    let mut scaled_width = width;
    let mut scaled_height = height;

    let longest = scaled_width.max(scaled_height);
    if longest > max_edge {
        let edge = u64::from(max_edge);
        let longest = u64::from(longest);
        scaled_width = ((u64::from(scaled_width) * edge) / longest).max(1) as u32;
        scaled_height = ((u64::from(scaled_height) * edge) / longest).max(1) as u32;
    }

    while u64::from(scaled_width) * u64::from(scaled_height) > max_pixels {
        let area = u64::from(scaled_width) * u64::from(scaled_height);
        let scale = (max_pixels as f64 / area as f64).sqrt();
        let next_width = ((f64::from(scaled_width) * scale).floor() as u32).max(1);
        let next_height = ((f64::from(scaled_height) * scale).floor() as u32).max(1);
        if next_width == scaled_width && next_height == scaled_height {
            if scaled_width >= scaled_height && scaled_width > 1 {
                scaled_width -= 1;
            } else if scaled_height > 1 {
                scaled_height -= 1;
            } else {
                break;
            }
        } else {
            scaled_width = next_width;
            scaled_height = next_height;
        }
    }

    (scaled_width.min(width), scaled_height.min(height))
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../test/fit.rs"]
mod fit_test;

// endregion: --- Tests
