use super::{
    MAX_TOOL_OUTPUT_BYTES, SPILL_CHUNK_BYTES, blocks_face, truncate_tool_output,
    truncate_tool_output_blocks,
};
use crate::types::{DocumentSourceKind, ImageMediaType, ToolResultContent};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn truncate_tool_output_passthrough_table() {
    // -- Setup & Fixtures
    let cases: Vec<(&str, String, usize)> = vec![
        (
            "short output",
            "hello, world".to_string(),
            MAX_TOOL_OUTPUT_BYTES,
        ),
        (
            "short output just under the limit",
            "a".repeat(MAX_TOOL_OUTPUT_BYTES - 1),
            MAX_TOOL_OUTPUT_BYTES,
        ),
        ("zero limit disables truncation", "x".repeat(100_000), 0),
        ("custom limit above the input", "a".repeat(25_000), 50_000),
        (
            "default limit above the input",
            "a".repeat(40_000),
            MAX_TOOL_OUTPUT_BYTES,
        ),
    ];

    // -- Exec & Check
    for (name, input, max_bytes) in cases {
        let result = truncate_tool_output(input.clone(), max_bytes);
        assert_eq!(
            result, input,
            "case '{name}': output must pass through unchanged"
        );
        assert!(
            !result.contains("[output truncated:"),
            "case '{name}': output must not contain a truncation marker"
        );
    }
}

#[test]
fn truncate_tool_output_truncation_table() {
    // -- Setup & Fixtures
    let cases: Vec<(&str, String, usize)> = vec![
        (
            "default limit",
            "x".repeat(MAX_TOOL_OUTPUT_BYTES + 1_000),
            MAX_TOOL_OUTPUT_BYTES,
        ),
        ("custom limit", "a".repeat(25_000), 20_000),
        (
            "default limit with 60KB",
            "a".repeat(60_000),
            MAX_TOOL_OUTPUT_BYTES,
        ),
    ];

    // -- Exec & Check
    for (name, input, max_bytes) in cases {
        let original_len = input.len();
        let result = truncate_tool_output(input, max_bytes);

        assert!(
            result.len() < original_len,
            "case '{name}': truncated result must be shorter than the input"
        );
        assert!(
            result.contains(&format!("[output truncated: {original_len} bytes total")),
            "case '{name}': marker must carry the original length, got: {}",
            &result[result.len().saturating_sub(200)..]
        );
        assert!(
            result.contains(&format!("showing first {max_bytes} bytes")),
            "case '{name}': marker must mention the bytes shown"
        );

        let has_file =
            result.contains("nu-agent-tool-output-") && result.contains("Use the `read` tool");
        let has_fallback = result.contains("Full output could not be saved.");
        assert!(
            has_file || has_fallback,
            "case '{name}': marker must reference a temp file or the fallback, got: {}",
            &result[result.len().saturating_sub(300)..]
        );
    }
}

#[test]
fn long_output_temp_file_contains_full_content() -> Result<()> {
    let original = "z".repeat(MAX_TOOL_OUTPUT_BYTES + 200);
    let result = truncate_tool_output(original.clone(), MAX_TOOL_OUTPUT_BYTES);

    // Extract file path from the result
    // Pattern: "Full output saved to: <path>."
    let marker = "Full output saved to: ";
    if let Some(start) = result.find(marker) {
        let after = &result[start + marker.len()..];
        // Path ends at ". Use the"
        let end = after
            .find(". Use the")
            .ok_or("expected '. Use the' after path")?;
        let file_path = &after[..end];

        let file_content = std::fs::read_to_string(file_path)?;
        let mut reconstructed = String::new();
        for line in file_content.lines() {
            let chunk = serde_json::from_str::<String>(line)
                .map_err(|_| "each spill line must parse as a JSON string")?;
            reconstructed.push_str(&chunk);
        }
        assert_eq!(
            reconstructed, original,
            "parsed spill lines joined in order must reconstruct the full original content"
        );

        // Clean up
        std::fs::remove_file(file_path).ok();
    } else {
        // If temp file write failed (CI without /tmp?), just check the fallback message
        assert!(
            result.contains("Full output could not be saved."),
            "expected file path or fallback message"
        );
    }

    Ok(())
}

#[test]
fn truncation_respects_utf8_char_boundary() -> Result<()> {
    // Build a string where a multi-byte character spans the boundary.
    // '€' is 3 bytes (0xE2 0x82 0xAC). We place it so it straddles MAX_TOOL_OUTPUT_BYTES.
    //
    // Fill with ASCII up to (MAX_TOOL_OUTPUT_BYTES - 2), then add '€' (3 bytes).
    // The last byte of '€' is at index MAX_TOOL_OUTPUT_BYTES, so slicing at
    // MAX_TOOL_OUTPUT_BYTES would cut the character in half.
    let prefix_len = MAX_TOOL_OUTPUT_BYTES - 2;
    let mut input = "a".repeat(prefix_len);
    input.push('€'); // adds 3 bytes: indices prefix_len, prefix_len+1, prefix_len+2
    // Total so far = prefix_len + 3 = MAX_TOOL_OUTPUT_BYTES + 1 → triggers truncation
    // Pad to make it clearly over the limit
    input.push_str(&"b".repeat(100));

    let result = truncate_tool_output(input, MAX_TOOL_OUTPUT_BYTES);

    // The truncated portion must be valid UTF-8 (Rust strings always are,
    // but we specifically check the truncation point is at a char boundary)
    // by verifying the prefix does NOT end with a partial '€'
    let truncation_start = result
        .find("\n[output truncated:")
        .ok_or("must have marker")?;
    let prefix = &result[..truncation_start];

    // Valid UTF-8 check: std::str::from_utf8 on bytes is the canonical test
    assert!(
        std::str::from_utf8(prefix.as_bytes()).is_ok(),
        "truncated prefix must be valid UTF-8"
    );

    // The boundary must be <= MAX_TOOL_OUTPUT_BYTES bytes
    assert!(
        prefix.len() <= MAX_TOOL_OUTPUT_BYTES,
        "prefix ({} bytes) must be <= MAX_TOOL_OUTPUT_BYTES ({})",
        prefix.len(),
        MAX_TOOL_OUTPUT_BYTES
    );

    // It should NOT include the '€' because that would require going to prefix_len+3
    // which is MAX_TOOL_OUTPUT_BYTES+1 — past the limit.
    // The boundary must be at prefix_len (just before '€').
    assert_eq!(
        prefix.len(),
        prefix_len,
        "truncation must fall at the char boundary just before '€'"
    );

    Ok(())
}

#[test]
fn truncate_tool_output_spill_file_reconstructs_original() -> Result<()> {
    // -- Setup & Fixtures
    // Content mixing newlines, multi-byte characters, and control characters,
    // so chunk boundaries must respect UTF-8 and JSON escaping must round-trip.
    let mut original = String::new();
    for i in 0..500 {
        original.push_str(&format!("line {i}: value € {i}\n"));
        if i % 50 == 0 {
            original.push('\u{1}');
        }
    }
    let max_bytes = 200;

    // -- Exec
    let result = truncate_tool_output(original.clone(), max_bytes);
    let Some(file_path) = extract_spill_path(&result) else {
        // Write-failure environment: only the fallback wording is observable.
        assert!(
            result.contains("Full output could not be saved."),
            "expected a spill path or the fallback message"
        );
        return Ok(());
    };

    // -- Check
    let body = std::fs::read_to_string(file_path)?;
    let mut reconstructed = String::new();
    let mut line_count = 0;
    for line in body.lines() {
        let chunk = serde_json::from_str::<String>(line)
            .map_err(|_| "each spill line must parse as a JSON string")?;
        reconstructed.push_str(&chunk);
        line_count += 1;
    }
    assert!(
        line_count >= 2,
        "spill file must hold multiple chunk lines, got {line_count}"
    );
    assert_eq!(
        reconstructed, original,
        "parsed chunks joined in order must equal the original output"
    );

    std::fs::remove_file(file_path).ok();
    Ok(())
}

#[test]
fn truncate_tool_output_spill_lines_respect_chunk_cap() -> Result<()> {
    // -- Setup & Fixtures
    // Worst case for JSON encoding: control characters expand to six bytes
    // each (\u00XX), so a naive byte-slice chunker would overflow the cap.
    let mut original = String::new();
    while original.len() < 5_000 {
        original.push('\u{1}');
        original.push('€');
        original.push('\n');
    }

    // -- Exec
    let result = truncate_tool_output(original.clone(), 100);
    let Some(file_path) = extract_spill_path(&result) else {
        assert!(
            result.contains("Full output could not be saved."),
            "expected a spill path or the fallback message"
        );
        return Ok(());
    };

    // -- Check
    let body = std::fs::read_to_string(file_path)?;
    let mut reconstructed = String::new();
    for (idx, line) in body.lines().enumerate() {
        assert!(
            line.len() <= SPILL_CHUNK_BYTES,
            "spill line {idx} is {} bytes, over the {SPILL_CHUNK_BYTES}-byte cap",
            line.len()
        );
        let chunk = serde_json::from_str::<String>(line)
            .map_err(|_| "each spill line must parse as a JSON string")?;
        reconstructed.push_str(&chunk);
    }
    assert_eq!(
        reconstructed, original,
        "chunk boundaries must fall on UTF-8 character boundaries"
    );

    std::fs::remove_file(file_path).ok();
    Ok(())
}

#[test]
fn truncate_tool_output_success_message_describes_jsonl_layout() -> Result<()> {
    // -- Setup & Fixtures
    let original = "x".repeat(5_000);

    // -- Exec
    let result = truncate_tool_output(original.clone(), 100);

    // -- Check
    assert!(
        result.contains(&format!(
            "\n[output truncated: {} bytes total, showing first 100 bytes. ",
            original.len()
        )),
        "message must keep the truncation prefix"
    );
    assert!(
        result.contains("Use the `read` tool"),
        "recovery instruction must stay reachable"
    );
    assert!(
        result.contains("one JSON-encoded string per line"),
        "message must name the file layout"
    );
    assert!(
        result.contains("JSON-parse each line and join the parsed strings in order"),
        "message must describe the reconstruction method"
    );

    if let Some(file_path) = extract_spill_path(&result) {
        std::fs::remove_file(file_path).ok();
    }
    Ok(())
}

#[test]
fn blocks_face_joins_text_and_serializes_json() -> Result<()> {
    // -- Setup & Fixtures
    let content = vec![
        ToolResultContent::text("out"),
        ToolResultContent::Json {
            value: serde_json::json!({"k": 1}),
        },
        ToolResultContent::text("err"),
    ];

    // -- Exec
    let face = blocks_face(&content);

    // -- Check
    assert_eq!(
        face.as_deref(),
        Some("out\n{\"k\":1}\nerr"),
        "a text block contributes its text and a JSON block its serialized value, joined in order"
    );
    Ok(())
}

/// The text face truncates with its spill note, and the image blocks ride after
/// it unchanged and in their original order: an image never becomes text and is
/// never dropped.
#[test]
fn truncate_tool_output_blocks_keeps_the_image_on_text_overflow() -> Result<()> {
    // -- Setup & Fixtures
    let first = ToolResultContent::image_raw(vec![7u8; 40], Some(ImageMediaType::PNG), None);
    let second = ToolResultContent::image_raw(vec![9u8; 30], Some(ImageMediaType::JPEG), None);
    let content = vec![
        ToolResultContent::text("x".repeat(200)),
        first.clone(),
        ToolResultContent::Json {
            value: serde_json::json!({"k": "v"}),
        },
        second.clone(),
    ];

    // -- Exec
    let output = truncate_tool_output_blocks(&content, 50)?;

    // -- Check
    let blocks = output.as_content();
    assert_eq!(
        blocks.len(),
        3,
        "the truncated text face then both images, got: {blocks:?}"
    );
    let face = blocks[0]
        .as_text()
        .ok_or("the first block must be the text face")?;
    assert!(
        face.contains("[output truncated:"),
        "the text face keeps the spill note, got: {face}"
    );
    assert_eq!(
        blocks[1], first,
        "the first image must ride through unchanged"
    );
    assert_eq!(
        blocks[2], second,
        "the second image must keep its place after the first"
    );
    if let Some(file_path) = extract_spill_path(face) {
        std::fs::remove_file(file_path).ok();
    }
    Ok(())
}

/// An image payload over the image cap counts 0 against the text budget:
/// truncation leaves the image untouched and `agnt_media::fit` resizes it.
#[test]
fn truncate_tool_output_blocks_leaves_an_over_budget_image_to_fit() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = encoded_png(40, 20)?;
    let image = ToolResultContent::image_raw(bytes, Some(ImageMediaType::PNG), None);
    let content = vec![ToolResultContent::text("out"), image];
    let image_budget = agnt_media::ImageBudget {
        max_edge_px: 10,
        max_pixels: 10_000,
        max_bytes: 1,
    };

    // -- Exec
    let output = truncate_tool_output_blocks(&content, 50)?;

    // -- Check
    assert_eq!(
        output.as_content(),
        content.as_slice(),
        "an image never counts against the text budget"
    );
    let ToolResultContent::Image(image) = &output.as_content()[1] else {
        return Err("the second block must be the image".into());
    };
    let DocumentSourceKind::Raw(payload) = &image.data else {
        return Err("the image must carry raw bytes".into());
    };
    assert!(
        payload.len() > 50,
        "the fixture image must outgrow the text budget, got {} bytes",
        payload.len()
    );

    // -- Exec & Check: the image caps, not the text budget, bound the image
    let fitted = agnt_media::fit(payload, agnt_media::MediaType::Png, &image_budget)?;
    assert!(
        matches!(fitted, agnt_media::Fit::Resized { .. }),
        "fit must resize the image the text budget left alone, got: {fitted:?}"
    );
    Ok(())
}

/// A zero budget leaves the answer alone, images included.
#[test]
fn truncate_tool_output_blocks_zero_budget_keeps_the_image() -> Result<()> {
    // -- Setup & Fixtures
    let image = ToolResultContent::image_raw(vec![7u8; 500], Some(ImageMediaType::PNG), None);
    let content = vec![ToolResultContent::text("x".repeat(200)), image];

    // -- Exec
    let output = truncate_tool_output_blocks(&content, 0)?;

    // -- Check
    assert_eq!(
        output.as_content(),
        content.as_slice(),
        "a zero budget must answer the content unchanged, images included"
    );
    Ok(())
}

// region:    --- Test Support

/// A real `width` x `height` PNG, small enough for a unit test.
fn encoded_png(width: u32, height: u32) -> Result<Vec<u8>> {
    let image = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([(x % 251) as u8, (y % 241) as u8, ((x + y) % 239) as u8])
    }));
    let mut cursor = std::io::Cursor::new(Vec::new());
    image.write_to(&mut cursor, image::ImageFormat::Png)?;
    Ok(cursor.into_inner())
}

/// Extract the spill-file path from a truncation message, if one was written.
fn extract_spill_path(result: &str) -> Option<&str> {
    let marker = "Full output saved to: ";
    let start = result.find(marker)? + marker.len();
    let after = &result[start..];
    let end = after.find(". Use the")?;
    Some(&after[..end])
}

// endregion: --- Test Support
