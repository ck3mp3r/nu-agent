use super::*;

pub(super) use crate::test_support::fold_record;
pub(super) use agnt_runtime::protocol::events::{
    CompactionRecord, CompactionSource, SessionRecord,
};

/// In-place tool mutations defer their measure to the frame: the index stays
/// valid at the current width, and the frame's flush equals a wholesale rebuild.
#[test]
fn test_transcript_store_set_tool_result_at_keeps_the_memo_valid() -> Result<()> {
    // -- Setup & Fixtures: an indexed store whose tool entry has a preview.
    let width = 60;
    let mut state = AppState::default();
    push_user(&mut state, "run the edit");
    state.transcript.push_entry(tool_entry());
    state.transcript.rebuild_memo(width);
    assert!(state.transcript.memo_valid(width));

    // -- Exec: complete the tool with a tall diff display.
    let index = state.transcript.len() - 1;
    let Some(TranscriptEntry::Tool(tool)) = state.transcript.entry_mut(index) else {
        return Err("the entry must be a tool entry".into());
    };
    tool.result = Some(diff_display());

    // -- Check: the index is still valid, and the frame's flush matches.
    assert!(
        state.transcript.memo_valid(width),
        "an in-place result must not invalidate the height index"
    );
    state.transcript.ensure_memo(width);
    assert_matches_wholesale(&state, width, "after set_tool_result_at")?;
    Ok(())
}

/// The preview path behaves like the result path: the frame's flush measures the
/// mutated entry and the index stays valid.
#[test]
fn test_transcript_store_set_tool_preview_at_keeps_the_memo_valid() -> Result<()> {
    // -- Setup & Fixtures
    let width = 48;
    let mut state = AppState::default();
    push_user(&mut state, "write the file");
    state.transcript.push_entry(tool_entry());
    state.transcript.rebuild_memo(width);
    assert!(state.transcript.memo_valid(width));

    // -- Exec: attach a multi-row code preview.
    let index = state.transcript.len() - 1;
    assert!(
        state.transcript.set_tool_preview_at(index, code_display()),
        "the entry must be a tool entry"
    );

    // -- Check
    assert!(
        state.transcript.memo_valid(width),
        "an in-place preview must not invalidate the height index"
    );
    state.transcript.ensure_memo(width);
    assert_matches_wholesale(&state, width, "after set_tool_preview_at")?;
    Ok(())
}

/// WHEN a card attaches to a tool entry while another entry is pending, THE
/// fold SHALL measure nothing, and THE frame's flush SHALL measure both once.
///
/// The second seam: before the deferral the attach path measured its target
/// eagerly, so a permission fold paid a full widget projection.
#[test]
fn test_transcript_store_tool_card_attach_defers_to_the_frame() -> Result<()> {
    // -- Setup & Fixtures: a measured store whose tail entry is a tool call.
    let width = 60;
    let mut state = AppState::default();
    push_user(&mut state, "run the edit");
    state.transcript.push_entry(tool_entry());
    state.transcript.rebuild_memo(width);
    let (_, calls_before) = state.transcript.remeasure_cost();
    let tool_index = state.transcript.len() - 1;

    // -- Exec: the card attaches — the fold's only measure candidate.
    assert!(
        state
            .transcript
            .set_tool_preview_at(tool_index, code_display()),
        "the tail entry must be a tool entry"
    );
    let (_, calls_in_fold) = state.transcript.remeasure_cost();

    // -- Check: the attach path measured nothing.
    assert_eq!(
        calls_in_fold, calls_before,
        "a card attach must not measure inside the fold"
    );

    // -- Exec: the frame reads the index.
    state.transcript.ensure_memo(width);

    // -- Check: the frame measured the card's entry once, and it is the entry
    // the warn will name.
    assert_eq!(
        state
            .transcript
            .remeasure_cost()
            .1
            .saturating_sub(calls_before),
        1,
        "the frame measures the card's entry once"
    );
    assert_eq!(
        state.transcript.last_remeasure_index(),
        Some(tool_index),
        "the warn names the last entry the frame measured"
    );
    Ok(())
}

/// A stale index stays stale: a mutation before any rebuild reports no width
/// validity, and the next rebuild reproduces the wholesale geometry.
#[test]
fn test_transcript_store_in_place_mutation_does_not_fake_validity() -> Result<()> {
    // -- Setup & Fixtures: a store whose index was never built.
    let width = 60;
    let mut state = AppState::default();
    push_user(&mut state, "run the edit");
    state.transcript.push_entry(tool_entry());
    assert!(!state.transcript.memo_valid(width));

    // -- Exec
    let index = state.transcript.len() - 1;
    let Some(TranscriptEntry::Tool(tool)) = state.transcript.entry_mut(index) else {
        return Err("the entry must be a tool entry".into());
    };
    tool.result = Some(diff_display());

    // -- Check: the mutation does not invent validity — and the next rebuild
    // yields the wholesale geometry.
    assert!(
        !state.transcript.memo_valid(width),
        "a mutation must not report an index it never built"
    );
    state.transcript.rebuild_memo(width);
    assert_matches_wholesale(&state, width, "after the rebuild")?;
    Ok(())
}

/// A compaction sweep's completion moves the task line's status in place, so the
/// index stays valid and the frame's flush matches a wholesale rebuild.
#[test]
fn test_transcript_store_compaction_completion_keeps_the_memo_valid() -> Result<()> {
    // -- Setup & Fixtures: an in-progress compaction block, indexed.
    let width = 72;
    let mut state = AppState::default();
    push_user(&mut state, "compact please");
    fold_record(
        &mut state,
        SessionRecord::Compaction(CompactionRecord::Started {
            source: CompactionSource::Auto,
        }),
    );
    state.transcript.rebuild_memo(width);
    assert!(state.transcript.memo_valid(width));

    // -- Exec
    fold_record(
        &mut state,
        SessionRecord::Compaction(CompactionRecord::Completed {
            source: Some(CompactionSource::Auto),
            summary: "the swept context".to_string(),
        }),
    );

    // -- Check: the task line moved to Done and the index stayed valid.
    assert!(
        state.transcript.memo_valid(width),
        "an in-place task-status mutation must not invalidate the height index"
    );
    state.transcript.ensure_memo(width);
    assert_matches_wholesale(&state, width, "after the sweep completed")?;
    Ok(())
}

// -- Test Support

/// Assert the store's plan is valid at `width`, then compare its total and its
/// whole frame plan against a wholesale rebuild of the same entries. The plan is
/// the only geometry, so its equality pins every rect and every spacer row — a
/// start row compared on its own would pin less.
fn assert_matches_wholesale(state: &AppState, width: usize, context: &str) -> Result<()> {
    assert!(
        state.transcript.memo_valid(width),
        "index must stay valid {context}"
    );
    let mut wholesale = state.transcript.clone();
    wholesale.rebuild_memo(width);
    assert_eq!(
        state.transcript.total_visual_rows(),
        wholesale.total_visual_rows(),
        "total rows must equal a wholesale rebuild {context}"
    );
    assert_eq!(
        state.transcript.frame_plan(),
        wholesale.frame_plan(),
        "frame plan must equal a wholesale rebuild {context}"
    );
    Ok(())
}

/// A tool entry with no display, ready for an in-place mutation.
fn tool_entry() -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName("edit".to_string()),
            agnt_runtime::tools::handler::ToolSource::Unknown,
            r#"{"path":"src/main.rs"}"#,
        ),
        preview: None,
        result: None,
        status: ItemStatus::InProgress,
        elapsed_millis: None,
        requested_seconds: None,
    })
}

/// A multi-row diff display, tall enough that a stale measurement shows.
fn diff_display() -> Display {
    Display {
        title: Some("edit src/main.rs".to_string()),
        sections: vec![DisplaySection {
            label: Some("src/main.rs".to_string()),
            kind: ContentKind::Diff {
                language: "rust".to_string(),
                path: "src/main.rs".to_string(),
            },
            content: "@@ -1,3 +1,3 @@\n-old one\n-old two\n+new one\n+new two\n".to_string(),
            stats: None,
        }],
    }
}

/// A multi-row code display for the preview path.
fn code_display() -> Display {
    Display {
        title: Some("write src/main.rs".to_string()),
        sections: vec![DisplaySection {
            label: Some("src/main.rs".to_string()),
            kind: ContentKind::Code {
                language: "rust".to_string(),
            },
            content: "fn main() {\n    println!(\"one\");\n    println!(\"two\");\n    println!(\"three\");\n}\n"
                .to_string(),
            stats: None,
        }],
    }
}
