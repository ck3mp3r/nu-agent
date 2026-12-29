//! The planner's own geometry: the frame's blocks, their rects, and the frame's
//! height.
//!
//! The pair rules are the manager's, and their table is pinned in `test/manager.rs`.
//! What the planner owns is placing them: one block per entry, one per spacer,
//! contiguous rects, and a total that is the sum of the rows it carries.

use crate::plain::PlainBackend;
use crate::planner::{EntryFamily, LayoutPlanner};
use crate::theme::Theme;
use crate::transcript::entry::{
    BannerEntry, MessageEntry, NoticeEntry, ReasoningEntry, TaskEntry, ToolEntry, TranscriptEntry,
};
use crate::transcript::ir::{
    ContentKind, Display, DisplaySection, MessageRole, NoticeKind, ToolName,
};
use crate::transcript::manager::TranscriptManager;
use crate::transcript::render::RowContext;
use crate::transcript::renderer::ItemStatus;
use agnt_kernel::ToolCall;

// ---------------------------------------------------------------------------
// Family classification
// ---------------------------------------------------------------------------

/// Every entry variant classifies to the family the gap rules consume, and a tool
/// splits on the display's own band signal.
#[test]
fn test_planner_entry_family_classification_table() {
    // -- Setup & Fixtures
    let entry_cases = [
        (user_entry("hi"), EntryFamily::User),
        (assistant_entry("hi"), EntryFamily::Assistant),
        (tool_entry("a.rs", None), EntryFamily::Tool),
        (
            tool_entry("b.rs", Some(code_display())),
            EntryFamily::ToolCard,
        ),
        (tool_entry("c.rs", Some(plain_display())), EntryFamily::Tool),
        (
            TranscriptEntry::Task(TaskEntry {
                name: "Compaction".to_string(),
                summary: "auto".to_string(),
                status: ItemStatus::InProgress,
            }),
            EntryFamily::Task,
        ),
        (reasoning_entry("a thought"), EntryFamily::Reasoning),
        (
            TranscriptEntry::Notice(NoticeEntry {
                kind: NoticeKind::System,
                text: "note".to_string(),
            }),
            EntryFamily::Notice,
        ),
        (
            TranscriptEntry::Banner(BannerEntry {
                text: "banner".to_string(),
            }),
            EntryFamily::Banner,
        ),
    ];

    // -- Exec & Check
    for (entry, expected) in entry_cases {
        assert_eq!(EntryFamily::of(&entry), expected, "{entry:?}");
    }
}

// ---------------------------------------------------------------------------
// The frame's blocks
// ---------------------------------------------------------------------------

/// WHEN the plan runs over a manager holding the fixture entries, THEN every entry
/// SHALL own exactly one block, every pair SHALL owe one boundary block per spacer
/// the manager's rule emitted, and the blocks SHALL sit on contiguous rects that
/// add up to the frame's height.
#[test]
fn test_planner_plan_places_one_block_per_entry_and_per_spacer() -> Result<()> {
    // -- Setup & Fixtures
    let width = 40;
    let ctx = RowContext::new(width, false, 0);
    let manager = fixture_manager();
    let entries: Vec<TranscriptEntry> = manager.entries().cloned().collect();

    // -- Exec
    let plan = LayoutPlanner::plan(&manager, &ctx);

    // -- Check: one entry block per entry, on contiguous rects.
    let mut row = 0;
    for (index, entry) in entries.iter().enumerate() {
        let block = plan.entry(index).ok_or("every entry is planned")?;
        assert_eq!(
            block.entry,
            Some(EntryFamily::of(entry)),
            "the block names its entry's family"
        );
        assert_eq!(
            block.rect.row, row,
            "entry {index} starts where the last block ended"
        );
        assert_eq!(block.rect.width, width);
        assert_eq!(
            block.rect.rows,
            block.rows.len(),
            "a rect is exactly the rows it carries"
        );
        row = block.rect.end();
        // The blocks between this entry and the next are the rules' spacers.
        let next = plan
            .items
            .iter()
            .skip_while(|item| item.index != index || item.entry.is_none())
            .skip(1)
            .take_while(|item| item.entry.is_none());
        for spacer in next {
            assert_eq!(spacer.rect.row, row, "a boundary block follows its entry");
            assert_eq!(spacer.rows.len(), 1, "a spacer is one row");
            row = spacer.rect.end();
        }
    }
    assert_eq!(plan.total_rows, row, "the frame totals its blocks");
    Ok(())
}

/// WHEN the plan paints through the plain backend, THEN the output SHALL be
/// exactly the plan's height, and every boundary block's row SHALL stay blank.
#[test]
fn test_planner_plan_paints_to_the_planned_rows() -> Result<()> {
    // -- Setup & Fixtures
    let ctx = RowContext::new(40, false, 0);
    let manager = fixture_manager();
    let mut painting = PlainBackend::default();

    // -- Exec
    let plan = LayoutPlanner::plan(&manager, &ctx);
    plan.paint(&mut painting, &Theme::default());

    // -- Check
    assert_eq!(
        painting.line_count(),
        plan.total_rows,
        "the painted rows are the planned rows"
    );
    for item in plan.items.iter().filter(|item| item.entry.is_none()) {
        assert_eq!(
            painting.output().get(item.rect.row).map(String::as_str),
            Some(""),
            "boundary block at row {} stays blank",
            item.rect.row
        );
    }
    Ok(())
}

/// WHEN the entries are planned at memo counts instead, THEN the entry blocks SHALL
/// carry no rows and the boundary blocks SHALL carry theirs, at the same rects.
#[test]
fn test_planner_plan_heights_keeps_the_geometry_without_entry_rows() -> Result<()> {
    // -- Setup & Fixtures
    let ctx = RowContext::new(40, false, 0);
    let manager = fixture_manager();
    let entries: Vec<TranscriptEntry> = manager.entries().cloned().collect();
    let rows = LayoutPlanner::plan(&manager, &ctx);
    let heights: Vec<usize> = rows
        .items
        .iter()
        .filter(|item| item.entry.is_some())
        .map(|item| item.rect.rows)
        .collect();

    // -- Exec
    let plan = LayoutPlanner::plan_heights(&entries, 40, |index| {
        heights.get(index).copied().unwrap_or(0)
    });

    // -- Check
    assert_eq!(plan.total_rows, rows.total_rows, "the same frame height");
    let rects = |items: &[crate::planner::PlannedItem]| -> Vec<(usize, usize, usize)> {
        items
            .iter()
            .map(|item| (item.rect.row, item.rect.rows, item.index))
            .collect()
    };
    assert_eq!(
        rects(&plan.items),
        rects(&rows.items),
        "the geometry is the one walk's, whatever answered the counts"
    );
    for item in plan.items.iter().filter(|item| item.entry.is_some()) {
        assert!(
            item.rows.is_empty(),
            "a memo-answered entry block carries no rows: {item:?}"
        );
    }
    for item in plan.items.iter().filter(|item| item.entry.is_none()) {
        assert_eq!(
            item.rows.len(),
            1,
            "a boundary block carries its spacer row: {item:?}"
        );
    }
    Ok(())
}

/// Same items, same width, same plan — the planner is pure.
#[test]
fn test_planner_plan_is_pure() -> Result<()> {
    // -- Setup & Fixtures
    let ctx = RowContext::new(32, false, 0);
    let manager = fixture_manager();

    // -- Exec
    let first = LayoutPlanner::plan(&manager, &ctx);
    let second = LayoutPlanner::plan(&manager, &ctx);

    // -- Check
    assert_eq!(first, second);
    Ok(())
}

/// An empty item list plans to an empty frame.
#[test]
fn test_planner_plan_empty_entries() {
    // -- Setup & Fixtures
    let manager = TranscriptManager::default();

    // -- Exec
    let plan = LayoutPlanner::plan(&manager, &RowContext::new(40, false, 0));

    // -- Check
    assert!(plan.items.is_empty());
    assert_eq!(plan.total_rows, 0);
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The fixture frame: prose, a reply, a bare tool call, a banded one, and a notice.
fn fixture_manager() -> TranscriptManager {
    let mut manager = TranscriptManager::default();
    for entry in [
        user_entry("hi"),
        assistant_entry("reply"),
        tool_entry("a.rs", None),
        tool_entry("a2.rs", Some(code_display())),
        TranscriptEntry::Notice(NoticeEntry {
            kind: NoticeKind::System,
            text: "note".to_string(),
        }),
    ] {
        manager.append(entry);
    }
    manager
}

fn user_entry(markdown: &str) -> TranscriptEntry {
    TranscriptEntry::Message(MessageEntry {
        role: MessageRole::User,
        markdown: markdown.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    })
}

fn assistant_entry(markdown: &str) -> TranscriptEntry {
    TranscriptEntry::Message(MessageEntry {
        role: MessageRole::Assistant,
        markdown: markdown.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    })
}

fn tool_entry(path: &str, preview: Option<Display>) -> TranscriptEntry {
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

/// A settled thinking rail: the one-liner carries the call's elapsed measure.
fn reasoning_entry(thinking: &str) -> TranscriptEntry {
    TranscriptEntry::Reasoning(ReasoningEntry {
        status: ItemStatus::Done,
        thinking: Some(thinking.to_string()),
        redacted: false,
        elapsed_millis: Some(1_240),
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

/// A display of plain sections only: it reads as prose and paints no band.
fn plain_display() -> Display {
    Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Plain,
            content: "a line of prose".to_string(),
            stats: None,
        }],
    }
}
