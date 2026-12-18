//! The transcript view's row stream: what a surface that scrolls its rows takes
//! out of the fold as it folds.
//!
//! The invariant these pin is the one the tty loop relies on: every row is
//! answered once as finished, in fold order, and the open tail is the rows of the
//! entries the turn still owns — the same frame, split where it stops being final.

use crate::renderer::{RenderInput, UiRenderer};
use crate::transcript_view::{DEFAULT_WIDTH, StreamedRows, TranscriptView, live_rows};
use agnt_kernel::{CompactionSource, SessionRecord, SummaryStage};
use agnt_render::Theme;
use agnt_render::transcript::entry::TranscriptEntry;

use super::support::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// A view over a surface that paints nowhere, as the loop's turn folds.
fn view() -> TranscriptView<std::io::Sink> {
    TranscriptView::new(
        std::io::sink(),
        DEFAULT_WIDTH,
        false,
        policy(),
        Theme::default(),
    )
}

/// Fold `records` into `view`, answering the rows it hands over at each record.
fn stream_all(
    view: &mut TranscriptView<std::io::Sink>,
    records: &[SessionRecord],
) -> Vec<StreamedRows> {
    let mut answers = Vec::new();
    for record in records {
        view.draw(RenderInput::Record(record));
        answers.push(view.stream());
    }
    answers
}

/// Every finished row the answers carried, in the order they landed.
fn finished_rows(answers: &[StreamedRows]) -> Vec<String> {
    answers
        .iter()
        .flat_map(|answer| answer.finished.iter().cloned())
        .collect()
}

/// The prose each tail entry carries, in fold order.
///
/// The tail travels as the plan's blocks, so a test reads the entries it names:
/// a boundary block carries no entry, and what an entry draws is the drawer's own
/// answer.
fn tail_prose(answer: &StreamedRows) -> Vec<String> {
    answer
        .open
        .iter()
        .filter_map(|tail| match tail.entry.as_ref()? {
            TranscriptEntry::Message(message) => Some(message.markdown.clone()),
            _ => None,
        })
        .collect()
}

// endregion:    --- Fixtures

// region:    --- Stream

/// WHEN assistant prose streams, THEN the block's closed rows land as finished
/// rows and the row a later chunk can still extend stays open.
#[test]
fn test_transcript_view_stream_answers_closed_rows_of_a_streaming_block() -> Result<()> {
    // -- Setup & Fixtures
    let call = inference();
    let mut view = view();
    view.draw(RenderInput::Record(&prompt("what changed?")));
    view.draw(RenderInput::Record(&inference_started(call)));

    // -- Exec
    view.draw(RenderInput::Record(&inference_chunk(
        call,
        "the first line",
    )));
    let one_line = view.stream();
    view.draw(RenderInput::Record(&inference_chunk(
        call,
        "the first line\nthe second line",
    )));
    let two_lines = view.stream();

    // -- Check
    assert_eq!(
        one_line.finished.get(1).map(String::as_str),
        Some("╎ what changed?"),
        "the prompt's prose row sits under the block's own margin"
    );
    assert!(
        !one_line.finished.iter().any(|row| row == "the first line"),
        "a block of one row closes nothing: {:?}",
        one_line.finished
    );
    assert_eq!(tail_prose(&one_line), vec!["the first line".to_string()]);
    assert_eq!(
        two_lines.finished.last().map(String::as_str),
        Some("  the first line"),
        "the row the block closed lands as finished: {:?}",
        two_lines.finished
    );
    assert_eq!(
        tail_prose(&two_lines),
        vec!["the first line\nthe second line".to_string()]
    );
    let mut streamed = one_line.finished.clone();
    streamed.extend(two_lines.finished.iter().cloned());
    streamed.extend(view.pending_rows());
    assert_eq!(
        streamed,
        view.rows(),
        "the answers and the live half are the frame's own rows: a block straddling
         the frontier keeps the rows past it open"
    );
    Ok(())
}

/// WHEN a tool call opens, THEN none of its rows are final: its call line says
/// something else once the content under it lands.
#[test]
fn test_transcript_view_stream_keeps_a_pending_call_open_whole() -> Result<()> {
    // -- Setup & Fixtures
    let read = read_call();
    let mut view = view();
    view.draw(RenderInput::Record(&prompt("read the plan")));

    // -- Exec
    view.draw(RenderInput::Record(&tool_started(&read)));
    let pending = view.stream();

    // -- Check
    assert_eq!(
        pending.finished.get(1).map(String::as_str),
        Some("╎ read the plan"),
        "the prompt's prose row sits under the block's own margin"
    );
    assert!(
        !pending.finished.iter().any(|row| row.starts_with("  ⚙")),
        "the finished rows stop at the call the turn still owns: {:?}",
        pending.finished
    );
    assert_eq!(
        pending.open.len(),
        1,
        "the pending call entry is the tail: {:?}",
        pending.open
    );
    let tool = pending
        .open
        .iter()
        .filter_map(|block| block.entry.as_ref())
        .find_map(|entry| match entry {
            TranscriptEntry::Tool(tool) => Some(tool),
            _ => None,
        })
        .ok_or("the tail holds the call's own block")?;
    assert_eq!(
        tool.call.name.0.as_str(),
        "read",
        "the tail is the call the turn still owns"
    );
    Ok(())
}

/// WHEN the call ends, THEN its row lands as finished and the tail is empty.
#[test]
fn test_transcript_view_stream_answers_a_settled_call_as_finished() -> Result<()> {
    // -- Setup & Fixtures
    let read = read_call();
    let mut view = view();
    view.draw(RenderInput::Record(&prompt("read the plan")));
    view.draw(RenderInput::Record(&tool_started(&read)));
    view.stream();

    // -- Exec
    view.draw(RenderInput::Record(&tool_completed(
        &read,
        succeeded("file contents"),
        Some(12),
    )));
    let settled = view.stream();

    // -- Check
    assert!(
        settled.finished.iter().any(|row| row.contains("read")),
        "the call's row is finished: {:?}",
        settled.finished
    );
    assert!(
        settled.open.is_empty(),
        "nothing is still growing: {:?}",
        settled.open
    );
    Ok(())
}

/// WHEN a streamed compaction summary is replaced by its completion, THEN the
/// provisional rows never land as finished: a truncated entry takes no row back
/// off a surface that already printed it, so the summary stays in the live tail
/// until its completion replaces it.
#[test]
fn test_transcript_view_stream_never_answers_a_truncated_summary() -> Result<()> {
    // -- Setup & Fixtures
    let mut view = view();
    view.draw(RenderInput::Record(&prompt("sweep the history")));

    // -- Exec
    view.draw(RenderInput::Record(&compaction_started(
        CompactionSource::Auto,
    )));
    view.draw(RenderInput::Record(&summary_chunk(
        CompactionSource::Auto,
        SummaryStage::History,
        "a provisional sweep",
    )));
    let streaming = view.stream();
    view.draw(RenderInput::Record(&compaction_completed(
        Some(CompactionSource::Auto),
        "the swept context",
    )));
    let completed = view.stream();

    // -- Check
    assert!(
        !streaming
            .finished
            .iter()
            .any(|row| row.contains("a provisional sweep")),
        "the provisional summary is never finished: {:?}",
        streaming.finished
    );
    let mut settled = completed.finished;
    settled.extend(view.pending_rows());
    assert!(
        settled.iter().any(|row| row.contains("the swept context")),
        "the canonical summary lands: {settled:?}"
    );
    assert!(
        !settled
            .iter()
            .any(|row| row.contains("a provisional sweep")),
        "the provisional summary is gone: {settled:?}"
    );
    Ok(())
}

/// WHEN a whole turn streams, THEN the rows the answers carried are exactly the
/// frame's, each once, in fold order.
#[test]
fn test_transcript_view_stream_answers_every_row_once() -> Result<()> {
    // -- Setup & Fixtures
    let records = turn_records();
    let mut view = view();

    // -- Exec
    let answers = stream_all(&mut view, &records);

    // -- Check
    let mut streamed = finished_rows(&answers);
    streamed.extend(view.pending_rows());
    assert_eq!(
        streamed,
        view.rows(),
        "the streamed rows are the frame's rows, each answered once"
    );
    Ok(())
}

/// WHEN a streamed answer carries a table row by row, THEN no table row is
/// finished while the table is open: a table measures its columns from the whole
/// table, so a row answered early is a row the next chunk re-pads.
#[test]
fn test_transcript_view_stream_withholds_an_open_table() -> Result<()> {
    // -- Setup & Fixtures
    let call = inference();
    let mut view = view();
    view.draw(RenderInput::Record(&prompt("how big are the modules?")));
    view.draw(RenderInput::Record(&inference_started(call)));
    let prose = "the measures:\nthe modules:\n";
    let header = format!("{prose}\n| name | count |\n");
    let cells = ["name", "count", "alpha", "beta"];
    let open_chunks = [
        prose.to_string(),
        header.clone(),
        format!("{header}| --- | --- |\n"),
        format!("{header}| --- | --- |\n| alpha | 1 |\n"),
        format!("{header}| --- | --- |\n| alpha | 1 |\n| beta | 2 |\n"),
    ];
    let closed = format!("{}\nnothing else.\n", open_chunks[4]);

    // -- Exec
    let mut open = Vec::new();
    for chunk in &open_chunks {
        view.draw(RenderInput::Record(&inference_chunk(call, chunk)));
        open.push(view.stream());
    }
    view.draw(RenderInput::Record(&inference_chunk(call, &closed)));
    let closing = view.stream();
    let settled = view.rows();

    // -- Check
    assert_eq!(
        open[0].finished.last().map(String::as_str),
        Some("  the measures:"),
        "the prose answers as it streams, before a table starts"
    );
    for answer in &open[1..] {
        assert!(
            !answer
                .finished
                .iter()
                .any(|row| cells.iter().any(|cell| row.contains(cell))),
            "no table row is finished while the table is open: {:?}",
            answer.finished
        );
    }
    let live = live_rows(&open[1].open, DEFAULT_WIDTH, false, &Theme::default());
    assert!(
        !live.iter().any(|row| row.contains("the measures")),
        "a row an earlier arrival answered is not answered again: {live:?}"
    );
    assert!(
        live.iter().any(|row| row.contains("name")),
        "the open table is the live half, not the finished one: {live:?}"
    );
    assert_eq!(
        tail_prose(&open[4]),
        vec![open_chunks[4].trim().to_string()],
        "the withheld table stays in the tail, row for row"
    );
    assert!(
        !closing.finished.is_empty(),
        "the table closes, so its rows land"
    );
    assert!(
        cells
            .iter()
            .all(|cell| closing.finished.iter().any(|row| row.contains(cell))),
        "the first finished table rows appear once the table closes: {:?}",
        closing.finished
    );
    assert!(
        settled
            .windows(closing.finished.len())
            .any(|rows| rows == closing.finished.as_slice()),
        "the rows the close answers are the settled frame's own rows, in place: \
         {:?} vs {:?}",
        closing.finished,
        settled
    );
    Ok(())
}

/// WHEN a plain paragraph streams, THEN its closed rows still answer at every
/// chunk: the withhold is an open table's alone.
#[test]
fn test_transcript_view_stream_answers_a_plain_paragraph_chunk_by_chunk() -> Result<()> {
    // -- Setup & Fixtures
    let call = inference();
    let mut view = view();
    view.draw(RenderInput::Record(&prompt("what changed?")));
    view.draw(RenderInput::Record(&inference_started(call)));

    // -- Exec
    view.draw(RenderInput::Record(&inference_chunk(
        call,
        "the first line\n",
    )));
    let one_line = view.stream();
    view.draw(RenderInput::Record(&inference_chunk(
        call,
        "the first line\nthe second line\n",
    )));
    let two_lines = view.stream();
    view.draw(RenderInput::Record(&inference_chunk(
        call,
        "the first line\nthe second line\nthe third line\n",
    )));
    let three_lines = view.stream();

    // -- Check
    assert!(
        !one_line
            .finished
            .iter()
            .any(|row| row.contains("the first line")),
        "a block of one row closes nothing: {:?}",
        one_line.finished
    );
    assert_eq!(
        two_lines.finished.last().map(String::as_str),
        Some("  the first line"),
        "the closed row lands at the next chunk: {:?}",
        two_lines.finished
    );
    assert_eq!(
        three_lines.finished.last().map(String::as_str),
        Some("  the second line"),
        "a paragraph keeps answering as it streams: {:?}",
        three_lines.finished
    );
    assert_eq!(
        tail_prose(&three_lines),
        vec!["the first line\nthe second line\nthe third line".to_string()],
        "the last row stays live"
    );
    Ok(())
}

// endregion:    --- Stream

// region:    --- Flush

/// WHEN a surface flushes, THEN its writer takes the whole frame, whatever the
/// stream already answered: the rows a host painted are not spent by the frame a
/// writer paints.
#[test]
fn test_transcript_view_flush_writes_the_whole_frame_after_a_stream() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    {
        let mut view =
            TranscriptView::new(&mut bytes, DEFAULT_WIDTH, false, policy(), Theme::default());
        view.draw(RenderInput::Record(&prompt("what changed?")));
        view.draw(RenderInput::Record(&tool_started(&read_call())));
        let _ = view.stream();

        // -- Exec
        view.flush();
    }

    // -- Check
    let painted = String::from_utf8(bytes)?;
    assert!(
        painted.contains("╎ what changed?"),
        "the frame is the whole transcript: {painted:?}"
    );
    assert!(
        painted.contains("read"),
        "the call the stream kept live is in the frame too: {painted:?}"
    );
    Ok(())
}

// endregion:    --- Flush
