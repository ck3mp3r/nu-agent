use super::*;
use agnt_media::{MediaKind, MediaType};

// ═══════════════════════════════════════════════════════════════════════════════
// Tests: read
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn read_file_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        content: &'static str,
        offset: Option<usize>,
        limit: Option<usize>,
        expected_content: &'static str,
        expected_total_lines: usize,
    }

    let cases = vec![
        Case {
            name: "full content and metadata",
            content: "line1\nline2\nline3\n",
            offset: None,
            limit: None,
            expected_content: "line1\nline2\nline3\n",
            expected_total_lines: 3,
        },
        Case {
            name: "an offset of one names the first line",
            content: "a\nb\nc\nd\n",
            offset: Some(1),
            limit: Some(2),
            expected_content: "a\nb\n",
            expected_total_lines: 4,
        },
        Case {
            name: "empty file is deterministic",
            content: "",
            offset: None,
            limit: None,
            expected_content: "",
            expected_total_lines: 0,
        },
        Case {
            name: "offset beyond eof returns an empty window",
            content: "x\ny\n",
            offset: Some(10),
            limit: Some(3),
            expected_content: "",
            expected_total_lines: 2,
        },
        Case {
            name: "offset only windows from the offset to the end",
            content: "a\nb\nc\nd\n",
            offset: Some(3),
            limit: None,
            expected_content: "c\nd\n",
            expected_total_lines: 4,
        },
        Case {
            name: "limit only returns the first lines",
            content: "a\nb\nc\nd\n",
            offset: None,
            limit: Some(2),
            expected_content: "a\nb\n",
            expected_total_lines: 4,
        },
        Case {
            name: "offset zero acts as the first line at this layer",
            content: "only\n",
            offset: Some(0),
            limit: None,
            expected_content: "only\n",
            expected_total_lines: 1,
        },
    ];

    // -- Exec & Check
    for case in cases {
        let dir = tempdir()?;
        let file = dir.path().join("sample.txt");
        fs::write(&file, case.content)?;

        let response = read_file(
            &file,
            ReadRequest {
                offset: case.offset,
                limit: case.limit,
            },
        )
        .map_err(|e| format!("{e:?}"))?;

        assert_eq!(
            response.content.as_deref(),
            Some(case.expected_content),
            "case '{}': content",
            case.name
        );
        assert_eq!(
            response.total_lines,
            Some(case.expected_total_lines),
            "case '{}': total_lines",
            case.name
        );
        assert_eq!(response.offset, case.offset, "case '{}': offset", case.name);
        assert_eq!(response.limit, case.limit, "case '{}': limit", case.name);
        assert_eq!(
            response.version.as_deref(),
            Some(version_token(case.expected_content).as_str()),
            "case '{}': version must hash the returned window",
            case.name
        );
        assert_eq!(response.kind, MediaKind::Text, "case '{}': kind", case.name);
    }
    Ok(())
}

/// The token guards the window the answer carries, not the file behind it: two
/// ranges of one file carry two tokens, and a repeated read of one range carries
/// the same token. A full read carries the whole file, so its token is the
/// full-content hash.
#[test]
fn read_file_version_is_window_scoped() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    let file = dir.path().join("sample.txt");
    let full_content = "line1\nline2\nline3\nline4\n";
    fs::write(&file, full_content)?;
    let request = |offset: Option<usize>, limit: Option<usize>| ReadRequest { offset, limit };

    // -- Exec
    let full = read_file(&file, request(None, None)).map_err(|e| format!("{e:?}"))?;
    let head = read_file(&file, request(Some(1), Some(2))).map_err(|e| format!("{e:?}"))?;
    let tail = read_file(&file, request(Some(3), Some(2))).map_err(|e| format!("{e:?}"))?;
    let head_again = read_file(&file, request(Some(1), Some(2))).map_err(|e| format!("{e:?}"))?;

    // -- Check
    for response in [&full, &head, &tail] {
        let content = response
            .content
            .as_deref()
            .ok_or("a text read must carry its content")?;
        let version = response
            .version
            .as_deref()
            .ok_or("a text read must carry its version")?;
        assert_eq!(
            version,
            version_token(content),
            "version must hash the returned window, got content {content:?}"
        );
    }
    assert_eq!(
        full.version.as_deref(),
        Some(version_token(full_content).as_str()),
        "a full read must carry the full-content hash"
    );
    assert_ne!(head.version, tail.version, "different windows must differ");
    assert_eq!(
        head.version, head_again.version,
        "the same window of an unchanged file must repeat its token"
    );
    assert_ne!(
        head.version, full.version,
        "a window's token must differ from the full file's token"
    );
    Ok(())
}

/// An image answers its header facts: the size the header names, the file's
/// byte length and the format the magic bytes carry, and no text window.
#[test]
fn read_file_image_answers_header_facts() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    let file = dir.path().join("sample.png");
    let bytes = png_header(640, 480);
    fs::write(&file, &bytes)?;

    // -- Exec
    let response = read_file(
        &file,
        ReadRequest {
            offset: None,
            limit: None,
        },
    )
    .map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(response.kind, MediaKind::Image);
    assert_eq!(response.width, Some(640));
    assert_eq!(response.height, Some(480));
    assert_eq!(response.bytes, Some(bytes.len() as u64));
    assert_eq!(response.media_type, Some(MediaType::Png));
    assert_eq!(
        response.image.as_deref(),
        Some(bytes.as_slice()),
        "the answer must carry the file's bytes for the image block"
    );
    assert_eq!(response.content, None);
    assert_eq!(response.total_lines, None);
    assert_eq!(response.version, None);
    assert_eq!(response.reason, None);
    Ok(())
}

/// The image magic bytes name a format, but the header names no size: the
/// answer is the unsupported shape and its reason names the header.
#[test]
fn read_file_unreadable_image_header_answers_unsupported() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    let file = dir.path().join("broken.png");
    let bytes = png_header(640, 480);
    fs::write(&file, &bytes[..16])?;

    // -- Exec
    let response = read_file(
        &file,
        ReadRequest {
            offset: None,
            limit: None,
        },
    )
    .map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(response.kind, MediaKind::Unsupported);
    let reason = response
        .reason
        .as_deref()
        .ok_or("a refusal must carry a reason")?;
    assert!(
        reason.contains("header"),
        "the reason must name the unreadable header, got {reason:?}"
    );
    assert_eq!(response.content, None);
    assert_eq!(response.width, None);
    Ok(())
}

/// Bytes that are neither text nor a readable image answer the unsupported
/// shape, with a reason and no window at all.
#[test]
fn read_file_unsupported_bytes_answer_reason() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    let file = dir.path().join("sample.bin");
    fs::write(&file, [0x00, 0x01, 0x02, 0x03])?;

    // -- Exec
    let response = read_file(
        &file,
        ReadRequest {
            offset: None,
            limit: None,
        },
    )
    .map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(response.kind, MediaKind::Unsupported);
    assert_eq!(response.reason.as_deref(), Some("not a text or image file"));
    assert_eq!(response.content, None);
    assert_eq!(response.total_lines, None);
    assert_eq!(response.version, None);
    Ok(())
}

/// `detect` scans only the first 8192 bytes, so a file whose non-UTF-8 tail sits
/// past that window is classified as text; the read cannot decode it as text
/// and answers the unsupported shape.
#[test]
fn read_file_text_invalid_utf8_past_scan_window_answers_unsupported() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    let file = dir.path().join("late-invalid.txt");
    let mut bytes = vec![b'a'; 8192];
    bytes.push(0xC3);
    fs::write(&file, &bytes)?;

    // -- Exec
    let response = read_file(
        &file,
        ReadRequest {
            offset: None,
            limit: None,
        },
    )
    .map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(response.kind, MediaKind::Unsupported);
    assert_eq!(
        response.reason.as_deref(),
        Some("the text is not valid UTF-8")
    );
    assert_eq!(response.content, None);
    Ok(())
}

// region:    --- Test Support

/// A PNG header naming `width` x `height` pixels and ending at the start of an
/// empty IDAT chunk: the dimension read stops there, so no pixel data follows.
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

/// One PNG chunk: its length, its type, its data and its CRC over type and
/// data.
fn append_chunk(bytes: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    bytes.extend_from_slice(&(data.len() as u32).to_be_bytes());
    bytes.extend_from_slice(kind);
    bytes.extend_from_slice(data);
    let mut crc_input = kind.to_vec();
    crc_input.extend_from_slice(data);
    bytes.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

/// The CRC-32 checksum a PNG chunk carries.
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
