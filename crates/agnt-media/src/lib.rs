//! agnt-media — classifies file bytes, reads image dimensions, and fits an
//! image to a pixel budget.

// region:    --- Modules

mod detect;
mod fit;

pub use detect::{detect, dimensions};
pub use fit::fit;

// endregion: --- Modules

use thiserror::Error;

// region:    --- Types

/// The kind of content a byte buffer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    /// Valid UTF-8 text with no NUL byte.
    Text,
    /// A PNG, JPEG, GIF or WebP image.
    Image,
    /// Anything else.
    Unsupported,
}

/// The image format a byte buffer carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaType {
    /// Portable Network Graphics.
    Png,
    /// JPEG.
    Jpeg,
    /// Graphics Interchange Format.
    Gif,
    /// WebP.
    Webp,
}

/// The result of classifying a byte buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Detected {
    /// The kind of content.
    pub kind: MediaKind,
    /// The image format, present when `kind` is `Image`.
    pub media_type: Option<MediaType>,
}

/// The limits an image must fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageBudget {
    /// The largest allowed edge, in pixels.
    pub max_edge_px: u32,
    /// The largest allowed pixel area.
    pub max_pixels: u64,
    /// The largest allowed byte length.
    pub max_bytes: u64,
}

/// What `fit` did with the image bytes.
#[derive(Debug, PartialEq, Eq)]
pub enum Fit {
    /// The image already fits the budget; the caller passes the bytes through.
    PassThrough,
    /// The image was downscaled and re-encoded.
    Resized {
        /// The encoded image bytes.
        bytes: Vec<u8>,
        /// The format the bytes are encoded in.
        media_type: MediaType,
        /// The encoded width, in pixels.
        width: u32,
        /// The encoded height, in pixels.
        height: u32,
    },
    /// The image bytes could not be processed.
    Refused(Refusal),
}

/// Why an image was refused.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The image format cannot be handled.
    #[error("unsupported image format")]
    UnsupportedFormat,
    /// The image bytes could not be decoded.
    #[error("image decode failed: {0}")]
    DecodeFailed(String),
}

// endregion: --- Types

// region:    --- Support

impl MediaType {
    /// The `image` encoder and decoder format for this media type.
    fn to_format(self) -> image::ImageFormat {
        match self {
            MediaType::Png => image::ImageFormat::Png,
            MediaType::Jpeg => image::ImageFormat::Jpeg,
            MediaType::Gif => image::ImageFormat::Gif,
            MediaType::Webp => image::ImageFormat::WebP,
        }
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../test/support.rs"]
pub(crate) mod test_support;

// endregion: --- Tests
