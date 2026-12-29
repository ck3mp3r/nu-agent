//! The store's frame plan against the drawer's plan over the same items.
//!
//! The pane plans from a measure memo and the drawer projects each entry, so the
//! two reach the frame by different means. These drivers pin that the means do not
//! matter: the same items, at the same width, give the same rects, the same spacer
//! rows and the same height — which is what makes the memo a memo and not a second
//! source of geometry.

use super::*;

use agnt_render::planner::LayoutPlanner;
use agnt_render::transcript::entry::ReasoningEntry;
use agnt_render::transcript::manager::TranscriptManager;
use agnt_render::transcript::render::RowContext;

/// The width every fixture is planned at.
const WIDTH: usize = 48;

/// WHEN the pane plans its frame from the measure memo, THEN every rect, every
/// spacer row and the frame's height SHALL equal the drawer's plan over the same
/// items — the memo answers a row count, and the plan is the only geometry.
#[test]
fn test_transcript_frame_plan_matches_the_drawers_plan_over_the_same_items() -> Result<()> {
    // -- Setup & Fixtures: a transcript that meets every rule in the pair table —
    // user → rail, rail → banded tool, tool → tool (zero spacers), tool →
    // assistant, assistant → user, and the closing user row.
    let mut state = AppState::default();
    push_user(&mut state, "a prompt");
    state.transcript.push_entry(reasoning("a rail"));
    state.transcript.push_entry(banded_tool());
    state.transcript.push_entry(simple_tool_entry());
    push_assistant(&mut state, "a reply");
    push_user(&mut state, "a second prompt");
    state.transcript.rebuild_memo(WIDTH);
    let drawer = LayoutPlanner::plan(&manager(&state), &RowContext::new(WIDTH, false, 0));

    // -- Exec
    let pane = state.transcript.frame_plan();

    // -- Check
    assert_eq!(
        pane.total_rows, drawer.total_rows,
        "the pane's height must be the drawer's plan's height"
    );
    assert_eq!(
        pane.items.len(),
        drawer.items.len(),
        "one block per entry and one per spacer, on both sides"
    );
    for (pane_item, drawer_item) in pane.items.iter().zip(drawer.items.iter()) {
        assert_eq!(
            pane_item.index, drawer_item.index,
            "the block owns the same item"
        );
        assert_eq!(
            pane_item.rect, drawer_item.rect,
            "the block lands on the same rect"
        );
    }
    Ok(())
}

/// WHEN the pane plans its frame from the memo, THEN every spacer block SHALL
/// carry the row the manager's rules made, and every entry block SHALL carry no
/// rows at all — its count is the memo's answer, and the surface paints it from
/// its own cache.
#[test]
fn test_transcript_frame_plan_carries_the_spacer_rows_and_nothing_else() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    push_user(&mut state, "a prompt");
    state.transcript.push_entry(simple_tool_entry());
    push_assistant(&mut state, "a reply");
    state.transcript.rebuild_memo(WIDTH);
    let drawer = LayoutPlanner::plan(&manager(&state), &RowContext::new(WIDTH, false, 0));

    // -- Exec
    let pane = state.transcript.frame_plan();

    // -- Check
    let spacers = pane
        .items
        .iter()
        .filter(|item| !item.rows.is_empty())
        .count();
    assert_eq!(
        spacers, 2,
        "user → tool owes 1 row and tool → assistant 1; the user block carries its own margins"
    );
    for (pane_item, drawer_item) in pane.items.iter().zip(drawer.items.iter()) {
        if pane_item.entry.is_some() {
            continue;
        }
        assert_eq!(
            pane_item.rows, drawer_item.rows,
            "a spacer block carries the manager's own row"
        );
    }
    for pane_item in pane.items.iter().filter(|item| item.entry.is_some()) {
        let entry = state
            .transcript
            .entries()
            .get(pane_item.index)
            .ok_or("an entry block addresses an entry")?;
        assert_eq!(
            pane_item.rect.rows,
            crate::test_support::entry_rows(entry, WIDTH),
            "an entry block's rows are the memo's measured count"
        );
    }
    Ok(())
}

/// WHEN a click resolves a visual row, THEN THE store SHALL answer the entry the
/// plan paints on that row: an entry's own rows belong to the entry itself, a
/// spacer row to the entry below it, and a row past the frame's height to no entry
/// at all.
#[test]
fn test_transcript_frame_plan_resolves_a_click_to_the_row_it_paints() -> Result<()> {
    // -- Setup & Fixtures: one user turn — its two margins and its prose — the
    // pair's bare row, then one reply.
    let mut state = AppState::default();
    push_user(&mut state, "a prompt");
    push_assistant(&mut state, "a reply");
    state.transcript.rebuild_memo(WIDTH);
    let total = state.transcript.total_visual_rows();

    // -- Exec & Check
    for row in 0..3 {
        assert_eq!(
            state.transcript.entry_at_visual_row(row),
            Some(0),
            "the user block's own row {row} is its own"
        );
    }
    assert_eq!(
        state.transcript.entry_at_visual_row(3),
        Some(1),
        "the pair's bare row belongs to the entry below it"
    );
    assert_eq!(
        state.transcript.entry_at_visual_row(4),
        Some(1),
        "the reply's own row is its own"
    );
    assert_eq!(
        state.transcript.entry_at_visual_row(total),
        None,
        "a row past the frame's height belongs to no entry"
    );
    Ok(())
}

// -- Test Support

/// The drawer's item source over the store's entries: the same list, in the same
/// order, folded into a manager.
fn manager(state: &AppState) -> TranscriptManager {
    let mut manager = TranscriptManager::default();
    for entry in state.transcript.entries() {
        manager.append(entry.clone());
    }
    manager
}

/// A settled thinking rail.
fn reasoning(thinking: &str) -> TranscriptEntry {
    TranscriptEntry::Reasoning(ReasoningEntry {
        status: ItemStatus::Done,
        thinking: Some(thinking.to_string()),
        redacted: false,
        elapsed_millis: Some(1_240),
    })
}

/// A tool call whose display bands, so its own block opens and closes on a margin
/// row of the code surface.
fn banded_tool() -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName("nu".to_string()),
            agnt_runtime::tools::handler::ToolSource::Unknown,
            r#"{"command":"ls"}"#,
        ),
        preview: Some(Display {
            title: None,
            sections: vec![DisplaySection {
                label: None,
                kind: ContentKind::Code {
                    language: "nu".to_string(),
                },
                content: "ls | select name".to_string(),
                stats: None,
            }],
        }),
        result: None,
        status: ItemStatus::Done,
        elapsed_millis: None,
        requested_seconds: None,
    })
}
