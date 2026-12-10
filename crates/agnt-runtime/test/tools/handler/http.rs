use super::http::{HttpArgs, HttpTool, process_body};
use crate::tools::handler::builtin_tool::BuiltinTool;
use crate::types::ToolResultContent;
use agnt_kernel::bus::CancelTx;

const DEFAULT_MAX_LENGTH: usize = 12000;

// --- parse_args tests ---

#[test]
fn parse_args_table() -> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, serde_json::Value, Option<&str>, Option<usize>)> = vec![
        (
            "minimal",
            serde_json::json!({"url": "https://example.com"}),
            None,
            None,
        ),
        (
            "raw mode",
            serde_json::json!({"url": "https://example.com", "mode": "raw"}),
            Some("raw"),
            None,
        ),
        (
            "custom max length",
            serde_json::json!({"url": "https://example.com", "max_length": 500}),
            None,
            Some(500),
        ),
    ];

    // -- Exec & Check
    for (name, value, expected_mode, expected_max_length) in cases {
        let args: HttpArgs = serde_json::from_value(value)?;
        assert_eq!(args.url, "https://example.com", "case '{name}': url");
        assert_eq!(args.mode.as_deref(), expected_mode, "case '{name}': mode");
        assert_eq!(
            args.max_length, expected_max_length,
            "case '{name}': max_length"
        );
    }

    Ok(())
}

// --- HttpTool::execute error path tests ---

#[tokio::test]
async fn http_execute_error_table() -> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, serde_json::Value, &[&str])> = vec![
        ("missing url", serde_json::json!({}), &["Invalid"]),
        (
            "ftp scheme",
            serde_json::json!({"url": "ftp://example.com"}),
            &["http://", "https://"],
        ),
        ("empty url", serde_json::json!({"url": ""}), &[]),
    ];

    // -- Exec & Check
    for (name, args, expected_fragments) in cases {
        let result = HttpTool::execute(
            &args,
            std::path::Path::new("/tmp"),
            &CancelTx::new("test", 8),
        )
        .await;
        let err = result.err().ok_or("expected an error for this url")?;
        assert_eq!(
            err.kind,
            super::ToolErrorKind::InvalidArgs,
            "case '{name}': kind"
        );
        assert!(
            expected_fragments.is_empty()
                || expected_fragments
                    .iter()
                    .any(|fragment| err.message.contains(fragment)),
            "case '{name}': message must contain one of {expected_fragments:?}, got: {}",
            err.message
        );
    }
    Ok(())
}

// --- process_body tests ---

#[test]
fn process_body_table() {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        body: String,
        content_type: &'static str,
        mode: &'static str,
        max_length: usize,
        expected_truncated: bool,
        expected_equals_body: bool,
        expected_contains: Option<&'static str>,
        expected_absent: Option<&'static str>,
        expected_bytes: Option<usize>,
        expected_chars: Option<usize>,
    }

    let cases = vec![
        Case {
            name: "truncation applied",
            body: "x".repeat(DEFAULT_MAX_LENGTH + 500),
            content_type: "text/plain",
            mode: "raw",
            max_length: DEFAULT_MAX_LENGTH,
            expected_truncated: true,
            expected_equals_body: false,
            expected_contains: None,
            expected_absent: None,
            expected_bytes: Some(DEFAULT_MAX_LENGTH),
            expected_chars: None,
        },
        Case {
            name: "no truncation when short",
            body: "hello world".to_string(),
            content_type: "text/plain",
            mode: "raw",
            max_length: DEFAULT_MAX_LENGTH,
            expected_truncated: false,
            expected_equals_body: true,
            expected_contains: None,
            expected_absent: None,
            expected_bytes: None,
            expected_chars: None,
        },
        Case {
            name: "html triggers markdown conversion",
            body: "<h1>Hello</h1>".to_string(),
            content_type: "text/html",
            mode: "markdown",
            max_length: DEFAULT_MAX_LENGTH,
            expected_truncated: false,
            expected_equals_body: false,
            expected_contains: Some("# Hello"),
            expected_absent: Some("<h1>"),
            expected_bytes: None,
            expected_chars: None,
        },
        Case {
            name: "raw mode skips conversion",
            body: "<h1>Hello</h1>".to_string(),
            content_type: "text/html",
            mode: "raw",
            max_length: DEFAULT_MAX_LENGTH,
            expected_truncated: false,
            expected_equals_body: false,
            expected_contains: Some("<h1>"),
            expected_absent: None,
            expected_bytes: None,
            expected_chars: None,
        },
        Case {
            name: "non html skips conversion",
            body: "<h1>Hello</h1>".to_string(),
            content_type: "application/json",
            mode: "markdown",
            max_length: DEFAULT_MAX_LENGTH,
            expected_truncated: false,
            expected_equals_body: false,
            expected_contains: Some("<h1>"),
            expected_absent: None,
            expected_bytes: None,
            expected_chars: None,
        },
        Case {
            name: "truncation respects char boundary multibyte",
            body: "🦀".repeat(DEFAULT_MAX_LENGTH + 10),
            content_type: "text/plain",
            mode: "raw",
            max_length: DEFAULT_MAX_LENGTH,
            expected_truncated: true,
            expected_equals_body: false,
            expected_contains: None,
            expected_absent: None,
            expected_bytes: None,
            expected_chars: Some(DEFAULT_MAX_LENGTH),
        },
    ];

    // -- Exec & Check
    for case in cases {
        let (content, truncated) = process_body(
            case.body.clone(),
            case.content_type,
            case.mode,
            case.max_length,
        );
        assert_eq!(
            truncated, case.expected_truncated,
            "case '{}': truncated",
            case.name
        );
        if case.expected_equals_body {
            assert_eq!(content, case.body, "case '{}': content", case.name);
        }
        if let Some(fragment) = case.expected_contains {
            assert!(
                content.contains(fragment),
                "case '{}': content must contain {fragment}, got: {content}",
                case.name
            );
        }
        if let Some(fragment) = case.expected_absent {
            assert!(
                !content.contains(fragment),
                "case '{}': content must not contain {fragment}, got: {content}",
                case.name
            );
        }
        if let Some(bytes) = case.expected_bytes {
            assert_eq!(content.len(), bytes, "case '{}': byte length", case.name);
        }
        if let Some(chars) = case.expected_chars {
            assert_eq!(
                content.chars().count(),
                chars,
                "case '{}': char count",
                case.name
            );
        }
    }
}

// --- HttpTool::model_face tests ---

/// The face is the status line, the content-type line, a blank line, then the
/// content; a truncated body appends the shown-bytes line.
#[test]
fn http_model_face_table() -> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        url: &'static str,
        status: u16,
        content_type: &'static str,
        content: &'static str,
        length: usize,
        truncated: bool,
        expected: &'static str,
    }

    let cases = vec![
        Case {
            name: "header then content",
            url: "https://example.com/page",
            status: 200,
            content_type: "text/markdown",
            content: "# Hello",
            length: 7,
            truncated: false,
            expected: "HTTP 200 https://example.com/page\ncontent-type: text/markdown\n\n# Hello",
        },
        Case {
            name: "missing content type leaves its line empty",
            url: "https://example.com/x",
            status: 404,
            content_type: "",
            content: "not found",
            length: 9,
            truncated: false,
            expected: "HTTP 404 https://example.com/x\ncontent-type: \n\nnot found",
        },
        Case {
            name: "truncated appends the shown bytes",
            url: "https://example.com/big",
            status: 200,
            content_type: "text/plain",
            content: "abc",
            length: 12000,
            truncated: true,
            expected: "HTTP 200 https://example.com/big\ncontent-type: text/plain\n\nabc\n[truncated: 12000 bytes shown]",
        },
    ];

    // -- Exec & Check
    for case in cases {
        let blocks = vec![http_payload(
            case.url,
            case.status,
            case.content_type,
            case.content,
            case.length,
            case.truncated,
        )];
        let face = HttpTool::model_face(&blocks);
        assert_eq!(face, case.expected, "case '{}': face", case.name);
    }
    Ok(())
}

/// A shape the handler never produces falls back to the block face: the check
/// is a parse of the whole payload, never a string search.
#[test]
fn http_model_face_falls_back_for_a_foreign_shape()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, Vec<ToolResultContent>)> = vec![
        ("plain text", vec![ToolResultContent::text("plain text")]),
        (
            "a missing status",
            vec![ToolResultContent::json(serde_json::json!({
                "url": "https://example.com",
                "content_type": "text/plain",
                "content": "x",
                "length": 1,
                "truncated": false
            }))],
        ),
        (
            "a content type that is not a string",
            vec![ToolResultContent::json(serde_json::json!({
                "url": "https://example.com",
                "status": 200,
                "content_type": 1,
                "content": "x",
                "length": 1,
                "truncated": false
            }))],
        ),
    ];

    // -- Exec & Check
    for (name, blocks) in cases {
        let face = HttpTool::model_face(&blocks);
        assert_eq!(
            face,
            crate::tools::limits::blocks_face(&blocks).unwrap_or_default(),
            "case '{name}': an unknown shape must fall back to the block face"
        );
    }
    Ok(())
}

// region:    --- Test Support

/// One structured http result, shaped exactly as the handler answers.
fn http_payload(
    url: &str,
    status: u16,
    content_type: &str,
    content: &str,
    length: usize,
    truncated: bool,
) -> ToolResultContent {
    ToolResultContent::json(serde_json::json!({
        "url": url,
        "status": status,
        "content_type": content_type,
        "mode": "markdown",
        "content": content,
        "length": length,
        "truncated": truncated,
    }))
}

// endregion: --- Test Support
