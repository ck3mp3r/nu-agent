//! The page window and the paged face count lines.

use super::*;

use super::super::page::Page;
use crate::types::ToolResultContent;

/// A page covers `offset+1..last`, and the sequence is truncated only when it
/// continues past that window.
#[test]
fn page_window_table() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (0, 10, 534, Some((1, 10)), true),
        (100, 100, 534, Some((101, 200)), true),
        (500, 100, 534, Some((501, 534)), false),
        (534, 100, 534, None, false),
        (0, 0, 534, None, true),
        (0, 10, 5, Some((1, 5)), false),
        // A page size that would overflow the sum is bounded by the sequence.
        (usize::MAX - 1, 10, 534, None, false),
        (usize::MAX, 1, 534, None, false),
    ];

    // -- Exec & Check
    for (offset, limit, total, range, truncated) in cases {
        let page = Page { offset, limit };
        assert_eq!(
            page.range(total),
            range,
            "case {offset}/{limit} of {total}: range"
        );
        assert_eq!(
            page.truncated(total),
            truncated,
            "case {offset}/{limit} of {total}: truncation"
        );
    }
    Ok(())
}

/// A paged face names the 1-based range over the exact total.
#[test]
fn ast_nodes_face_names_the_page_range() -> Result<()> {
    // -- Setup & Fixtures
    let blocks = vec![nodes_page(1, (0, 0), 534, 100, 100, true)];

    // -- Exec
    let face = <AstTool as GrammarTool>::model_face(&serde_json::json!({"mode": "nodes"}), &blocks);

    // -- Check
    assert_eq!(
        face, "  @ 1:1-1:1\nnodes 101-200 of 534, truncated",
        "the paged nodes face"
    );
    Ok(())
}

/// A one-result page reads `{unit} 201-201 of 534`.
#[test]
fn ast_nodes_face_names_a_single_result_page() -> Result<()> {
    // -- Setup & Fixtures
    let blocks = vec![nodes_page(1, (200, 0), 534, 200, 1, true)];

    // -- Exec
    let face = <AstTool as GrammarTool>::model_face(&serde_json::json!({"mode": "nodes"}), &blocks);

    // -- Check
    assert_eq!(
        face, "  @ 201:1-201:1\nnodes 201-201 of 534, truncated",
        "a single-result page keeps the range"
    );
    Ok(())
}

/// An empty page drops the range and reads `{unit} 0 of {total}`.
#[test]
fn ast_definitions_face_names_an_empty_page() -> Result<()> {
    // -- Setup & Fixtures
    let blocks = vec![ToolResultContent::json(serde_json::json!({
        "file": "/tmp/sample.rs",
        "language": "rust",
        "definitions": [],
        "total": 534,
        "truncated": false,
        "offset": 600,
        "limit": 100,
    }))];

    // -- Exec
    let face =
        <AstTool as GrammarTool>::model_face(&serde_json::json!({"mode": "definitions"}), &blocks);

    // -- Check
    assert_eq!(
        face, "definitions 0 of 534",
        "an empty page names the total alone"
    );
    Ok(())
}

/// One nodes page payload: `count` nodes starting at `first`.
fn nodes_page(
    count: usize,
    first: (usize, usize),
    total: usize,
    offset: usize,
    limit: usize,
    truncated: bool,
) -> ToolResultContent {
    let nodes: Vec<serde_json::Value> = (0..count)
        .map(|i| {
            let row = first.0 + i;
            serde_json::json!({
                "text": null,
                "start_row": row,
                "start_col": first.1,
                "end_row": row,
                "end_col": first.1,
                "start_byte": 0,
                "end_byte": 0,
            })
        })
        .collect();
    ToolResultContent::json(serde_json::json!({
        "file": "/tmp/sample.rs",
        "language": "rust",
        "node_type": "let_declaration",
        "nodes": nodes,
        "total": total,
        "truncated": truncated,
        "offset": offset,
        "limit": limit,
    }))
}
