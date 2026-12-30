//! Reading a file by content kind: a text window, an image header, or a refusal.

use std::fs;
use std::io;
use std::path::Path;

use agnt_media::{MediaKind, MediaType, detect, dimensions};

use super::support::{split_lines_preserving_terminators, version_token};
use super::types::{ReadRequest, ReadResponse};

// region:    --- Constants

/// The refusal of bytes that are neither text nor an image.
const UNSUPPORTED_REASON: &str = "not a text or image file";

/// The refusal of an image whose header names no size.
const UNREADABLE_HEADER_REASON: &str = "the image header is unreadable";

/// The refusal of text whose bytes fall outside the scanned UTF-8 window.
const INVALID_UTF8_REASON: &str = "the text is not valid UTF-8";

// endregion: --- Constants

// region:    --- Functions

pub fn read_file(path: &Path, request: ReadRequest) -> io::Result<ReadResponse> {
    let bytes = fs::read(path)?;
    let detected = detect(&bytes);
    let response = match detected.kind {
        MediaKind::Text => text_response(bytes, request),
        MediaKind::Image => image_response(&bytes, detected.media_type),
        MediaKind::Unsupported => unsupported_response(UNSUPPORTED_REASON),
    };
    Ok(response)
}

// endregion: --- Functions

// region:    --- Support

/// The answer for text bytes: the requested line window and the token that
/// guards it.
fn text_response(bytes: Vec<u8>, request: ReadRequest) -> ReadResponse {
    let Ok(full_content) = String::from_utf8(bytes) else {
        return unsupported_response(INVALID_UTF8_REASON);
    };
    let lines = split_lines_preserving_terminators(&full_content);
    let total_lines = lines.len();
    let start = request.offset.unwrap_or(1).saturating_sub(1);

    let content = match (request.offset, request.limit) {
        (Some(_), Some(limit)) => lines
            .iter()
            .skip(start)
            .take(limit)
            .copied()
            .collect::<String>(),
        (Some(_), None) => lines.iter().skip(start).copied().collect::<String>(),
        (None, Some(limit)) => lines.iter().take(limit).copied().collect::<String>(),
        (None, None) => full_content,
    };
    let version = version_token(&content);

    ReadResponse {
        content: Some(content),
        total_lines: Some(total_lines),
        offset: request.offset,
        limit: request.limit,
        version: Some(version),
        ..answer(MediaKind::Text)
    }
}

/// The answer for image bytes: the header's pixel size, the file's byte length
/// and the format the magic bytes name, or a refusal when the header names no
/// size.
fn image_response(bytes: &[u8], media_type: Option<MediaType>) -> ReadResponse {
    let Some((width, height)) = dimensions(bytes) else {
        return unsupported_response(UNREADABLE_HEADER_REASON);
    };
    ReadResponse {
        width: Some(width),
        height: Some(height),
        bytes: Some(bytes.len() as u64),
        media_type,
        image: Some(bytes.to_vec()),
        ..answer(MediaKind::Image)
    }
}

/// The answer refusing the bytes with `reason`.
fn unsupported_response(reason: &str) -> ReadResponse {
    ReadResponse {
        reason: Some(reason.to_string()),
        ..answer(MediaKind::Unsupported)
    }
}

/// An answer of `kind` with every content field empty.
fn answer(kind: MediaKind) -> ReadResponse {
    ReadResponse {
        kind,
        content: None,
        total_lines: None,
        offset: None,
        limit: None,
        version: None,
        width: None,
        height: None,
        bytes: None,
        media_type: None,
        image: None,
        reason: None,
    }
}

// endregion: --- Support
