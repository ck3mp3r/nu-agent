use super::*;

use crate::test_support as support;
use crate::{Detected, MediaKind, MediaType};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- detect

#[test]
fn test_detect_png_magic_answers_image_png() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(4, 4, image::ImageFormat::Png)?;

    // -- Exec
    let detected = detect(&bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Image);
    assert_eq!(detected.media_type, Some(MediaType::Png));
    Ok(())
}

#[test]
fn test_detect_jpeg_magic_answers_image_jpeg() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(4, 4, image::ImageFormat::Jpeg)?;

    // -- Exec
    let detected = detect(&bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Image);
    assert_eq!(detected.media_type, Some(MediaType::Jpeg));
    Ok(())
}

#[test]
fn test_detect_gif_magic_answers_image_gif() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(4, 4, image::ImageFormat::Gif)?;

    // -- Exec
    let detected = detect(&bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Image);
    assert_eq!(detected.media_type, Some(MediaType::Gif));
    Ok(())
}

#[test]
fn test_detect_webp_magic_answers_image_webp() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(4, 4, image::ImageFormat::WebP)?;

    // -- Exec
    let detected = detect(&bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Image);
    assert_eq!(detected.media_type, Some(MediaType::Webp));
    Ok(())
}

#[test]
fn test_detect_utf8_text_answers_text() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = b"fn main() {\n    println!(\"hello\");\n}\n";

    // -- Exec
    let detected = detect(bytes);

    // -- Check
    assert_eq!(
        detected,
        Detected {
            kind: MediaKind::Text,
            media_type: None,
        }
    );
    Ok(())
}

#[test]
fn test_detect_nul_byte_answers_unsupported() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = b"text with a \0 nul byte";

    // -- Exec
    let detected = detect(bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Unsupported);
    assert_eq!(detected.media_type, None);
    Ok(())
}

#[test]
fn test_detect_invalid_utf8_answers_unsupported() -> Result<()> {
    // -- Setup & Fixtures
    let bytes: &[u8] = &[0xC3, 0x28, 0x41];

    // -- Exec
    let detected = detect(bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Unsupported);
    assert_eq!(detected.media_type, None);
    Ok(())
}

#[test]
fn test_detect_truncated_utf8_tail_answers_unsupported() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = b"hello \xC3";

    // -- Exec
    let detected = detect(bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Unsupported);
    assert_eq!(detected.media_type, None);
    Ok(())
}

#[test]
fn test_detect_text_cut_at_scan_window_answers_text() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = vec![b'a'; TEXT_SCAN_BYTES - 1];
    bytes.extend_from_slice("\u{e9}".as_bytes());
    bytes.extend_from_slice(b"tail");

    // -- Exec
    let detected = detect(&bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Text);
    assert_eq!(detected.media_type, None);
    Ok(())
}

#[test]
fn test_detect_svg_cut_at_scan_window_answers_unsupported() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = b"<svg xmlns=\"http://www.w3.org/2000/svg\">".to_vec();
    let pad_len = TEXT_SCAN_BYTES - bytes.len() - 1;
    bytes.resize(bytes.len() + pad_len, b'a');
    bytes.extend_from_slice("\u{e9}".as_bytes());
    bytes.extend_from_slice(b"</svg>");

    // -- Exec
    let detected = detect(&bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Unsupported);
    assert_eq!(detected.media_type, None);
    Ok(())
}

#[test]
fn test_detect_heic_brand_answers_unsupported() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x18]);
    bytes.extend_from_slice(b"ftypheic");
    bytes.extend_from_slice(&[0; 16]);

    // -- Exec
    let detected = detect(&bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Unsupported);
    assert_eq!(detected.media_type, None);
    Ok(())
}

#[test]
fn test_detect_heif_brand_answers_unsupported() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x18]);
    bytes.extend_from_slice(b"ftypmif1");
    bytes.extend_from_slice(&[0; 16]);

    // -- Exec
    let detected = detect(&bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Unsupported);
    assert_eq!(detected.media_type, None);
    Ok(())
}

#[test]
fn test_detect_svg_document_answers_unsupported() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = b"<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>";

    // -- Exec
    let detected = detect(bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Unsupported);
    assert_eq!(detected.media_type, None);
    Ok(())
}

#[test]
fn test_detect_bare_svg_tag_answers_unsupported() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = b"  <svg width=\"10\" height=\"10\"></svg>";

    // -- Exec
    let detected = detect(bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Unsupported);
    assert_eq!(detected.media_type, None);
    Ok(())
}

#[test]
fn test_detect_xml_without_svg_answers_text() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = b"<?xml version=\"1.0\"?>\n<note>hello</note>";

    // -- Exec
    let detected = detect(bytes);

    // -- Check
    assert_eq!(detected.kind, MediaKind::Text);
    Ok(())
}

// endregion: --- detect

// region:    --- dimensions

#[test]
fn test_dimensions_png_header_answers_size() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(7, 5, image::ImageFormat::Png)?;

    // -- Exec
    let size = dimensions(&bytes);

    // -- Check
    assert_eq!(size, Some((7, 5)));
    Ok(())
}

#[test]
fn test_dimensions_jpeg_header_answers_size() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(13, 9, image::ImageFormat::Jpeg)?;

    // -- Exec
    let size = dimensions(&bytes);

    // -- Check
    assert_eq!(size, Some((13, 9)));
    Ok(())
}

#[test]
fn test_dimensions_gif_header_answers_size() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(7, 5, image::ImageFormat::Gif)?;

    // -- Exec
    let size = dimensions(&bytes);

    // -- Check
    assert_eq!(size, Some((7, 5)));
    Ok(())
}

#[test]
fn test_dimensions_webp_header_answers_size() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(7, 5, image::ImageFormat::WebP)?;

    // -- Exec
    let size = dimensions(&bytes);

    // -- Check
    assert_eq!(size, Some((7, 5)));
    Ok(())
}

#[test]
fn test_dimensions_text_answers_none() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = b"not an image at all";

    // -- Exec
    let size = dimensions(bytes);

    // -- Check
    assert_eq!(size, None);
    Ok(())
}

#[test]
fn test_dimensions_truncated_png_answers_none() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(7, 5, image::ImageFormat::Png)?;
    let truncated = &bytes[..16];

    // -- Exec
    let size = dimensions(truncated);

    // -- Check
    assert_eq!(size, None);
    Ok(())
}

#[test]
fn test_dimensions_truncated_jpeg_answers_none() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(13, 9, image::ImageFormat::Jpeg)?;
    let truncated = &bytes[..8];

    // -- Exec
    let size = dimensions(truncated);

    // -- Check
    assert_eq!(size, None);
    Ok(())
}

// endregion: --- dimensions
