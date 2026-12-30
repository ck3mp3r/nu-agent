//! The `ReadTool::model_face` lines: the numbered text window, the image line,
//! the unsupported line, and the fall-back face of a foreign shape.

use super::read_support::read_payload;
use super::*;
use crate::types::{ImageMediaType, ToolResultContent};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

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

/// The image face is one line naming the path, the media type, the pixel size
/// and the byte count; the image block that follows the JSON block adds
/// nothing to the text.
#[test]
fn read_model_face_image_line_names_path_media_type_dimensions_and_bytes() -> Result<()> {
    // -- Setup & Fixtures
    let blocks = vec![
        ToolResultContent::json(serde_json::json!({
            "path": "pics/photo.png",
            "kind": "image",
            "width": 640,
            "height": 480,
            "bytes": 12345,
            "media_type": "png",
        })),
        ToolResultContent::image_raw(vec![7u8; 8], Some(ImageMediaType::PNG), None),
    ];

    // -- Exec
    let face = ReadTool::model_face(&blocks);

    // -- Check
    assert_eq!(face, "pics/photo.png: image png 640x480 (12345 bytes)");
    assert!(
        !face.contains('\n'),
        "the image face must be one line: {face:?}"
    );
    Ok(())
}

/// The unsupported face is one line naming the path and the reason, with no
/// line count.
#[test]
fn read_model_face_unsupported_line_names_path_and_reason() -> Result<()> {
    // -- Setup & Fixtures
    let blocks = vec![ToolResultContent::json(serde_json::json!({
        "path": "a.bin",
        "kind": "unsupported",
        "reason": "not a text or image file",
    }))];

    // -- Exec
    let face = ReadTool::model_face(&blocks);

    // -- Check
    assert_eq!(face, "a.bin: unsupported: not a text or image file");
    assert!(
        !face.contains("lines"),
        "the unsupported face carries no line count: {face:?}"
    );
    assert!(
        !face.contains('\n'),
        "the unsupported face must be one line: {face:?}"
    );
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
