use super::*;
use crate::tools::fs::core::version_token;
use crate::types::ToolResultContent;
use agnt_kernel::bus::CancelTx;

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

/// The face is the window header, a blank line, then the content numbered from
/// the window's first line. The window runs from the 1-based offset to the
/// offset plus the shown lines. The header carries the token of the window it
/// shows. An empty window names its cause instead of a range.
#[test]
fn read_model_face_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        path: &'static str,
        content: &'static str,
        offset: Option<usize>,
        limit: Option<usize>,
        total_lines: usize,
        expected: &'static str,
    }

    let cases = vec![
        Case {
            name: "header then content",
            path: "src/main.rs",
            content: "fn main() {}\n",
            offset: None,
            limit: None,
            total_lines: 1,
            expected: "src/main.rs: lines 1..1 of 1 (version v1)\n\n1: fn main() {}\n",
        },
        Case {
            name: "the offset opens the window",
            path: "notes.txt",
            content: "line3\nline4\n",
            offset: Some(3),
            limit: None,
            total_lines: 5,
            expected: "notes.txt: lines 3..4 of 5 (version v1)\n\n3: line3\n4: line4\n",
        },
        Case {
            name: "an unterminated last line still counts",
            path: "two.txt",
            content: "alpha\nbeta",
            offset: None,
            limit: None,
            total_lines: 2,
            expected: "two.txt: lines 1..2 of 2 (version v1)\n\n1: alpha\n2: beta",
        },
        Case {
            name: "an offset of five shows lines five to seven",
            path: "doc.txt",
            content: "l5\nl6\nl7\n",
            offset: Some(5),
            limit: Some(3),
            total_lines: 20,
            expected: "doc.txt: lines 5..7 of 20 (version v1)\n\n5: l5\n6: l6\n7: l7\n",
        },
        Case {
            name: "a two-digit last line widens the gutter",
            path: "wide.txt",
            content: "nine\nten\neleven\n",
            offset: Some(9),
            limit: Some(3),
            total_lines: 30,
            expected: "wide.txt: lines 9..11 of 30 (version v1)\n\n 9: nine\n10: ten\n11: eleven\n",
        },
        Case {
            name: "an offset past the end names the past-end cause",
            path: "a.txt",
            content: "",
            offset: Some(10),
            limit: None,
            total_lines: 3,
            expected: "a.txt: 0 lines shown: offset 10 is past end of file (has 3 lines)",
        },
        Case {
            name: "a zero limit names the limit",
            path: "b.txt",
            content: "",
            offset: Some(1),
            limit: Some(0),
            total_lines: 4,
            expected: "b.txt: 0 lines shown: limit 0 requested (has 4 lines)",
        },
        Case {
            name: "the past-end cause outranks a zero limit",
            path: "c.txt",
            content: "",
            offset: Some(10),
            limit: Some(0),
            total_lines: 3,
            expected: "c.txt: 0 lines shown: offset 10 is past end of file (has 3 lines)",
        },
        Case {
            name: "an empty file names itself",
            path: "empty.txt",
            content: "",
            offset: None,
            limit: None,
            total_lines: 0,
            expected: "empty.txt: 0 lines shown: the file is empty",
        },
        Case {
            name: "a window with no cause names its count",
            path: "r.txt",
            content: "",
            offset: None,
            limit: None,
            total_lines: 4,
            expected: "r.txt: 0 lines shown of 4",
        },
    ];

    // -- Exec & Check
    for case in cases {
        let blocks = vec![read_payload(
            case.path,
            case.content,
            case.offset,
            case.limit,
            case.total_lines,
        )];
        let face = ReadTool::model_face(&blocks);
        assert_eq!(face, case.expected, "case '{}': face", case.name);
    }
    Ok(())
}

/// A shape the handler never produces falls back to the block face: the check
/// is a parse of the whole payload, never a string search.
#[test]
fn read_model_face_falls_back_for_a_foreign_shape() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, Vec<ToolResultContent>)> = vec![
        ("plain text", vec![ToolResultContent::text("plain text")]),
        (
            "a missing path",
            vec![ToolResultContent::json(
                serde_json::json!({"content": "x\n", "total_lines": 1}),
            )],
        ),
        (
            "a line count that is not a number",
            vec![ToolResultContent::json(serde_json::json!({
                "path": "a.txt",
                "content": "x\n",
                "total_lines": "one"
            }))],
        ),
    ];

    // -- Exec & Check
    for (name, blocks) in cases {
        let face = ReadTool::model_face(&blocks);
        assert_eq!(
            face,
            crate::tools::limits::blocks_face(&blocks).unwrap_or_default(),
            "case '{name}': an unknown shape must fall back to the block face"
        );
    }
    Ok(())
}

// region:    --- Test Support

/// A probe over a fresh cancel channel nothing publishes on.
fn probe() -> CancelProbe {
    CancelProbe::new(&CancelTx::new("test", 8))
}

/// One structured read result, shaped exactly as the handler answers.
fn read_payload(
    path: &str,
    content: &str,
    offset: Option<usize>,
    limit: Option<usize>,
    total_lines: usize,
) -> ToolResultContent {
    ToolResultContent::json(serde_json::json!({
        "path": path,
        "content": content,
        "total_lines": total_lines,
        "offset": offset,
        "limit": limit,
        "version": "v1",
    }))
}

// endregion: --- Test Support
