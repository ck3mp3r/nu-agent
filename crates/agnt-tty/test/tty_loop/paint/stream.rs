//! The paint stream: what a byte recorder reads back from a scripted session — the
//! absolute row each erase stands on, and the frame it draws from there.
//!
//! No PTY is involved: the writer is a `Write` that keeps its bytes, the messages are
//! scripted, and the assertions read the stream the way the terminal would.

use crate::transcript_view::StreamedRows;
use crate::tty_loop::LoopPaint;
use crate::tty_loop::effect::{Effect, LoopFlow};
use crate::tty_loop::host::{FALLBACK_COLUMNS, FALLBACK_ROWS, LoopHost};
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::paint::{CLEAR_VIEWPORT, block_rows, origin_below};
use crate::tty_loop::status::LoopStatus;
use crate::tty_loop::test::support::{
    Opened, RecordingWriter, gate_ask, quit, regions, tail_message, transcript,
};

use super::support::{assert_origin_chain, assert_origins};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The frame's top rule, as the composer's own frame draws it.
const TOP_RULE: &str = "\u{256d}";

/// The paint width the stream tests drive: narrow enough that a block's rows wrap.
const NARROW: u16 = 20;

/// The paint width a resize widens to.
const WIDE: u16 = 60;

/// The pane height the stream tests drive: tall enough for several frames.
const PANE: u16 = 40;

/// The pane height a resize shortens to.
const SHORT_PANE: u16 = 12;

/// A pane shorter than the block it paints: every frame scrolls it.
const TINY_PANE: u16 = 6;

/// A pane shorter than the smallest block the composer draws — its two rules and one
/// content row — so every live block of a scrolled fixture runs past the pane's bottom
/// whatever its rows say, and the premise is unreachable only by drawing nothing.
const SCROLLING_PANE: u16 = 2;

/// The width a forced probe reports on a narrow terminal: twice the scripted width, so a
/// row painted before the resize wraps twice over the width the premise measures at.
const NARROW_PROBE_COLUMNS: u16 = 2 * NARROW;

/// The height a forced probe reports on a narrow terminal.
const NARROW_PROBE_ROWS: u16 = SHORT_PANE;

/// A host over a recording writer on the production fallback surface, with the sender its
/// messages arrive on.
///
/// Every test here scripts its own resize before it asserts anything, so the surface the
/// host starts on only carries the boot banner and the first frame — rows the origin walk
/// starts above. The size is still named rather than probed, so a run in a 32-column pane
/// paints the same bytes as a run in none.
fn host() -> (
    LoopHost<RecordingWriter>,
    RecordingWriter,
    std::sync::mpsc::Sender<LoopMsg>,
) {
    host_sized(FALLBACK_COLUMNS, FALLBACK_ROWS)
}

/// A host over a recording writer whose surface reports `columns` by `rows` cells instead
/// of what the terminal it runs on answers with.
///
/// The probe is the one input a paint test does not script, so a fixture whose premise must
/// hold on every machine states the size here instead of reading the pane it was started in.
fn host_sized(
    columns: u16,
    rows: u16,
) -> (
    LoopHost<RecordingWriter>,
    RecordingWriter,
    std::sync::mpsc::Sender<LoopMsg>,
) {
    let writer = RecordingWriter::default();
    let (tx, rx) = std::sync::mpsc::channel();
    (
        LoopHost::from_size(
            writer.clone(),
            rx,
            super::super::support::surface_at(LoopPaint::default(), usize::from(columns)),
            columns,
            rows,
        ),
        writer,
        tx,
    )
}

/// The scrolled-block sequence: a resize to a pane its live block cannot fit, an ask that
/// stands in the composer's place and is denied, and a settled turn under both.
fn scroll_script(tx: &std::sync::mpsc::Sender<LoopMsg>) -> Result<()> {
    tx.send(LoopMsg::Resize {
        columns: NARROW,
        rows: SCROLLING_PANE,
    })?;
    let preview = format!("  {}", "x".repeat(60));
    tx.send(LoopMsg::Gate(Box::new(gate_ask(
        "edit",
        true,
        Some(preview),
    ))))?;
    tx.send(LoopMsg::Key(LoopKey::Char('d')))?;
    tx.send(transcript(&["a settled row", "another settled row"]))?;
    quit(tx)?;
    Ok(())
}

/// Drive the host until the quit it was sent.
fn run(host: &mut LoopHost<RecordingWriter>) -> Result<()> {
    host.run(|effect| {
        if effect == Effect::Quit {
            LoopFlow::Stop
        } else {
            LoopFlow::Continue
        }
    })?;
    Ok(())
}

/// The harness's sequence: a prompt typed past one wrap, a palette opened and
/// queried, a gate asked and answered, and a turn settled — all at the narrow width.
fn script(tx: &std::sync::mpsc::Sender<LoopMsg>) -> Result<()> {
    tx.send(LoopMsg::Resize {
        columns: NARROW,
        rows: PANE,
    })?;
    for ch in "a prompt typed past one wrap".chars() {
        tx.send(LoopMsg::Key(LoopKey::Char(ch)))?;
    }
    for ch in "/model".chars() {
        tx.send(LoopMsg::Key(LoopKey::Char(ch)))?;
    }
    for _ in 0..40 {
        tx.send(LoopMsg::Key(LoopKey::Char('a')))?;
    }
    tx.send(LoopMsg::Key(LoopKey::Esc))?;
    let preview = format!("  {}", "x".repeat(60));
    tx.send(LoopMsg::Gate(Box::new(gate_ask(
        "edit",
        true,
        Some(preview),
    ))))?;
    tx.send(LoopMsg::Key(LoopKey::Char('d')))?;
    tx.send(transcript(&["a settled row", "another settled row"]))?;
    quit(tx)?;
    Ok(())
}

// endregion: --- Fixtures

// region:    --- Drivers

/// WHEN the scripted sequence repaints, THEN every erase stands on the absolute row
/// the region before it left the live block on: no count is stored, so nothing can
/// drift from what the terminal holds.
#[test]
fn test_paint_stream_erases_from_the_row_the_region_stands_on() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    script(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check
    let painted = writer.painted();
    assert_origin_chain(&painted, NARROW, PANE)
}

/// WHEN a resize arrives, THEN the viewport is cleared once and what it held is
/// rewritten from its first row, and the fresh frame lands directly under it: no
/// frame of the old width is left standing anywhere.
#[test]
fn test_paint_stream_clears_the_viewport_and_rewrites_the_tail_on_a_resize() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: WIDE,
        rows: PANE,
    })?;
    tx.send(transcript(&["settled one", "settled two"]))?;
    tx.send(LoopMsg::Resize {
        columns: NARROW,
        rows: SHORT_PANE,
    })?;
    tx.send(transcript(&["settled three"]))?;
    quit(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check
    let painted = writer.painted();
    assert_eq!(
        painted.matches(CLEAR_VIEWPORT).count(),
        2,
        "one clear of the viewport per resize"
    );
    let opened = regions(&painted);
    let clears: Vec<usize> = opened
        .iter()
        .enumerate()
        .filter(|(_, region)| region.opened == Opened::Clear)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(clears.len(), 2, "one clear region per resize: {opened:?}");

    let first = &opened[clears[0]];
    assert!(
        first.rows.len() <= usize::from(PANE),
        "the rewritten tail is bounded to the pane: {:?}",
        first.rows
    );
    let below = origin_below(
        1,
        block_rows(&first.rows.join("\n"), WIDE),
        usize::from(PANE),
    );
    assert_eq!(
        opened[clears[0] + 1].opened,
        Opened::Erase(below),
        "the frame starts under the tail the clear rewrote"
    );

    let second = &opened[clears[1]];
    assert!(
        second.rows.len() <= usize::from(SHORT_PANE),
        "the tail is bounded to the height the resize named: {:?}",
        second.rows
    );
    assert!(
        second.rows.iter().any(|row| row.as_str() == " settled two"),
        "the rows the viewport held are rewritten: {:?}",
        second.rows
    );
    let below = origin_below(
        1,
        block_rows(&second.rows.join("\n"), NARROW),
        usize::from(SHORT_PANE),
    );
    assert_eq!(
        opened[clears[1] + 1].opened,
        Opened::Erase(below),
        "the frame starts under the tail the second clear rewrote"
    );
    assert_origins(&opened, NARROW, SHORT_PANE, clears[1])
}

/// WHEN the live block is taller than the pane, THEN the pane scrolls under it and
/// the next erase still stands on the row the block's first row was carried to: the
/// origin rule accounts for the scroll, and the clear reaches nothing above it.
#[test]
fn test_paint_stream_erases_from_the_row_a_scrolled_block_stands_on() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    scroll_script(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check
    assert_scrolled_block(&writer.painted())
}

/// WHEN the probe answers with the production fallback pair, THEN the scrolled block's
/// premise holds over the regions the resize scripted: the live block is taller than the
/// pane, and the rows the fallback width painted before the resize enter neither the
/// premise nor the origin walk.
#[test]
fn test_paint_stream_scrolled_block_holds_on_the_fallback_probe() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host_sized(FALLBACK_COLUMNS, FALLBACK_ROWS);
    scroll_script(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check
    assert_scrolled_block(&writer.painted())
}

/// WHEN the probe answers with a narrow terminal, THEN the same premise holds on the same
/// scripted regions: the rows the narrow probe painted before the resize wrap twice over
/// the width the premise measures at, and none of them reaches the measure or the walk.
#[test]
fn test_paint_stream_scrolled_block_holds_on_a_narrow_probe() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host_sized(NARROW_PROBE_COLUMNS, NARROW_PROBE_ROWS);
    scroll_script(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check
    assert_scrolled_block(&writer.painted())
}

/// WHEN the scrolled fixture repaints, THEN a live block stands taller than the pane, so
/// its paint scrolls — and only the regions painted at the scripted width enter that
/// measure.
///
/// The regions before the resize's clear are painted at the width the host probed from the
/// terminal, not the width this fixture scripted: they are the one part of the stream whose
/// rows belong to the machine the run started on. The origin walk already starts at the
/// clear; a block's height must too, or the premise is answered by the pane the test was
/// started in.
fn assert_scrolled_block(painted: &str) -> Result<()> {
    let opened = regions(painted);
    let start = opened
        .iter()
        .position(|region| region.opened == Opened::Clear)
        .ok_or("the resize's clear")?;
    let tallest = opened[start..]
        .iter()
        .filter(|region| !region.left_behind)
        .map(|region| block_rows(&region.rows.join("\n"), NARROW))
        .max()
        .ok_or("a live region")?;
    assert!(
        tallest > usize::from(SCROLLING_PANE),
        "a live block is taller than the pane, so its paint scrolls: {tallest} rows"
    );
    assert_origin_chain(painted, NARROW, SCROLLING_PANE)
}

/// IF a streamed batch wraps past the pane's bottom, THEN the next erase still
/// stands on the row the live region was carried to: the origin rule handles the
/// scroll of the rows a turn prints while it runs.
#[test]
fn test_paint_stream_erases_from_the_row_a_wrapped_batch_leaves() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: NARROW,
        rows: TINY_PANE,
    })?;
    let batch: Vec<String> = (0..10)
        .map(|index| format!("row {index} of a streamed batch"))
        .collect();
    tx.send(LoopMsg::Frame(StreamedRows {
        finished: batch,
        open: vec![tail_message(10, "the tail the turn still owns")],
    }))?;
    quit(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check
    assert_origin_chain(&writer.painted(), NARROW, TINY_PANE)
}

/// WHEN the same script runs twice, THEN the recorded byte stream is identical: the
/// paint is a function of the messages and the pane, and nothing else.
#[test]
fn test_paint_stream_is_identical_across_runs() -> Result<()> {
    // -- Setup & Fixtures
    let (mut first, first_writer, first_tx) = host();
    let (mut second, second_writer, second_tx) = host();
    script(&first_tx)?;
    script(&second_tx)?;

    // -- Exec
    run(&mut first)?;
    run(&mut second)?;

    // -- Check
    assert_eq!(
        first_writer.painted(),
        second_writer.painted(),
        "the same messages paint the same bytes"
    );
    Ok(())
}

/// WHEN a `Requested` record reaches the loop, THEN the card takes the composer's
/// place: the input frame's rows with the decision keys row between them, the draft's
/// prompt column gone, and the card closes directly on the status tail. The resolver
/// that publishes the record is the mode's half; what the view owes it is pinned here.
#[test]
fn test_paint_stream_draws_the_gate_card_in_the_composers_place() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: WIDE,
        rows: PANE,
    })?;
    tx.send(LoopMsg::Status(LoopStatus::new(
        "anthropic/x",
        Some("reviewer".to_string()),
    )))?;
    tx.send(LoopMsg::Gate(Box::new(gate_ask(
        "edit",
        true,
        Some("--- a\n+++ b".to_string()),
    ))))?;
    tx.send(LoopMsg::Key(LoopKey::Esc))?;
    quit(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check
    let painted = writer.painted();
    let opened = regions(&painted);
    let card = opened
        .iter()
        .find(|region| region.rows.iter().any(|row| row.contains("allow once")))
        .ok_or("the region that draws the card")?;
    let at = |needle: &str| {
        card.rows
            .iter()
            .position(|row| row.contains(needle))
            .ok_or_else(|| format!("the {needle} row"))
    };
    let top = at("\u{256d}")?;
    let keys = at("allow once")?;
    let bottom = at("\u{2570}")?;

    assert!(
        top < keys && keys < bottom,
        "the frame's rules and the keys row between them: {:?}",
        card.rows
    );
    assert!(
        !card
            .rows
            .iter()
            .any(|row| row.contains('\u{276f}') || row.contains("[permission]")),
        "neither the draft's cells nor the ask's envelope stand in the card: {:?}",
        card.rows
    );
    assert_eq!(
        card.rows.last().map(String::as_str),
        Some("  \u{25cb} reviewer \u{2503} anthropic/x \u{2503} 0"),
        "the status line closes the block: {:?}",
        card.rows
    );
    Ok(())
}

/// WHEN the mode named the identity pair, THEN the live block carries the status
/// line under the frame: the surface names the session it belongs to.
#[test]
fn test_paint_stream_paints_the_status_line_under_the_frame() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    let status = LoopStatus::new("anthropic/x", Some("reviewer".to_string()));
    tx.send(LoopMsg::Resize {
        columns: 80,
        rows: PANE,
    })?;
    tx.send(LoopMsg::Status(status))?;
    quit(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check
    let painted = writer.painted();
    let last = regions(&painted).pop().ok_or("the last region")?;
    let frame = last
        .rows
        .iter()
        .position(|row| row.starts_with(&format!(" {TOP_RULE}")));
    assert!(
        frame.is_some_and(|top| last.rows[top + 1].starts_with(" \u{2502}\u{276f}")),
        "the framed composer is in the live block: {:?}",
        last.rows
    );
    assert_eq!(
        last.rows.last().map(String::as_str),
        Some("  \u{25cb} reviewer \u{2503} anthropic/x \u{2503} 0"),
        "the status line is the last row of the block"
    );
    Ok(())
}

// endregion: --- Drivers
