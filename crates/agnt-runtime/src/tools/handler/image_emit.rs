//! Fitting a tool answer's images to the live image budget before the model
//! sees them.

use std::sync::atomic::Ordering;

use agnt_media::{Fit, ImageBudget, MediaType, Refusal, dimensions, fit};

use super::builtin_tool::ToolBudget;
use crate::types::{DocumentSourceKind, Image, ImageMediaType, ToolResultContent};

// region:    --- Types

/// What one tool answer adds after its face: a note per resized or refused
/// image, then the image blocks that fit the budget.
#[derive(Debug, Default)]
pub(crate) struct FittedImages {
    /// One text block per resized or refused image.
    pub notes: Vec<ToolResultContent>,
    /// The image blocks the answer carries to the model.
    pub images: Vec<ToolResultContent>,
}

// endregion: --- Types

// region:    --- Functions

/// Fit every raw image block of `content` to `budget`.
///
/// An image inside the budget passes through unchanged; an image over the edge,
/// the pixel area or the byte cap is replaced by the fitted bytes and named by a
/// note; an image that cannot be decoded, or whose format this crate does not
/// handle, becomes a note alone and sends no image block. An image that is not
/// raw bytes has nothing to fit and passes through.
pub(crate) fn fit_images(content: &[ToolResultContent], budget: &ToolBudget) -> FittedImages {
    let budget = image_budget(budget);
    let mut fitted = FittedImages::default();
    for block in content {
        let ToolResultContent::Image(image) = block else {
            continue;
        };
        let DocumentSourceKind::Raw(bytes) = &image.data else {
            fitted.images.push(block.clone());
            continue;
        };
        let Some(media_type) = media_type_of(image) else {
            fitted.notes.push(refusal_note(&Refusal::UnsupportedFormat));
            continue;
        };
        let Some((from_width, from_height)) = dimensions(bytes) else {
            fitted.notes.push(refusal_note(&Refusal::DecodeFailed(
                "the image header is unreadable".to_string(),
            )));
            continue;
        };
        match fit(bytes, media_type, &budget) {
            Ok(Fit::PassThrough) => fitted.images.push(block.clone()),
            Ok(Fit::Resized {
                bytes,
                media_type,
                width,
                height,
            }) => {
                fitted.notes.push(ToolResultContent::text(format!(
                    "image resized {from_width}x{from_height} → {width}x{height} to fit budget"
                )));
                fitted.images.push(ToolResultContent::image_raw(
                    bytes,
                    Some(rig_media_type(media_type)),
                    None,
                ));
            }
            Ok(Fit::Refused(refusal)) | Err(refusal) => fitted.notes.push(refusal_note(&refusal)),
        }
    }
    fitted
}

/// The rig image media type of an `agnt-media` media type.
pub(crate) fn rig_media_type(media_type: MediaType) -> ImageMediaType {
    match media_type {
        MediaType::Png => ImageMediaType::PNG,
        MediaType::Jpeg => ImageMediaType::JPEG,
        MediaType::Gif => ImageMediaType::GIF,
        MediaType::Webp => ImageMediaType::WEBP,
    }
}

// endregion: --- Functions

// region:    --- Support

/// The note one refused image adds: the refusal's own sentence.
fn refusal_note(refusal: &Refusal) -> ToolResultContent {
    ToolResultContent::text(format!("image not sent: {refusal}"))
}

/// The image budget the handle carries now; a zero cap is no cap.
fn image_budget(budget: &ToolBudget) -> ImageBudget {
    let cap = |value: usize| -> u64 { if value == 0 { u64::MAX } else { value as u64 } };
    let edge = cap(budget.image_edge_px.load(Ordering::Relaxed));
    ImageBudget {
        max_edge_px: u32::try_from(edge).unwrap_or(u32::MAX),
        max_pixels: cap(budget.image_pixels.load(Ordering::Relaxed)),
        max_bytes: cap(budget.image_bytes.load(Ordering::Relaxed)),
    }
}

/// The `agnt-media` media type of a rig image media type; `None` for a format
/// the media crate does not handle.
fn media_type_of(image: &Image) -> Option<MediaType> {
    match image.media_type.as_ref()? {
        ImageMediaType::PNG => Some(MediaType::Png),
        ImageMediaType::JPEG => Some(MediaType::Jpeg),
        ImageMediaType::GIF => Some(MediaType::Gif),
        ImageMediaType::WEBP => Some(MediaType::Webp),
        ImageMediaType::HEIC | ImageMediaType::HEIF | ImageMediaType::SVG => None,
    }
}

// endregion: --- Support
