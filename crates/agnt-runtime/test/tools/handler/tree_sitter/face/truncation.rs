//! The definitions and outline faces name the truncation their payload reports.

use super::*;
use crate::types::ToolResultContent;

/// A payload whose walk hit the entry cap carries `truncated`, and its face
/// ends on the count line that names the truncation.
#[test]
fn ast_definitions_and_outline_faces_mark_truncation() -> Result<()> {
    // -- Setup & Fixtures
    let mut payloads = vec![
        ("definitions", definitions_payload()),
        ("outline", outline_payload()),
    ];
    for (_, payload) in &mut payloads {
        if let ToolResultContent::Json { value } = payload {
            value["truncated"] = serde_json::json!(true);
        }
    }

    // -- Exec & Check
    for (mode, payload) in payloads {
        let blocks = vec![payload];
        let face =
            <AstTool as GrammarTool>::model_face(&serde_json::json!({"mode": mode}), &blocks);
        assert!(
            face.ends_with("\n3 definitions, truncated"),
            "case '{mode}': a truncated face must name the truncation, got '{face}'"
        );
        assert!(
            !face.ends_with("\n3 definitions"),
            "case '{mode}': the plain count line must not stand in for a truncated one"
        );
    }
    Ok(())
}
