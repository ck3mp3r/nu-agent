//! The transcript view: what one turn's records paint, and that the paint is
//! the plain backend's content for the same entries.

use crate::TtyBackend;
use crate::renderer::{RenderInput, UiRenderer};
use crate::transcript_view::{DEFAULT_WIDTH, TranscriptView};
use agnt_kernel::{CompactionSource, SummaryStage};
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::ir::MessageRole;
use agnt_render::{LayoutPlanner, PlainBackend, RenderBackend, Theme};

use super::support::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// One turn's records: a prompt, a rail, a settled read, an edit with its diff,
/// a compaction that replaced a streamed block, and a system notice.
fn turn_records() -> Vec<agnt_kernel::SessionRecord> {
    let call_of_rail = inference();
    let read = read_call();
    let edit = edit_call();
    let diff = "--- a/src/render.rs\n+++ b/src/render.rs\n@@ -1 +1 @@\n-old\n+new\n";
    vec![
        session_started(),
        prompt("what changed in the render loop?"),
        reasoning_chunk(call_of_rail, "weighing the seams"),
        reasoning_settled(call_of_rail, Some("the seams settled"), false, Some(1_200)),
        tool_started(&read),
        tool_completed(&read, succeeded("file contents"), Some(12)),
        tool_started(&edit),
        tool_completed(&edit, succeeded(diff), Some(40)),
        compaction_started(CompactionSource::Auto),
        summary_chunk(CompactionSource::Auto, SummaryStage::History, "a sweep"),
        compaction_completed(Some(CompactionSource::Auto), "the swept context"),
        notice(agnt_kernel::NoticeKind::System, "the session is recorded"),
        turn_completed(),
    ]
}

/// The frame one turn's records paint at `width`.
fn paint(
    records: &[agnt_kernel::SessionRecord],
    width: usize,
    is_terminal: bool,
) -> Result<String> {
    let mut bytes = Vec::new();
    {
        let mut view =
            TranscriptView::new(&mut bytes, width, is_terminal, policy(), Theme::default());
        for record in records {
            view.draw(RenderInput::Record(record));
        }
        view.flush();
    }
    Ok(String::from_utf8(bytes)?)
}

// endregion: --- Fixtures

// region:    --- Paint

/// WHEN a turn paints, THEN the frame carries the transcript: the prompt row,
/// the rail, each call's line, the derived result, and the assistant prose.
#[test]
fn test_transcript_view_paint_carries_the_transcript() -> Result<()> {
    // -- Setup & Fixtures
    let records = turn_records();

    // -- Exec
    let frame = paint(&records, DEFAULT_WIDTH, false)?;

    // -- Check
    for expected in [
        "[user] what changed in the render loop?",
        "Thinking · 1.2s",
        "[tool] ✓ read → src/plan.rs",
        "[tool] ✓ edit → src/render.rs",
        "files=1 +1 -1",
        "[compaction] ✓ Compaction · auto",
        "the swept context",
        "[system] the session is recorded",
    ] {
        assert!(
            frame.contains(expected),
            "the frame must carry {expected:?}:\n{frame}"
        );
    }
    Ok(())
}

/// WHEN thinking settles, THEN the rail draws the one-liner only: the reasoning
/// text never reaches a row.
#[test]
fn test_transcript_view_paint_draws_the_rail_alone() -> Result<()> {
    // -- Setup & Fixtures
    let records = turn_records();

    // -- Exec
    let frame = paint(&records, DEFAULT_WIDTH, false)?;

    // -- Check
    assert!(
        !frame.contains("the seams settled"),
        "no reasoning text: {frame}"
    );
    assert!(
        !frame.contains("weighing the seams"),
        "no streamed reasoning: {frame}"
    );
    Ok(())
}

/// WHEN the run has no terminal, THEN the frame carries the content alone: no
/// escape sequence and no live row.
#[test]
fn test_transcript_view_paint_without_a_terminal_is_plain() -> Result<()> {
    // -- Setup & Fixtures
    let records = turn_records();

    // -- Exec
    let piped = paint(&records, DEFAULT_WIDTH, false)?;

    // -- Check
    assert!(
        !piped.contains('\x1b'),
        "a piped run writes no escape: {piped:?}"
    );
    assert!(
        piped.contains("what changed in the render loop?"),
        "the degraded frame keeps the transcript: {piped}"
    );
    Ok(())
}

// endregion:    --- Paint

// region:    --- Parity

/// WHEN the same entries render through the view and the plain backend, THEN
/// their content matches row for row: the view adds decoration, never content.
#[test]
fn test_transcript_view_rows_match_the_plain_baseline() -> Result<()> {
    // -- Setup & Fixtures
    let records = turn_records();
    let width = DEFAULT_WIDTH;

    // -- Exec
    let (rows, entries) = view_rows(&records, width)?;
    let plan = LayoutPlanner::plan(&entries, width, &TtyBackend::new(false));
    let mut stripped = rows.clone();
    for planned in &plan.entries {
        let entry = entries.get(planned.index).ok_or("planned index in range")?;
        let row = stripped
            .get_mut(planned.rect.row)
            .ok_or("the entry's first row")?;
        *row = strip_decoration(entry, row.clone())?;
    }
    let baseline = plain_rows(&entries, &plan);

    // -- Check
    assert_eq!(
        stripped, baseline,
        "the view's content is the plain backend's rows"
    );
    Ok(())
}

// endregion: --- Parity

// region:    --- Test Support

/// The view's painted rows and the entries they were painted from.
fn view_rows(
    records: &[agnt_kernel::SessionRecord],
    width: usize,
) -> Result<(Vec<String>, Vec<TranscriptEntry>)> {
    let mut view = TranscriptView::new(Vec::new(), width, false, policy(), Theme::default());
    let mut fold = crate::transcript_view::TranscriptFold::default();
    for record in records {
        view.draw(RenderInput::Record(record));
        fold.fold(record);
    }
    Ok((view.rows(), fold.entries().to_vec()))
}

/// The entries' rows through the plain backend, over the plan the view used.
fn plain_rows(entries: &[TranscriptEntry], plan: &agnt_render::FramePlan) -> Vec<String> {
    let mut backend = PlainBackend::default();
    for planned in &plan.entries {
        let Some(entry) = entries.get(planned.index) else {
            continue;
        };
        backend.render(entry, planned.rect, &Theme::default());
    }
    backend.output().to_vec()
}

/// Drop the entry's own decoration from its first content row: the family prefix
/// and the status indicator. What remains is content.
fn strip_decoration(entry: &TranscriptEntry, row: String) -> Result<String> {
    let content = match entry {
        TranscriptEntry::Message(message) => match message.role {
            MessageRole::User => strip_prefix(&row, "[user] ")?,
            MessageRole::Assistant => row.clone(),
        },
        TranscriptEntry::Tool(tool) => {
            let line = strip_prefix(&row, "[tool] ")?;
            strip_prefix(&line, &format!("{} ", tool.status.indicator_char(0)))?
        }
        TranscriptEntry::Task(task) => {
            let line = strip_prefix(&row, "[compaction] ")?;
            strip_prefix(&line, &format!("{} ", task.status.indicator_char(0)))?
        }
        TranscriptEntry::Notice(_) => strip_prefix(&row, "[system] ")?,
        TranscriptEntry::Reasoning(_) | TranscriptEntry::Banner(_) => row.clone(),
    };
    Ok(content)
}

fn strip_prefix(row: &str, prefix: &str) -> Result<String> {
    row.strip_prefix(prefix)
        .map(str::to_string)
        .ok_or_else(|| format!("row {row:?} must start with {prefix:?}").into())
}

// endregion: --- Test Support
