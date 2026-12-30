//! Byte classification and the header-only dimension read.

use std::io::Cursor;

use crate::{Detected, MediaKind, MediaType};

// region:    --- Constants

/// The number of leading bytes the text scan reads.
const TEXT_SCAN_BYTES: usize = 8192;

/// The PNG signature.
const PNG_MAGIC: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// The JPEG start-of-image prefix.
const JPEG_MAGIC: &[u8] = &[0xFF, 0xD8, 0xFF];

/// The two GIF signatures.
const GIF_MAGICS: [&[u8]; 2] = [b"GIF87a", b"GIF89a"];

/// The RIFF container prefix.
const RIFF_MAGIC: &[u8] = b"RIFF";

/// The WebP form type at offset 8 of a RIFF container.
const WEBP_FORM: &[u8] = b"WEBP";

/// The ISO base media file type box.
const FTYP_BOX: &[u8] = b"ftyp";

/// The HEIC and HEIF brands carried by the file type box.
const HEIF_BRANDS: [&[u8]; 6] = [b"heic", b"heix", b"hevc", b"hevx", b"mif1", b"msf1"];

// endregion: --- Constants

// region:    --- Functions

/// Classify the bytes as text, one of the supported image formats, or nothing.
///
/// Magic bytes answer `Image` first, then the HEIC, HEIF and SVG containers
/// answer `Unsupported`, and the leading text window answers `Text` when it is
/// valid UTF-8 without a NUL byte.
pub fn detect(bytes: &[u8]) -> Detected {
    if let Some(media_type) = magic_media_type(bytes) {
        return Detected {
            kind: MediaKind::Image,
            media_type: Some(media_type),
        };
    }
    let head = &bytes[..bytes.len().min(TEXT_SCAN_BYTES)];
    let truncated = bytes.len() > TEXT_SCAN_BYTES;
    if is_heif(bytes) || is_svg(head, truncated) {
        return Detected {
            kind: MediaKind::Unsupported,
            media_type: None,
        };
    }
    let kind = if is_text(head, truncated) {
        MediaKind::Text
    } else {
        MediaKind::Unsupported
    };
    Detected {
        kind,
        media_type: None,
    }
}

/// Read the pixel size from an image header without decoding any pixel.
///
/// Answers `None` for anything that is not a readable PNG, JPEG, GIF or WebP
/// header, including a truncated or corrupt one.
pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let media_type = magic_media_type(bytes)?;
    let reader = image::ImageReader::with_format(Cursor::new(bytes), media_type.to_format());
    reader.into_dimensions().ok()
}

// endregion: --- Functions

// region:    --- Support

/// The media type the magic bytes at the start of `bytes` name.
fn magic_media_type(bytes: &[u8]) -> Option<MediaType> {
    if bytes.starts_with(PNG_MAGIC) {
        return Some(MediaType::Png);
    }
    if bytes.starts_with(JPEG_MAGIC) {
        return Some(MediaType::Jpeg);
    }
    if GIF_MAGICS.iter().any(|magic| bytes.starts_with(magic)) {
        return Some(MediaType::Gif);
    }
    if is_webp(bytes) {
        return Some(MediaType::Webp);
    }
    None
}

/// Whether `bytes` is a RIFF container whose form type is WebP.
fn is_webp(bytes: &[u8]) -> bool {
    bytes.starts_with(RIFF_MAGIC) && bytes.get(8..12) == Some(WEBP_FORM)
}

/// Whether `bytes` is an ISO base media file whose brand is HEIC or HEIF.
fn is_heif(bytes: &[u8]) -> bool {
    bytes.get(4..8) == Some(FTYP_BOX)
        && bytes
            .get(8..12)
            .is_some_and(|brand| HEIF_BRANDS.contains(&brand))
}

/// Whether the scanned window opens an SVG document.
///
/// `truncated` is true when the window is a real cut of a longer buffer, so a
/// multi-byte sequence may end at its edge; the window is then read up to the
/// last complete character.
fn is_svg(head: &[u8], truncated: bool) -> bool {
    let Some(text) = valid_utf8_prefix(head, truncated) else {
        return false;
    };
    let text = text.trim_start_matches('\u{feff}').trim_start();
    text.starts_with("<svg") || (text.starts_with("<?xml") && text.contains("<svg"))
}

/// Whether the scanned window is text: no NUL byte and valid UTF-8.
///
/// `truncated` is true when the scan window is a real cut of a longer buffer,
/// so a multi-byte sequence may legitimately end at its edge.
fn is_text(head: &[u8], truncated: bool) -> bool {
    !head.contains(&0) && valid_utf8_prefix(head, truncated).is_some()
}

/// The valid UTF-8 part of the window: all of it, or — when `truncated` says
/// the window is a real cut of a longer buffer — the part before an incomplete
/// trailing sequence. `None` when the bytes are not valid UTF-8.
fn valid_utf8_prefix(bytes: &[u8], truncated: bool) -> Option<&str> {
    match core::str::from_utf8(bytes) {
        Ok(text) => Some(text),
        Err(error) if truncated && error.error_len().is_none() => {
            core::str::from_utf8(&bytes[..error.valid_up_to()]).ok()
        }
        Err(_) => None,
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../test/detect.rs"]
mod detect_test;

// endregion: --- Tests
