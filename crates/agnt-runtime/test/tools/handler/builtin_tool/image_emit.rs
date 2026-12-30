//! The seam's image path: an image block inside the budget passes through, an
//! over-budget image is resized with a note, and an image that cannot be read
//! becomes a note alone.

use super::super::{BuiltinTool, ToolBudget};
use super::*;
use crate::types::{DocumentSourceKind, ImageMediaType, ToolOutput, ToolResultContent};
use agnt_kernel::bus::CancelTx;
use agnt_kernel::{ErrorRecord, ToolErrorKind};

// region:    --- Fixtures

/// A built-in tool whose answer carries a real 40x20 PNG after its face text.
struct PngImageTool;

impl BuiltinTool for PngImageTool {
    const NAME: &'static str = "png_image";

    async fn execute(
        _args: &serde_json::Value,
        _cwd: &Path,
        _cancel: &CancelTx,
    ) -> core::result::Result<ToolOutput, ErrorRecord> {
        let bytes = encoded_png(40, 20).map_err(tool_error)?;
        image_answer(bytes, ImageMediaType::PNG)
    }
}

/// A built-in tool whose answer carries a PNG header only: the size reads, the
/// pixel decode fails.
struct BrokenImageTool;

impl BuiltinTool for BrokenImageTool {
    const NAME: &'static str = "broken_image";

    async fn execute(
        _args: &serde_json::Value,
        _cwd: &Path,
        _cancel: &CancelTx,
    ) -> core::result::Result<ToolOutput, ErrorRecord> {
        image_answer(png_header(40, 20), ImageMediaType::PNG)
    }
}

/// A built-in tool whose answer carries an SVG block, a format the media crate
/// does not handle.
struct SvgImageTool;

impl BuiltinTool for SvgImageTool {
    const NAME: &'static str = "svg_image";

    async fn execute(
        _args: &serde_json::Value,
        _cwd: &Path,
        _cancel: &CancelTx,
    ) -> core::result::Result<ToolOutput, ErrorRecord> {
        image_answer(b"<svg/>".to_vec(), ImageMediaType::SVG)
    }
}

// endregion: --- Fixtures

// region:    --- Tests

/// An image block inside the budget passes through unchanged: same bytes, same
/// media type, and no note.
#[tokio::test]
async fn builtin_tool_image_within_budget_passes_through() -> TestResult<()> {
    // -- Setup & Fixtures
    let mut toolset = rig::tool::ToolSet::default();
    add_tool_with_budget::<PngImageTool>(
        &mut toolset,
        "png_image",
        "PNG image tool",
        text_budget(20_000),
    )?;
    let original = encoded_png(40, 20)?;

    // -- Exec
    let mut context = rig::tool::ToolContext::new();
    let result = toolset
        .execute(
            "png_image",
            &serde_json::json!({}).to_string(),
            &mut context,
        )
        .await;

    // -- Check
    let blocks = result.output().as_content();
    assert_eq!(
        blocks.len(),
        2,
        "the face text and the image block, got: {blocks:?}"
    );
    assert_eq!(blocks[0].as_text(), Some("face"));
    let ToolResultContent::Image(image) = &blocks[1] else {
        return Err("the second block must be the image".into());
    };
    assert_eq!(image.data, DocumentSourceKind::Raw(original));
    assert_eq!(image.media_type, Some(ImageMediaType::PNG));
    Ok(())
}

/// An image over the edge is resized to fit and named by a note.
#[tokio::test]
async fn builtin_tool_image_over_the_edge_emits_resized_and_note() -> TestResult<()> {
    // -- Setup & Fixtures
    let budget = ToolBudget::from_config(&crate::config::Config {
        max_image_edge_px: Some(10),
        ..crate::config::Config::default()
    });
    let mut toolset = rig::tool::ToolSet::default();
    add_tool_with_budget::<PngImageTool>(&mut toolset, "png_image", "PNG image tool", budget)?;

    // -- Exec
    let mut context = rig::tool::ToolContext::new();
    let result = toolset
        .execute(
            "png_image",
            &serde_json::json!({}).to_string(),
            &mut context,
        )
        .await;

    // -- Check
    let blocks = result.output().as_content();
    assert_eq!(
        blocks.len(),
        3,
        "the face, the note and the resized image, got: {blocks:?}"
    );
    assert_eq!(blocks[0].as_text(), Some("face"));
    assert_eq!(
        blocks[1].as_text(),
        Some("image resized 40x20 → 10x5 to fit budget")
    );
    let ToolResultContent::Image(image) = &blocks[2] else {
        return Err("the third block must be the resized image".into());
    };
    assert_eq!(image.media_type, Some(ImageMediaType::PNG));
    let DocumentSourceKind::Raw(bytes) = &image.data else {
        return Err("the resized image must carry raw bytes".into());
    };
    let decoded = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)?;
    assert_eq!(
        (decoded.width(), decoded.height()),
        (10, 5),
        "the emitted image must be the resized one"
    );
    Ok(())
}

/// An image whose pixels cannot be decoded emits no image block and one text
/// block stating the reason.
#[tokio::test]
async fn builtin_tool_image_decode_failure_emits_note_and_no_image() -> TestResult<()> {
    // -- Setup & Fixtures
    let budget = ToolBudget::from_config(&crate::config::Config {
        max_image_edge_px: Some(10),
        ..crate::config::Config::default()
    });
    let mut toolset = rig::tool::ToolSet::default();
    add_tool_with_budget::<BrokenImageTool>(&mut toolset, "broken_image", "Broken image", budget)?;

    // -- Exec
    let mut context = rig::tool::ToolContext::new();
    let result = toolset
        .execute(
            "broken_image",
            &serde_json::json!({}).to_string(),
            &mut context,
        )
        .await;

    // -- Check
    let blocks = result.output().as_content();
    assert_eq!(
        blocks.len(),
        2,
        "the face and one note, no image, got: {blocks:?}"
    );
    let note = blocks[1]
        .as_text()
        .ok_or("the refusal must be a text block")?;
    assert!(
        note.starts_with("image not sent: ") && note.contains("decode"),
        "the note must state the decode failure, got: {note}"
    );
    assert!(
        blocks
            .iter()
            .all(|block| !matches!(block, ToolResultContent::Image(_))),
        "a refused image must emit no image block"
    );
    Ok(())
}

/// An image in a format the media crate does not handle emits no image block
/// and one text block stating the reason.
#[tokio::test]
async fn builtin_tool_image_unsupported_format_emits_note_and_no_image() -> TestResult<()> {
    // -- Setup & Fixtures
    let mut toolset = rig::tool::ToolSet::default();
    add_tool_with_budget::<SvgImageTool>(
        &mut toolset,
        "svg_image",
        "SVG image tool",
        text_budget(20_000),
    )?;

    // -- Exec
    let mut context = rig::tool::ToolContext::new();
    let result = toolset
        .execute(
            "svg_image",
            &serde_json::json!({}).to_string(),
            &mut context,
        )
        .await;

    // -- Check
    let blocks = result.output().as_content();
    assert_eq!(
        blocks.len(),
        2,
        "the face and one note, no image, got: {blocks:?}"
    );
    assert_eq!(
        blocks[1].as_text(),
        Some("image not sent: unsupported image format")
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// A tool answer of the face text followed by one raw image block.
fn image_answer(
    bytes: Vec<u8>,
    media_type: ImageMediaType,
) -> core::result::Result<ToolOutput, ErrorRecord> {
    ToolOutput::content(vec![
        ToolResultContent::text("face"),
        ToolResultContent::image_raw(bytes, Some(media_type), None),
    ])
    .map_err(tool_error)
}

fn tool_error(error: impl std::fmt::Display) -> ErrorRecord {
    ErrorRecord::new(ToolErrorKind::Other, error.to_string())
}

/// A real `width` x `height` PNG.
fn encoded_png(width: u32, height: u32) -> TestResult<Vec<u8>> {
    let image = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([(x % 251) as u8, (y % 241) as u8, ((x + y) % 239) as u8])
    }));
    let mut cursor = std::io::Cursor::new(Vec::new());
    image.write_to(&mut cursor, image::ImageFormat::Png)?;
    Ok(cursor.into_inner())
}

/// A PNG header naming `width` x `height` pixels and ending at the start of an
/// empty IDAT chunk: the dimension read stops there, the pixel decode fails.
fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    append_chunk(&mut bytes, b"IHDR", &ihdr);
    append_chunk(&mut bytes, b"IDAT", &[]);
    bytes
}

fn append_chunk(bytes: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    bytes.extend_from_slice(&(data.len() as u32).to_be_bytes());
    bytes.extend_from_slice(kind);
    bytes.extend_from_slice(data);
    let mut crc_input = kind.to_vec();
    crc_input.extend_from_slice(data);
    bytes.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

// endregion: --- Test Support
