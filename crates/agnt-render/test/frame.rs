//! The item plan's shape.
//!
//! One walk over the manager's items: every entry block carries the rows its
//! family shaped, every boundary block carries the spacer the manager's rule
//! returned for the pair, and the blocks sit on contiguous rects that add up to
//! the frame's height.

use crate::planner::{EntryFamily, FramePlan, LayoutPlanner};
use crate::transcript::entry::{MessageEntry, ReasoningEntry, ToolEntry, TranscriptEntry};
use crate::transcript::ir::{
    ContentKind, Display, DisplaySection, MessageRole, RowSurface, ToolName,
};
use crate::transcript::manager::TranscriptManager;
use crate::transcript::render::{FamilyRender, RowContext, RowIR};
use crate::transcript::renderer::ItemStatus;
use agnt_kernel::ToolCall;

// ---------------------------------------------------------------------------
// Row parity
// ---------------------------------------------------------------------------

/// WHEN the item plan runs over a manager holding the parity fixture, THEN every
/// entry block SHALL carry that entry's family row stream, every boundary block
/// SHALL carry the spacer the manager's rule returned for the pair, and the
/// blocks SHALL sit on contiguous rects that add up to the frame's height.
#[test]
fn test_frame_plan_items_rows_are_the_family_stream_and_the_rules() -> Result<()> {
    for width in [32usize, 80] {
        // -- Setup & Fixtures
        let ctx = RowContext::new(width, false, 0);
        let manager = parity_manager();
        let expected = expected_items(&manager, &ctx);

        // -- Exec
        let plan = LayoutPlanner::plan(&manager, &ctx);

        // -- Check
        let planned: Vec<(usize, Option<EntryFamily>, Vec<RowIR>)> = plan
            .items
            .iter()
            .map(|item| (item.index, item.entry, item.rows.clone()))
            .collect();
        assert_eq!(planned, expected, "plan rows at width {width}");
        assert_eq!(
            plan.items.len(),
            manager.entries().count() + spacers_owed(),
            "one block per entry, one per spacer"
        );
        assert_rects_are_contiguous(&plan);
    }
    Ok(())
}

/// WHEN the planned entry is a tool whose display bands, THEN the band's top and
/// bottom margin rows SHALL be rows of the entry block, and the planner SHALL add
/// no padding row to its rect.
#[test]
fn test_frame_plan_items_band_margins_are_entry_rows() -> Result<()> {
    // -- Setup & Fixtures
    let ctx = RowContext::new(80, false, 0);
    let manager = parity_manager();
    let banded = 2;

    // -- Exec
    let plan = LayoutPlanner::plan(&manager, &ctx);

    // -- Check
    let item = plan
        .items
        .iter()
        .find(|item| item.index == banded && item.rows.len() > 1)
        .ok_or("the banded tool is planned")?;
    assert_eq!(
        item.rect.rows,
        item.rows.len(),
        "the rect is exactly the rows, with no padding row added"
    );
    let band: Vec<usize> = item
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.line.surface == Some(RowSurface::Code))
        .map(|(index, _)| index)
        .collect();
    let first = band.first().ok_or("the band opens with a margin row")?;
    let last = band.last().ok_or("the band closes with a margin row")?;
    assert!(*first > 0, "the call row precedes the band's top margin");
    assert_eq!(
        *last,
        item.rows.len() - 1,
        "the band's bottom margin is the block's last row"
    );
    Ok(())
}

/// WHEN a planned tool entry settled with a measure, THEN its block's call row
/// SHALL carry the measure tail in its row text.
#[test]
fn test_frame_plan_items_tool_row_carries_the_measure_tail() -> Result<()> {
    // -- Setup & Fixtures
    let ctx = RowContext::new(80, false, 0);
    let mut manager = TranscriptManager::default();
    manager.append(TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName("write_diagram".to_string()),
            agnt_kernel::ToolSource::Unknown,
            r#"{"content":"graph TD"}"#,
        ),
        preview: None,
        result: Some(code_display()),
        status: ItemStatus::Done,
        elapsed_millis: Some(1_240),
        requested_seconds: None,
    }));

    // -- Exec
    let plan = LayoutPlanner::plan(&manager, &ctx);

    // -- Check
    let row = plan
        .items
        .first()
        .and_then(|item| item.rows.first())
        .ok_or("the tool plans a call row")?;
    let text: String = row
        .line
        .spans
        .iter()
        .map(|span| span.text.as_str())
        .collect();
    assert_eq!(
        text, "write_diagram · ⏱ 1.2s",
        "the planned call row carries the measure tail"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

/// The frame the plan answers: the entry sequence plus the spacers the rules owe,
/// re-derived from the manager's own answers.
fn expected_items(
    manager: &TranscriptManager,
    ctx: &RowContext,
) -> Vec<(usize, Option<EntryFamily>, Vec<RowIR>)> {
    let mut items = Vec::new();
    let mut above: Option<(usize, EntryFamily)> = None;
    for (index, entry) in manager.entries().enumerate() {
        let family = EntryFamily::of(entry);
        if let Some((above_index, above_family)) = above {
            for spacer in TranscriptManager::between(above_family, family) {
                items.push((above_index, None, vec![spacer.row()]));
            }
        }
        items.push((index, Some(family), entry.rows(ctx)));
        above = Some((index, family));
    }
    if let Some((last_index, last_family)) = above {
        for spacer in TranscriptManager::trailing(last_family) {
            items.push((last_index, None, vec![spacer.row()]));
        }
    }
    items
}

/// Every block starts where the block before it ended, and the last one ends on
/// the frame's height.
fn assert_rects_are_contiguous(plan: &FramePlan) {
    let mut row = 0;
    for item in &plan.items {
        assert_eq!(item.rect.row, row, "block rows are contiguous");
        assert_eq!(
            item.rect.rows,
            item.rows.len(),
            "a rect is exactly the rows it carries"
        );
        row += item.rows.len();
    }
    assert_eq!(plan.total_rows, row, "the frame totals its blocks");
}

/// The spacers the parity fixture's pairs owe: user→rail 1, rail→card 1, card→tool
/// 1, tool→assistant 1, assistant→user 1, and no row after the last entry — the
/// user turn's own margin closes the frame.
fn spacers_owed() -> usize {
    5
}

/// The parity fixture: user prose, a thinking rail, a banded tool, a bare tool,
/// an assistant reply, and a closing user turn.
fn parity_manager() -> TranscriptManager {
    let mut manager = TranscriptManager::default();
    for entry in [
        message(MessageRole::User, "a prompt"),
        reasoning("a rail"),
        tool("a.rs", Some(code_display())),
        tool("b.rs", None),
        message(MessageRole::Assistant, "a reply"),
        message(MessageRole::User, "a second prompt"),
    ] {
        manager.append(entry);
    }
    manager
}

fn message(role: MessageRole, markdown: &str) -> TranscriptEntry {
    TranscriptEntry::Message(MessageEntry {
        role,
        markdown: markdown.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    })
}

fn reasoning(thinking: &str) -> TranscriptEntry {
    TranscriptEntry::Reasoning(ReasoningEntry {
        status: ItemStatus::Done,
        thinking: Some(thinking.to_string()),
        redacted: false,
        elapsed_millis: Some(1_240),
    })
}

fn tool(path: &str, preview: Option<Display>) -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName("read".to_string()),
            agnt_kernel::ToolSource::Unknown,
            format!(r#"{{"path":"{path}"}}"#),
        ),
        preview,
        result: None,
        status: ItemStatus::Done,
        elapsed_millis: None,
        requested_seconds: None,
    })
}

fn code_display() -> Display {
    Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Code {
                language: "rust".to_string(),
            },
            content: "fn a() {}".to_string(),
            stats: None,
        }],
    }
}

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;
