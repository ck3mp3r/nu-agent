//! The drive mode: the tuiless surfaces are record-driven, and this file pins
//! what that decision rests on — every row they draw is the shared projection
//! the entry model draws, so a records-to-entries fold would add no row the
//! record path does not already produce.
//!
//! Each fixture takes one record through `StderrUiRenderer` and the equivalent
//! entry through `TtyBackend`, and compares the rows those two paths make. The
//! comparison is the argument: while it holds, the second state source buys
//! nothing on an append-only line printer.
//!
//! The two paths are not byte-identical everywhere, and that is the decision's
//! stated cost rather than a defect: within one tool block the record path
//! paints the display before the call row and echoes the result text at the
//! default verbosity, while the entry model paints the row first and never
//! echoes. Those divergences are a whole-block framing difference, not a
//! per-row vocabulary difference, and only the rows are compared here.

use agnt_kernel::bus::NarrationEvent;
use agnt_kernel::{
    InferenceId, InferenceRecord, SessionRecord, ToolCall, ToolOutcome, ToolRecord, Usage,
};
use agnt_render::transcript::entry::{MessageEntry, ReasoningEntry, ToolEntry, TranscriptEntry};
use agnt_render::transcript::ir::MessageRole;
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{Theme, ThemeName};

use crate::policy::{ContentTier, UiPolicy};
use crate::renderer::backend::{TtyBackend, assistant_head};
use crate::renderer::{RenderInput, StderrUiRenderer, UiRenderer};

/// The width every fixture renders at: wider than any fixture row, so neither
/// path wraps and the comparison is about vocabulary, not layout.
const WIDTH: usize = 200;

// ---------------------------------------------------------------------------
// Tool calls
// ---------------------------------------------------------------------------

/// WHEN a call settles, THEN the record path's call rows are the entry model's
/// rows for the same call: same prefix, same glyph, same name and payload rows.
#[test]
fn tool_row_matches_the_entry_model() -> Result<()> {
    // -- Setup & Fixtures
    let call = read_call();
    let rows = record_rows(&[Step::Record(Box::new(tool_completed(&call, "fn a() {}")))])?;
    let entry = TranscriptEntry::Tool(ToolEntry {
        call,
        preview: None,
        result: None,
        status: ItemStatus::Done,
        elapsed_millis: Some(3),
        requested_seconds: None,
    });

    // -- Exec
    let entry_rows = entry_rows(&entry);

    // -- Check
    let row = rows.first().ok_or("the record draws a call row")?;
    assert_eq!(Some(row.as_str()), entry_rows.first().map(String::as_str));
    assert_eq!(row, "  ⚙ ✓ read · ⏱ 3ms");
    assert_eq!(rows.get(1).map(String::as_str), Some("    → a.rs"));
    Ok(())
}

// ---------------------------------------------------------------------------
// The thinking rail
// ---------------------------------------------------------------------------

/// WHEN a call's reasoning settles, THEN the record path's rail row is the entry
/// model's one-liner for the same reasoning entry.
#[test]
fn reasoning_row_matches_the_entry_model() -> Result<()> {
    // -- Setup & Fixtures
    let thinking = "weighing the options";
    let rows = record_rows(&[Step::Record(Box::new(reasoning_settled(
        thinking,
        Some(1_200),
    )))])?;
    let entry = TranscriptEntry::Reasoning(ReasoningEntry {
        status: ItemStatus::Done,
        thinking: Some(thinking.to_string()),
        redacted: false,
        elapsed_millis: Some(1_200),
    });

    // -- Exec
    let entry_rows = entry_rows(&entry);

    // -- Check
    let row = rows.first().ok_or("the record draws a rail row")?;
    assert_eq!(Some(row.as_str()), entry_rows.first().map(String::as_str));
    assert_eq!(row, "  ✻ ✓ Thinking · ⏱ 1.2s");
    Ok(())
}

// ---------------------------------------------------------------------------
// Assistant prose
// ---------------------------------------------------------------------------

/// WHEN a call's answer settles, THEN the record path's rows are the entry
/// model's rows for the same assistant message, row for row, under the family
/// attribution the drawer owns: the entry model spells the assistant family by
/// carrying no prefix, and the standing log names it.
#[test]
fn assistant_rows_match_the_entry_model() -> Result<()> {
    // -- Setup & Fixtures: the streamed text rides the narration lane, exactly
    // as the drain task feeds it.
    let markdown = "# Title\n\nsome **bold** text\n";
    let rows = record_rows(&[
        Step::Record(Box::new(inference_started())),
        Step::Narration(NarrationEvent::InferenceChunk {
            inference: InferenceId::mint(),
            delta: markdown.to_string(),
            aggregated: markdown.to_string(),
        }),
        Step::Record(Box::new(inference_completed())),
    ])?;
    let entry = TranscriptEntry::Message(MessageEntry {
        role: MessageRole::Assistant,
        markdown: markdown.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    });

    // -- Exec
    let entry_rows = entry_rows(&entry);

    // -- Check: every projection row is the entry model's, and the lane's head
    // rides the block's first row alone.
    let body: Vec<String> = entry_rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let head = if index == 0 {
                assistant_head()
            } else {
                "  ".to_string()
            };
            row.strip_prefix(head.as_str()).unwrap_or(row).to_string()
        })
        .collect();
    let attributed = rows.first().ok_or("the block's first row")?;
    let projection = attributed.strip_prefix(assistant_head().as_str());
    assert_eq!(
        projection,
        body.first().map(String::as_str),
        "the block opens on the projection's first row, attributed: {rows:?}"
    );
    assert_eq!(
        rows.get(1..),
        body.get(1..).map(<[String]>::as_ref),
        "the rest of the block is the entry model's rows: {rows:?}"
    );
    assert_eq!(projection, Some("Title"));
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// One datum the drain hands the renderer: a record from the stream lane, or a
/// narration event from the tail lane. The record path takes both, which is one
/// of the reasons it, and not a record-to-entry fold, drives the live log.
enum Step {
    Record(Box<SessionRecord>),
    Narration(NarrationEvent),
}

/// The rows one datum sequence draws through the record-driven renderer, with
/// color off so the comparison is about text.
fn record_rows(steps: &[Step]) -> Result<Vec<String>> {
    let mut bytes = Vec::new();
    {
        let mut renderer = StderrUiRenderer::new(
            &mut bytes,
            UiPolicy {
                quiet: false,
                verbosity: crate::policy::Verbosity::Normal,
                tier: ContentTier::Bodies,
            },
            false,
            theme(),
        );
        for step in steps {
            match step {
                Step::Record(record) => renderer.draw(RenderInput::Record(record)),
                Step::Narration(event) => renderer.draw(RenderInput::Narration(event)),
            }
        }
        renderer.flush();
    }
    let text = String::from_utf8(bytes)?;
    let rows: Vec<String> = text.lines().map(str::to_string).collect();
    Ok(rows)
}

/// The rows the entry model draws for one entry, at the same width and with
/// color off.
fn entry_rows(entry: &TranscriptEntry) -> Vec<String> {
    use agnt_render::TranscriptBackend;

    let mut backend = TtyBackend::new(false);
    backend.paint_item(
        &crate::renderer::backend::support::item(entry, WIDTH, false, 0),
        &theme(),
    );
    backend.into_rows()
}

fn theme() -> Theme {
    Theme::from(&ThemeName::CatppuccinMocha.resolve())
}

fn read_call() -> ToolCall {
    ToolCall::new(
        "read",
        agnt_runtime::tools::handler::ToolSource::Builtin,
        r#"{"path":"a.rs"}"#,
    )
}

fn tool_completed(call: &ToolCall, text: &str) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Completed {
        call: call.clone(),
        outcome: ToolOutcome::Success {
            text: text.to_string(),
        },
        elapsed_millis: Some(3),
    })
}

fn reasoning_settled(thinking: &str, elapsed_millis: Option<u64>) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::ReasoningSettled {
        inference: InferenceId::mint(),
        thinking: Some(thinking.to_string()),
        redacted: false,
        elapsed_millis,
    })
}

fn inference_started() -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Started {
        inference: InferenceId::mint(),
    })
}

fn inference_completed() -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Completed {
        usage: Usage {
            input_tokens: 0,
            output_tokens: 0,
            total_tokens: None,
            reasoning_tokens: None,
            cost: None,
            cost_complete: true,
        },
    })
}
