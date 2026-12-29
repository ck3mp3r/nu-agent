//! The entry families' goldens: each type draws its own rows.
//!
//! One sub-file per family; the fixtures and the paint helper live here, so every
//! golden renders the same way. The suites pin what the family OWNS — its rail,
//! its wrap, its surface, its footer and its measure — because that ownership is
//! the point: the backend dispatches and adds nothing.

// region:    --- Modules

#[path = "families.rs"]
mod families;

#[path = "message.rs"]
mod message;

#[path = "tool.rs"]
mod tool;

// endregion: --- Modules

use agnt_kernel::{ToolCall, ToolSource};
use agnt_render::catalog::LaneKind;
use agnt_render::transcript::entry::{
    BannerEntry, MessageEntry, NoticeEntry, ReasoningEntry, TaskEntry, ToolEntry, TranscriptEntry,
};
use agnt_render::transcript::ir::{
    ContentKind, Display, DisplaySection, MessageRole, NoticeKind, ToolName,
};
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{LayoutPlanner, Theme, ThemeName};

use crate::renderer::backend::TtyBackend;

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The width every family golden renders at: the gallery's, so a row here reads
/// beside the cross-backend golden's.
pub(super) const WIDTH: usize = 40;

/// One stamp every footer fixture shares (2025-12-04T22:13:20Z).
pub(super) const STAMP: i64 = 1_765_000_000_000;

// region:    --- Paint

/// One entry's rows at `width`, with colours off.
pub(super) fn rows(entry: &TranscriptEntry, width: usize) -> Vec<String> {
    rows_themed(entry, width, false, &Theme::default())
}

/// One entry's rows at `width`, painted with `theme` and colours on.
pub(super) fn styled_rows(entry: &TranscriptEntry, width: usize, theme: &Theme) -> Vec<String> {
    rows_themed(entry, width, true, theme)
}

/// One entry's rows, the rows the plan would carry for it: the count and the
/// paint read one stream, so the frame plan cannot drift.
pub(super) fn rows_themed(
    entry: &TranscriptEntry,
    width: usize,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    use agnt_render::TranscriptBackend;

    let mut backend = TtyBackend::new(use_color);
    backend.paint_item(&item(entry, width), theme);
    backend.into_rows()
}

/// One planned block for `entry`, at `width`.
pub(super) fn item(entry: &TranscriptEntry, width: usize) -> agnt_render::PlannedItem {
    use agnt_render::transcript::render::{FamilyRender, RowContext};

    let rows = entry.rows(&RowContext::new(width, false, 0));
    agnt_render::PlannedItem {
        index: 0,
        entry: Some(agnt_render::planner::EntryFamily::of(entry)),
        rect: agnt_render::RowRect::new(0, width, rows.len()),
        rows,
    }
}

/// One entry's block as the drawer writes it, with `expanded` rails.
pub(super) fn paint(
    entry: &TranscriptEntry,
    width: usize,
    expanded: bool,
    now_millis: u128,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    use agnt_render::TranscriptBackend;
    use agnt_render::transcript::render::{FamilyRender, RowContext};

    let rows = entry.rows(&RowContext::new(width, expanded, now_millis));
    let block = agnt_render::PlannedItem {
        index: 0,
        entry: Some(agnt_render::planner::EntryFamily::of(entry)),
        rect: agnt_render::RowRect::new(0, width, rows.len()),
        rows,
    };
    let mut backend = TtyBackend::new(use_color);
    backend.paint_item(&block, theme);
    backend.into_rows()
}

/// The theme the ink goldens read their slots from: the resolved default.
pub(super) fn mocha() -> Theme {
    Theme::from(&ThemeName::CatppuccinMocha.resolve())
}

/// The wrap budget a prose row of `lane` gets at `width`: the pane width less the
/// lane's head and the right margin. A prose lane draws no status indicator, so
/// its rows keep the columns an indicator would spend.
pub(super) fn prose_budget(lane: LaneKind, width: usize) -> usize {
    agnt_render::catalog::content_wrap_width(width, false, lane.prefix_width())
}

/// One entry's rows in the frame it opens at `width`, with colours off: the
/// entry's own rows and the trailing gap the frame closes on.
pub(super) fn framed_rows(entry: &TranscriptEntry, width: usize) -> Vec<String> {
    framed_themed(entry, width, false, &Theme::default())
}

/// One entry's rows in the frame it opens at `width`, painted with `theme` and
/// colours on: the same frame, so a blank row carries its cells.
pub(super) fn framed_styled_rows(
    entry: &TranscriptEntry,
    width: usize,
    theme: &Theme,
) -> Vec<String> {
    framed_themed(entry, width, true, theme)
}

/// One entry's frame at `width`: what the planner plans for a frame whose only
/// entry is this one, and the trailing gap the frame closes on.
fn framed_themed(
    entry: &TranscriptEntry,
    width: usize,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    let mut manager = agnt_render::transcript::manager::TranscriptManager::default();
    manager.append(entry.clone());
    let plan = LayoutPlanner::plan(
        &manager,
        &agnt_render::transcript::render::RowContext::new(width, false, 0),
    );
    let mut backend = TtyBackend::new(use_color);
    plan.paint(&mut backend, theme);
    backend.into_rows()
}

/// Every background run a row carries, as `48;2;R;G;B`.
pub(super) fn bg_runs(row: &str) -> Vec<String> {
    let mut runs = Vec::new();
    let mut rest = row;
    while let Some(start) = rest.find("48;2;") {
        let run = &rest[start..];
        let end = run.find('m').unwrap_or(run.len());
        runs.push(run[..end].to_string());
        rest = &run[end..];
    }
    runs
}

// endregion:    --- Paint

// region:    --- Fixtures

pub(super) fn message(role: MessageRole, markdown: &str) -> TranscriptEntry {
    TranscriptEntry::Message(MessageEntry {
        role,
        markdown: markdown.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    })
}

pub(super) fn stamped(
    role: MessageRole,
    markdown: &str,
    timestamp_millis: Option<i64>,
    model: Option<&str>,
    agent: Option<&str>,
) -> TranscriptEntry {
    TranscriptEntry::Message(MessageEntry {
        role,
        markdown: markdown.to_string(),
        timestamp_millis,
        model: model.map(str::to_string),
        agent: agent.map(str::to_string),
    })
}

pub(super) fn tool(name: &str, arguments: &str, display: Option<Display>) -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(ToolName(name.to_string()), ToolSource::Unknown, arguments),
        preview: display,
        result: None,
        status: ItemStatus::Done,
        elapsed_millis: None,
        requested_seconds: None,
    })
}

pub(super) fn task(summary: &str, status: ItemStatus) -> TranscriptEntry {
    TranscriptEntry::Task(TaskEntry {
        name: "Compaction".to_string(),
        summary: summary.to_string(),
        status,
    })
}

pub(super) fn notice(text: &str) -> TranscriptEntry {
    TranscriptEntry::Notice(NoticeEntry {
        kind: NoticeKind::System,
        text: text.to_string(),
    })
}

pub(super) fn banner(text: &str) -> TranscriptEntry {
    TranscriptEntry::Banner(BannerEntry {
        text: text.to_string(),
    })
}

pub(super) fn reasoning(thinking: Option<&str>, elapsed_millis: Option<u64>) -> TranscriptEntry {
    TranscriptEntry::Reasoning(ReasoningEntry {
        status: ItemStatus::Done,
        thinking: thinking.map(str::to_string),
        redacted: false,
        elapsed_millis,
    })
}

pub(super) fn display_of(kind: ContentKind, content: &str) -> Display {
    Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind,
            content: content.to_string(),
            stats: None,
        }],
    }
}

pub(super) fn plain_display(content: &str) -> Display {
    display_of(ContentKind::Plain, content)
}

pub(super) fn code_display(content: &str) -> Display {
    display_of(
        ContentKind::Code {
            language: "nu".to_string(),
        },
        content,
    )
}

// endregion:    --- Fixtures
