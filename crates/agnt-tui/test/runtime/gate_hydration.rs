//! The replayed gate card: the row a hydrated snapshot draws when its gate record
//! carries the boundary's filled content, and the row it draws when it does not.
//!
//! The fold's input is the record the replay boundary hands it; these cases build
//! that record by hand, so no plugin engine runs here. The fill's fidelity to the
//! live render is pinned in `agnt-runtime`.

use super::*;

use agnt_render::transcript::entry::TranscriptEntry;

/// A gate record for the call `name`/`arguments`, carrying `preview` as the
/// card's content — the shape the replay boundary hands the fold.
fn gate_record(
    name: &str,
    arguments: &str,
    preview: Option<&str>,
) -> agnt_kernel::PermissionRecord {
    agnt_kernel::PermissionRecord::Requested {
        request_id: agnt_kernel::RequestId::from_minted("perm-0000000000000011"),
        call: ToolCall::new(
            ToolName(name.to_string()),
            agnt_runtime::tools::handler::ToolSource::Builtin,
            arguments,
        ),
        rule_identity: format!("tool:{name}"),
        scope: "tool".to_string(),
        pattern: name.to_string(),
        target_field: None,
        mode: None,
        summary: "{}".to_string(),
        shows_preview: true,
        preview: preview.map(str::to_string),
    }
}

/// WHEN a hydrated tool snapshot carries a filled gate record, THE row SHALL
/// carry the card its content draws; WHEN the record carries no content, THE row
/// SHALL draw no card and keep the stored body and verdict.
#[test]
fn hydration_renders_the_gate_card_the_snapshot_carries() -> Result<()> {
    // -- Setup & Fixtures: the boundary's filled record, then a stripped one.
    let preview = "graph TD\nnodes: a, b\nedges:\n  a --> b";
    let filled_args = r#"{"content":"graph TD; a-->b","path":"diagram.md"}"#;
    let stripped_args = r#"{"content":"graph TD; x-->y","path":"other.md"}"#;
    let result_text =
        r#"{"result":"wrote diagram.md","display":"graph TD\nnodes: a, b\nedges:\n  a --> b"}"#;
    let mut filled = UiMessageSnapshot::new("tool", String::new())
        .with_tool_name("write_diagram".to_string())
        .with_tool_details(
            Some(filled_args.to_string()),
            Some(result_text.to_string()),
            Some(true),
        );
    filled.gate = Some(gate_record("write_diagram", filled_args, Some(preview)));
    let mut stripped = UiMessageSnapshot::new("tool", String::new())
        .with_tool_name("write_diagram".to_string())
        .with_tool_details(
            Some(stripped_args.to_string()),
            Some(result_text.to_string()),
            Some(true),
        );
    stripped.gate = Some(gate_record("write_diagram", stripped_args, None));
    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));

    // -- Exec
    coordinator.hydrate_transcript_from_messages(vec![filled, stripped], None);

    // -- Check: the filled row draws the record's content; the stripped row
    // draws nothing and keeps its body and verdict.
    let tools: Vec<&agnt_render::transcript::entry::ToolEntry> = coordinator
        .state()
        .transcript
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            TranscriptEntry::Tool(tool) => Some(tool),
            _ => None,
        })
        .collect();
    assert_eq!(tools.len(), 2, "one row per replayed call");
    let carried = tools
        .first()
        .and_then(|tool| tool.preview.as_ref())
        .ok_or("the filled record must draw its card")?;
    let card: String = carried
        .project_lines()
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.text.as_str())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        card, preview,
        "the card is the record's content, drawn verbatim"
    );
    let quiet = tools.get(1).ok_or("should have the stripped row")?;
    assert!(
        quiet.preview.is_none(),
        "a record with no content draws no card"
    );
    assert_eq!(quiet.status, ItemStatus::Done, "the persisted verdict");
    assert!(
        quiet.result.is_some(),
        "the stored result body stays on the row"
    );
    Ok(())
}
