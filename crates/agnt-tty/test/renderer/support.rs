//! Test support for the `TtyBackend` suite: the capture accessors and the entry
//! builders, themed render helpers, and diff-band oracles its groups share.
//!
//! The backend's painted rows are test-only surface, so the accessors live here,
//! not in `src`. This module is declared from `src/renderer/backend.rs`, which
//! makes it a descendant of the module that owns the private `lines` field.

use agnt_render::transcript::entry::{
    MessageEntry, NoticeEntry, TaskEntry, ToolEntry, TranscriptEntry,
};
use agnt_render::transcript::ir::{
    ContentKind, Display, DisplaySection, MessageRole, NoticeKind, ToolName,
};
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{Color, PlainBackend, Theme};
use agnt_runtime::protocol::events::ToolCall;

use crate::renderer::backend::TtyBackend;

impl TtyBackend {
    /// Rows written so far.
    pub(crate) fn output(&self) -> &[String] {
        &self.lines
    }
}

/// Every background run a row carries, as `48;2;R;G;B`.
pub(crate) fn bg_runs(row: &str) -> Vec<String> {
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

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

/// The plain baseline a lane's content is measured against: the same entry at the
/// same width, wrapped at the budgets each of its row classes gets.
pub(crate) fn plain_rows(entry: &TranscriptEntry, width: usize) -> Vec<String> {
    use agnt_render::TranscriptBackend;

    let mut backend = PlainBackend::default();
    backend.paint_item(&item(entry, width, false, 0), &Theme::default());
    backend.output().to_vec()
}

/// One planned block for `entry`: the rows the family shapes under `expanded`,
/// on a rect that starts at row 0.
pub(crate) fn item(
    entry: &TranscriptEntry,
    width: usize,
    expanded: bool,
    now_millis: u128,
) -> agnt_render::PlannedItem {
    use agnt_render::planner::{EntryFamily, PlannedItem};
    use agnt_render::transcript::render::{FamilyRender, RowContext};

    let rows = entry.rows(&RowContext::new(width, expanded, now_millis));
    PlannedItem {
        index: 0,
        entry: Some(EntryFamily::of(entry)),
        rect: agnt_render::RowRect::new(0, width, rows.len()),
        rows,
    }
}

/// The rows a tool entry draws for its call — the name rail and, where it
/// splits, the arrowed payload under it. Every other family draws one call row.
pub(crate) fn call_row_count(entry: &TranscriptEntry) -> usize {
    match entry {
        TranscriptEntry::Tool(tool) => tool.call_rows().len(),
        _ => 1,
    }
}

/// `entry`'s block as the drawer writes it.
pub(crate) fn paint(
    entry: &TranscriptEntry,
    width: usize,
    expanded: bool,
    now_millis: u128,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    use agnt_render::TranscriptBackend;

    let mut backend = TtyBackend::new(use_color);
    backend.paint_item(&item(entry, width, expanded, now_millis), theme);
    backend.into_rows()
}

/// One diff: a file header, a hunk header, and the three body rows — context,
/// removed, added.
pub(crate) const DIFF_BODY: &str = "\
--- a/sample
+++ b/sample
@@ -1,2 +1,2 @@
 context one
-removed line
+added line";

pub(crate) fn render(entry: &TranscriptEntry, width: usize, use_color: bool) -> Vec<String> {
    render_themed(entry, width, use_color, &Theme::default())
}

pub(crate) fn render_themed(
    entry: &TranscriptEntry,
    width: usize,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    paint(entry, width, false, 0, use_color, theme)
}

/// The background SGR run a color paints.
pub(crate) fn band_of(color: Color) -> String {
    format!("48;2;{};{};{}", color.r, color.g, color.b)
}

/// The escape a muted span opens under `band`: its foreground color before the
/// band. The span carries no dim attribute: a text role does not dim, and only the
/// lane's marker — a span of its own — does.
pub(crate) fn gutter_escape(theme: &Theme, band: &str) -> String {
    format!(
        "\x1b[38;2;{};{};{};{band}m",
        theme.muted.r, theme.muted.g, theme.muted.b
    )
}

pub(crate) fn diff_tool_entry(content: &str) -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName("edit".to_string()),
            agnt_runtime::tools::handler::ToolSource::Unknown,
            r#"{"path":"sample"}"#,
        ),
        preview: None,
        result: Some(Display {
            title: None,
            sections: vec![DisplaySection {
                label: None,
                kind: ContentKind::Diff {
                    language: "diff".to_string(),
                    path: "sample".to_string(),
                },
                content: content.to_string(),
                stats: None,
            }],
        }),
        status: ItemStatus::Done,
        elapsed_millis: None,
        requested_seconds: None,
    })
}

pub(crate) fn render_at(entry: &TranscriptEntry, now_millis: u128) -> Vec<String> {
    paint(entry, 40, false, now_millis, false, &Theme::default())
}

pub(crate) fn message_entry(role: MessageRole, markdown: &str) -> TranscriptEntry {
    TranscriptEntry::Message(MessageEntry {
        role,
        markdown: markdown.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    })
}

pub(crate) fn tool_entry(name: &str, arguments: &str, preview: Option<Display>) -> TranscriptEntry {
    tool_entry_with_status(ItemStatus::Done, name, arguments, preview)
}

pub(crate) fn tool_entry_with_status(
    status: ItemStatus,
    name: &str,
    arguments: &str,
    preview: Option<Display>,
) -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName(name.to_string()),
            agnt_runtime::tools::handler::ToolSource::Unknown,
            arguments,
        ),
        preview,
        result: None,
        status,
        elapsed_millis: None,
        requested_seconds: None,
    })
}

pub(crate) fn task_entry(summary: &str, status: ItemStatus) -> TranscriptEntry {
    TranscriptEntry::Task(TaskEntry {
        name: "Compaction".to_string(),
        summary: summary.to_string(),
        status,
    })
}

pub(crate) fn notice_entry(kind: NoticeKind, text: &str) -> TranscriptEntry {
    TranscriptEntry::Notice(NoticeEntry {
        kind,
        text: text.to_string(),
    })
}

pub(crate) fn plain_display(content: &str) -> Display {
    Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Plain,
            content: content.to_string(),
            stats: None,
        }],
    }
}
