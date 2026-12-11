//! The render faces of the six `ast` modes.
//!
//! Each mode's answer shape renders as one text face: the capture lines for
//! query and refs, the position lines for nodes, the sexp for tree, the
//! depth-indented entries for outline, and the flat entries for definitions.
//! The payloads carry raw zero-based tree-sitter points; every face displays
//! each row and column plus one.

use super::*;
use crate::tools::limits::blocks_face;
use crate::types::ToolResultContent;

// The count-line truncation cases live in their own file: this one has reached
// the test-file size limit.
#[path = "face/truncation.rs"]
mod truncation;

#[path = "face/paging.rs"]
mod paging;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

const QUERY_FACE: &str =
    "match 0:\n  fn-name: process @ 3:4-3:11\nmatch 0:\n  fn-name: main @ 7:4-7:8\n2 matches";
const REFS_FACE: &str = "  name: Status @ 1:8-1:14\n  name: Status @ 5:13-5:19\n2 matches";
const NODES_FACE: &str = "  @ 2:5-2:16 let x = 1;\n  @ 3:5-3:11\n2 nodes";
const TREE_FACE: &str = "(source_file (function_item name: (identifier)))";
const OUTLINE_FACE: &str = "  mod_item outer @ 1:1\n    function_item inner @ 2:5\n  function_item top @ 6:1\n3 definitions";
const DEFINITIONS_FACE: &str = "  mod_item outer @ 1:1\n    mod_item outer\n  function_item inner @ 2:5\n    function_item inner\n  function_item top @ 6:1\n    function_item top\n3 definitions";

#[test]
fn ast_query_face_is_the_capture_lines() -> Result<()> {
    // -- Setup & Fixtures
    let blocks = vec![query_payload()];

    // -- Exec
    let face = <AstQueryTool as GrammarTool>::model_face(&serde_json::json!({}), &blocks);

    // -- Check
    assert_eq!(face, QUERY_FACE, "the query face");
    Ok(())
}

#[test]
fn ast_refs_face_is_the_capture_lines() -> Result<()> {
    // -- Setup & Fixtures
    let blocks = vec![refs_payload()];

    // -- Exec
    let face = <AstRefsTool as GrammarTool>::model_face(&serde_json::json!({}), &blocks);

    // -- Check
    assert_eq!(face, REFS_FACE, "the refs face");
    Ok(())
}

#[test]
fn ast_refs_face_marks_truncation() -> Result<()> {
    // -- Setup & Fixtures
    let blocks = vec![matches_payload(
        vec![serde_json::json!({
            "pattern_index": 0,
            "captures": {"name": capture(Some("Status"), (0, 7), (0, 13))}
        })],
        2,
        true,
    )];

    // -- Exec
    let face = <AstRefsTool as GrammarTool>::model_face(&serde_json::json!({}), &blocks);

    // -- Check
    assert_eq!(
        face, "  name: Status @ 1:8-1:14\n2 matches, truncated",
        "a truncated refs face marks the count line"
    );
    Ok(())
}

#[test]
fn ast_nodes_face_is_the_position_lines() -> Result<()> {
    // -- Setup & Fixtures
    let blocks = vec![nodes_payload()];

    // -- Exec
    let face = <AstNodesTool as GrammarTool>::model_face(&serde_json::json!({}), &blocks);

    // -- Check
    assert_eq!(face, NODES_FACE, "the nodes face");
    Ok(())
}

#[test]
fn ast_tree_face_is_the_sexp() -> Result<()> {
    // -- Setup & Fixtures
    let blocks = vec![tree_payload()];

    // -- Exec
    let face = <AstTreeTool as GrammarTool>::model_face(&serde_json::json!({}), &blocks);

    // -- Check
    assert_eq!(face, TREE_FACE, "the tree face is the sexp string alone");
    Ok(())
}

#[test]
fn ast_outline_face_indents_by_depth() -> Result<()> {
    // -- Setup & Fixtures
    let blocks = vec![outline_payload()];

    // -- Exec
    let face =
        <AstTool as GrammarTool>::model_face(&serde_json::json!({"mode": "outline"}), &blocks);

    // -- Check
    assert_eq!(face, OUTLINE_FACE, "the outline face");
    Ok(())
}

#[test]
fn ast_definitions_face_is_flat() -> Result<()> {
    // -- Setup & Fixtures
    let blocks = vec![definitions_payload()];

    // -- Exec
    let face =
        <AstTool as GrammarTool>::model_face(&serde_json::json!({"mode": "definitions"}), &blocks);

    // -- Check
    assert_eq!(face, DEFINITIONS_FACE, "the definitions face");
    Ok(())
}

#[test]
fn ast_query_face_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        blocks: Vec<ToolResultContent>,
        expected: &'static str,
    }

    let cases = vec![
        Case {
            name: "a null capture text keeps its position",
            blocks: vec![matches_payload(
                vec![serde_json::json!({
                    "pattern_index": 3,
                    "captures": {"fn-name": capture(None, (2, 3), (2, 10))}
                })],
                1,
                false,
            )],
            expected: "match 3:\n  fn-name: @ 3:4-3:11\n1 matches",
        },
        Case {
            name: "a truncated answer names the truncation",
            blocks: vec![matches_payload(
                vec![serde_json::json!({
                    "pattern_index": 0,
                    "captures": {"fn-name": capture(Some("process"), (2, 3), (2, 10))}
                })],
                5,
                true,
            )],
            expected: "match 0:\n  fn-name: process @ 3:4-3:11\n5 matches, truncated",
        },
        Case {
            name: "a zero result is the count line alone",
            blocks: vec![matches_payload(vec![], 0, false)],
            expected: "0 matches",
        },
    ];

    // -- Exec & Check
    for case in cases {
        let face = <AstQueryTool as GrammarTool>::model_face(&serde_json::json!({}), &case.blocks);
        assert_eq!(face, case.expected, "case '{}': face", case.name);
    }
    Ok(())
}

#[test]
fn ast_nodes_face_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        blocks: Vec<ToolResultContent>,
        expected: &'static str,
    }

    let cases = vec![
        Case {
            name: "every node carries its text",
            blocks: vec![nodes_answer(
                vec![node(Some("let x = 1;"), (1, 4), (1, 15))],
                1,
                false,
            )],
            expected: "  @ 2:5-2:16 let x = 1;\n1 nodes",
        },
        Case {
            name: "a node without text keeps no trailing space",
            blocks: vec![nodes_answer(vec![node(None, (2, 4), (2, 10))], 1, false)],
            expected: "  @ 3:5-3:11\n1 nodes",
        },
        Case {
            name: "a truncated answer names the truncation",
            blocks: vec![nodes_answer(vec![node(None, (2, 4), (2, 10))], 7, true)],
            expected: "  @ 3:5-3:11\n7 nodes, truncated",
        },
        Case {
            name: "a zero result is the count line alone",
            blocks: vec![nodes_answer(vec![], 0, false)],
            expected: "0 nodes",
        },
    ];

    // -- Exec & Check
    for case in cases {
        let face = <AstNodesTool as GrammarTool>::model_face(&serde_json::json!({}), &case.blocks);
        assert_eq!(face, case.expected, "case '{}': face", case.name);
    }
    Ok(())
}

/// The dispatch answers the face of the mode the arguments name, and never the
/// JSON envelope the default face would serialize.
#[test]
fn ast_tool_dispatches_the_mode_face_table() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, ToolResultContent, &str)> = vec![
        ("query", query_payload(), QUERY_FACE),
        ("refs", refs_payload(), REFS_FACE),
        ("nodes", nodes_payload(), NODES_FACE),
        ("tree", tree_payload(), TREE_FACE),
        ("outline", outline_payload(), OUTLINE_FACE),
        ("definitions", definitions_payload(), DEFINITIONS_FACE),
    ];

    // -- Exec & Check
    for (mode, payload, expected) in cases {
        let blocks = vec![payload];
        let face =
            <AstTool as GrammarTool>::model_face(&serde_json::json!({"mode": mode}), &blocks);
        assert_eq!(face, expected, "case '{mode}': the mode's own face");
        assert_ne!(
            face,
            blocks_face(&blocks).unwrap_or_default(),
            "case '{mode}': the face must not be the JSON envelope"
        );
    }
    Ok(())
}

/// A call that names no mode the tool parses keeps the blocks' own face.
#[test]
fn ast_tool_face_falls_back_without_a_known_mode() -> Result<()> {
    // -- Setup & Fixtures
    let cases = vec![
        ("no mode", serde_json::json!({"path": "main.rs"})),
        ("an unknown mode", serde_json::json!({"mode": "bogus"})),
        ("a mode of the wrong type", serde_json::json!({"mode": 7})),
    ];
    let blocks = vec![query_payload()];
    let expected = blocks_face(&blocks).unwrap_or_default();

    // -- Exec & Check
    for (name, args) in cases {
        let face = <AstTool as GrammarTool>::model_face(&args, &blocks);
        assert_eq!(
            face, expected,
            "case '{name}': a mode parse miss must fall back to the blocks' face"
        );
    }
    Ok(())
}

/// A shape the handler never produces falls back to the blocks' own face: the
/// check is a parse of the whole payload, never a search of its text.
#[test]
fn ast_mode_face_falls_back_for_a_foreign_shape() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, Vec<ToolResultContent>)> = vec![
        ("a text block", vec![ToolResultContent::text("plain")]),
        (
            "a query answer without its truncated flag",
            vec![ToolResultContent::json(
                serde_json::json!({"matches": [], "total_matches": 0}),
            )],
        ),
        (
            "a node without a numeric position",
            vec![ToolResultContent::json(serde_json::json!({
                "nodes": [{"start_row": "first"}],
                "total": 1,
                "truncated": false
            }))],
        ),
        (
            "an outline entry without children",
            vec![ToolResultContent::json(serde_json::json!({
                "definitions": [{
                    "kind": "struct_item",
                    "name": "Point",
                    "start_row": 0,
                    "start_col": 0
                }],
                "total": 1
            }))],
        ),
        ("two blocks", vec![query_payload(), query_payload()]),
    ];

    // -- Exec & Check
    for (name, blocks) in cases {
        let face = <AstQueryTool as GrammarTool>::model_face(&serde_json::json!({}), &blocks);
        assert_eq!(
            face,
            blocks_face(&blocks).unwrap_or_default(),
            "case '{name}': an unknown shape must fall back to the blocks' face"
        );
    }
    Ok(())
}

// region:    --- Test Support

/// One capture entry: its text (`None` renders as a null) and its zero-based
/// start and end position.
fn capture(text: Option<&str>, start: (usize, usize), end: (usize, usize)) -> serde_json::Value {
    serde_json::json!({
        "text": text,
        "start_row": start.0,
        "start_col": start.1,
        "end_row": end.0,
        "end_col": end.1,
        "start_byte": 0,
        "end_byte": 0,
    })
}

/// A query or refs answer: the matches, the total, and the truncation flag.
fn matches_payload(
    matches: Vec<serde_json::Value>,
    total_matches: usize,
    truncated: bool,
) -> ToolResultContent {
    ToolResultContent::json(serde_json::json!({
        "file": "/tmp/sample.rs",
        "language": "rust",
        "matches": matches,
        "truncated": truncated,
        "total_matches": total_matches,
    }))
}

fn query_payload() -> ToolResultContent {
    matches_payload(
        vec![
            serde_json::json!({
                "pattern_index": 0,
                "captures": {"fn-name": capture(Some("process"), (2, 3), (2, 10))}
            }),
            serde_json::json!({
                "pattern_index": 0,
                "captures": {"fn-name": capture(Some("main"), (6, 3), (6, 7))}
            }),
        ],
        2,
        false,
    )
}

fn refs_payload() -> ToolResultContent {
    matches_payload(
        vec![
            serde_json::json!({
                "pattern_index": 0,
                "captures": {"name": capture(Some("Status"), (0, 7), (0, 13))}
            }),
            serde_json::json!({
                "pattern_index": 0,
                "captures": {"name": capture(Some("Status"), (4, 12), (4, 18))}
            }),
        ],
        2,
        false,
    )
}

/// One node entry: its text (`None` renders as a null) and its position.
fn node(text: Option<&str>, start: (usize, usize), end: (usize, usize)) -> serde_json::Value {
    capture(text, start, end)
}

fn nodes_answer(nodes: Vec<serde_json::Value>, total: usize, truncated: bool) -> ToolResultContent {
    ToolResultContent::json(serde_json::json!({
        "file": "/tmp/sample.rs",
        "language": "rust",
        "node_type": "let_declaration",
        "nodes": nodes,
        "total": total,
        "truncated": truncated,
    }))
}

fn nodes_payload() -> ToolResultContent {
    nodes_answer(
        vec![
            node(Some("let x = 1;"), (1, 4), (1, 15)),
            node(None, (2, 4), (2, 10)),
        ],
        2,
        false,
    )
}

fn tree_payload() -> ToolResultContent {
    ToolResultContent::json(serde_json::json!({
        "file": "/tmp/sample.rs",
        "language": "rust",
        "tree": TREE_FACE,
    }))
}

/// One outline entry: its kind, its name, its position, and the definitions
/// nested inside it.
fn outline_entry(
    kind: &str,
    name: &str,
    position: (usize, usize),
    children: Vec<serde_json::Value>,
) -> serde_json::Value {
    serde_json::json!({
        "kind": kind,
        "name": name,
        "start_row": position.0,
        "start_col": position.1,
        "end_row": position.0,
        "end_col": position.1,
        "start_byte": 0,
        "end_byte": 0,
        "children": children,
    })
}

fn outline_payload() -> ToolResultContent {
    ToolResultContent::json(serde_json::json!({
        "file": "/tmp/sample.rs",
        "language": "rust",
        "definitions": [
            outline_entry(
                "mod_item",
                "outer",
                (0, 0),
                vec![outline_entry("function_item", "inner", (1, 4), vec![])]
            ),
            outline_entry("function_item", "top", (5, 0), vec![]),
        ],
        "total": 3,
        "truncated": false,
    }))
}

/// One flat definition entry: its kind, its name, its position, and the
/// declaration header the definitions face shows under the entry.
fn definition_entry(kind: &str, name: &str, position: (usize, usize)) -> serde_json::Value {
    serde_json::json!({
        "kind": kind,
        "name": name,
        "start_row": position.0,
        "start_col": position.1,
        "end_row": position.0,
        "end_col": position.1,
        "start_byte": 0,
        "end_byte": 0,
        "header": format!("{kind} {name}"),
    })
}

fn definitions_payload() -> ToolResultContent {
    ToolResultContent::json(serde_json::json!({
        "file": "/tmp/sample.rs",
        "language": "rust",
        "definitions": [
            definition_entry("mod_item", "outer", (0, 0)),
            definition_entry("function_item", "inner", (1, 4)),
            definition_entry("function_item", "top", (5, 0)),
        ],
        "total": 3,
        "truncated": false,
    }))
}

// endregion: --- Test Support
