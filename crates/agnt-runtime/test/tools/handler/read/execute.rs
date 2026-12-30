//! The `ReadTool::run` answers: the text window, the image facts and the
//! unsupported reason, each one JSON block.

use super::read_support::{png_header, probe};
use super::*;
use crate::tools::fs::core::version_token;
use crate::types::{DocumentSourceKind, ImageMediaType, ToolResultContent};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn read_execute_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        content: &'static str,
        args: serde_json::Value,
        expected_total_lines: i64,
        expected_offset: Option<usize>,
        expected_present: Vec<&'static str>,
        expected_absent: Vec<&'static str>,
    }

    let cases = vec![
        Case {
            name: "returns file content",
            content: "hello world\n",
            args: serde_json::json!({}),
            expected_total_lines: 1,
            expected_offset: None,
            expected_present: vec!["hello world"],
            expected_absent: vec![],
        },
        Case {
            name: "returns total lines",
            content: "line1\nline2\nline3\n",
            args: serde_json::json!({}),
            expected_total_lines: 3,
            expected_offset: None,
            expected_present: vec!["line1", "line2", "line3"],
            expected_absent: vec![],
        },
        Case {
            name: "offset names the first line it returns",
            content: "line1\nline2\nline3\nline4\nline5\n",
            args: serde_json::json!({"offset": 2, "limit": 3}),
            expected_total_lines: 5,
            expected_offset: Some(2),
            expected_present: vec!["line2", "line3", "line4"],
            expected_absent: vec!["line1", "line5"],
        },
        Case {
            name: "respects limit",
            content: "line1\nline2\nline3\nline4\nline5\n",
            args: serde_json::json!({"offset": 1, "limit": 3}),
            expected_total_lines: 5,
            expected_offset: Some(1),
            expected_present: vec!["line1", "line3"],
            expected_absent: vec!["line4"],
        },
        Case {
            name: "an offset past the end still answers, with no lines",
            content: "line1\nline2\nline3\n",
            args: serde_json::json!({"offset": 10}),
            expected_total_lines: 3,
            expected_offset: Some(10),
            expected_present: vec![],
            expected_absent: vec!["line1", "line3"],
        },
    ];

    // -- Exec & Check
    for case in cases {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test.txt");
        std::fs::write(&path, case.content)?;
        let mut args = case.args.clone();
        args["path"] = serde_json::json!(path.to_str().ok_or("temp path must be UTF-8")?);

        let result = ReadTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
        let result = result
            .as_json()
            .ok_or("read must answer with one JSON block")?;

        let content = result["content"]
            .as_str()
            .ok_or("content must be a string")?;
        assert_eq!(
            result["total_lines"], case.expected_total_lines,
            "case '{}': total_lines",
            case.name
        );
        let expected_offset = case
            .expected_offset
            .map_or(serde_json::Value::Null, |offset| serde_json::json!(offset));
        assert_eq!(
            result["offset"], expected_offset,
            "case '{}': the offset echo",
            case.name
        );
        for fragment in &case.expected_present {
            assert!(
                content.contains(fragment),
                "case '{}': content must contain {fragment}, got {content}",
                case.name
            );
        }
        for fragment in &case.expected_absent {
            assert!(
                !content.contains(fragment),
                "case '{}': content must not contain {fragment}, got {content}",
                case.name
            );
        }
        let expected_version = version_token(content);
        assert_eq!(
            result["version"].as_str(),
            Some(expected_version.as_str()),
            "case '{}': version must hash the returned window",
            case.name
        );
        assert!(
            result.get("kind").is_none(),
            "case '{}': a text answer carries no kind field",
            case.name
        );
    }
    Ok(())
}

/// Line numbers are 1-based, so there is no line zero: the handler rejects the
/// offset before it reads the file.
#[test]
fn read_offset_zero_is_rejected() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.txt");
    std::fs::write(&path, "line1\nline2\n")?;
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?,
        "offset": 0
    });

    // -- Exec
    let error = ReadTool::run(&args, dir.path(), &probe())
        .err()
        .ok_or("offset zero must be rejected")?;

    // -- Check
    assert_eq!(error.kind, super::super::ToolErrorKind::InvalidArgs);
    assert!(
        error.message.contains("1-based"),
        "the message must state the 1-based rule, got '{}'",
        error.message
    );
    Ok(())
}

#[test]
fn read_missing_file_returns_runtime_error() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let args = serde_json::json!({ "path": "/nonexistent/path/file.txt" });

    // -- Exec
    let error = ReadTool::run(&args, dir.path(), &probe())
        .err()
        .ok_or("a missing file must fail the call")?;

    // -- Check
    assert_eq!(error.kind, super::super::ToolErrorKind::Other);
    Ok(())
}

/// An image answers its header facts in one JSON block, then the image block
/// the seam fits: the path, the kind, the header's pixel size, the file's byte
/// length, the format name and the bytes themselves.
#[test]
fn read_image_answers_image_shape() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("sample.png");
    let bytes = png_header(640, 480);
    std::fs::write(&path, &bytes)?;
    let path_text = path.to_str().ok_or("temp path must be UTF-8")?;
    let args = serde_json::json!({ "path": path_text });

    // -- Exec
    let output = ReadTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
    let blocks = output.as_content();

    // -- Check
    let [
        ToolResultContent::Json { value: result },
        ToolResultContent::Image(image),
    ] = blocks
    else {
        return Err("an image read must answer one JSON block and one image block".into());
    };
    assert_eq!(result["path"], serde_json::json!(path_text));
    assert_eq!(result["kind"], serde_json::json!("image"));
    assert_eq!(result["width"], serde_json::json!(640));
    assert_eq!(result["height"], serde_json::json!(480));
    assert_eq!(result["bytes"], serde_json::json!(bytes.len()));
    assert_eq!(result["media_type"], serde_json::json!("png"));
    assert!(
        result.get("content").is_none(),
        "an image answer carries no text window"
    );
    assert_eq!(image.media_type, Some(ImageMediaType::PNG));
    assert_eq!(image.data, DocumentSourceKind::Raw(bytes));
    Ok(())
}

/// The image magic bytes name a format but the header names no size: the answer
/// is the unsupported shape, as a success result, and its reason names the
/// unreadable header.
#[test]
fn read_image_unreadable_header_answers_unsupported_shape() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("broken.png");
    let bytes = png_header(640, 480);
    std::fs::write(&path, &bytes[..16])?;
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?
    });

    // -- Exec
    let result = ReadTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
    let result = result
        .as_json()
        .ok_or("read must answer with one JSON block")?;

    // -- Check
    assert_eq!(result["kind"], serde_json::json!("unsupported"));
    let reason = result["reason"]
        .as_str()
        .ok_or("an unsupported answer must carry a reason")?;
    assert!(
        reason.contains("header"),
        "the reason must name the unreadable header, got {reason:?}"
    );
    Ok(())
}

/// Bytes that are neither text nor an image answer the unsupported shape as a
/// success result: the kind, a non-empty reason, and no line count.
#[test]
fn read_unsupported_bytes_answer_unsupported_shape() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("sample.bin");
    std::fs::write(&path, [0x00, 0x01, 0x02, 0x03])?;
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?
    });

    // -- Exec
    let result = ReadTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
    let result = result
        .as_json()
        .ok_or("read must answer with one JSON block")?;

    // -- Check
    assert_eq!(result["kind"], serde_json::json!("unsupported"));
    assert_eq!(
        result["reason"],
        serde_json::json!("not a text or image file")
    );
    assert!(
        result.get("total_lines").is_none(),
        "an unsupported answer carries no line count"
    );
    Ok(())
}

/// `detect` scans only the first 8192 bytes, so a file whose non-UTF-8 tail sits
/// past that window is classified as text; the read cannot decode it as text
/// and answers the unsupported shape with the UTF-8 reason.
#[test]
fn read_text_invalid_utf8_past_scan_window_answers_unsupported_shape() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("late-invalid.txt");
    let mut bytes = vec![b'a'; 8192];
    bytes.push(0xC3);
    std::fs::write(&path, &bytes)?;
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?
    });

    // -- Exec
    let result = ReadTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
    let result = result
        .as_json()
        .ok_or("read must answer with one JSON block")?;

    // -- Check
    assert_eq!(result["kind"], serde_json::json!("unsupported"));
    assert_eq!(
        result["reason"],
        serde_json::json!("the text is not valid UTF-8")
    );
    assert!(
        result.get("content").is_none(),
        "an unsupported answer carries no text window"
    );
    Ok(())
}
