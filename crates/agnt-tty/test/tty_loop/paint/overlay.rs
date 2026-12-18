//! The overlay's paint stream: what the terminal is written when a picker or a gate card
//! takes the composer's place, where the overlay's last row lands, and what a close or a
//! resize leaves behind.
//!
//! No PTY is involved: the writer is a `Write` that keeps its bytes, the messages are
//! scripted, and the assertions read the stream the way the terminal would.

use crate::tty_loop::LoopPaint;
use crate::tty_loop::effect::{Effect, LoopFlow};
use crate::tty_loop::host::{FALLBACK_COLUMNS, FALLBACK_ROWS, LoopHost};
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::paint::{block_rows, display_width, origin_below};
use crate::tty_loop::status::LoopStatus;
use crate::tty_loop::test::support::{Opened, RecordingWriter, Region, gate_ask, quit, regions};

use super::support::{assert_origin_chain, assert_origins};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The paint width the overlay tests drive: wide enough for one row per table row.
const WIDE: u16 = 80;

/// The paint width a resize narrows to: a row of the overlay wraps there.
const NARROW: u16 = 20;

/// The pane height the overlay tests drive: taller than any block they paint.
const PANE: u16 = 40;

/// The pane height a resize shortens to: the overlay's own rows overflow it.
const SHORT_PANE: u16 = 8;

/// The margin every painted row opens with: the pane's own first column.
const MARGIN: &str = " ";

/// The frame's top rule, as the composer's own frame draws it.
const TOP_RULE: &str = "\u{256d}";

/// The frame's bottom rule, as the composer's own frame draws it.
const BOTTOM_RULE: &str = "\u{2570}";

/// The frame's side column, as the composer's own frame draws it.
const SIDE: char = '\u{2502}';

/// The frame's top-right corner, as the composer's own frame draws it.
const TOP_RIGHT: char = '\u{256e}';

/// The frame's bottom-right corner, as the composer's own frame draws it.
const BOTTOM_RIGHT: char = '\u{256f}';

/// The keys row as the card spells it when its frame is wide enough for all of it.
const GATE_KEYS_ROW: &str = "[a] allow once  [A] allow always  [d] deny";

/// The paint widths the gate card is pinned at: both narrower than the keys row and the
/// frame's two sides, so the card must clip its row to stay inside its own box.
const GATE_PINS: [u16; 2] = [32, NARROW];

/// The margin the status block opens with: the pane's column and the one column the
/// block keeps inside its own edge.
const STATUS_MARGIN: &str = "  ";

/// The status line the named identity pair paints: the tail's one row here.
fn status_row() -> String {
    format!("{STATUS_MARGIN}\u{25cb} reviewer \u{2503} anthropic/x \u{2503} 0")
}

/// A host over a recording writer on the production fallback surface, reading the messages
/// `tx` sends.
///
/// Every test here resizes the surface before it asserts anything, and the rows it names —
/// `WIDE` by `PANE` — are the ones the walk measures: naming the start too keeps the probe
/// out of the boot banner and the first frame a run in a 32-column pane would otherwise
/// paint differently.
fn host() -> (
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
            super::super::support::surface_at(
                LoopPaint::default(),
                crate::transcript_view::DEFAULT_WIDTH,
            ),
            FALLBACK_COLUMNS,
            FALLBACK_ROWS,
        ),
        writer,
        tx,
    )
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

/// Name the identity pair the footer draws, so the block has a tail to anchor on.
fn name_the_pair(tx: &std::sync::mpsc::Sender<LoopMsg>) -> Result<()> {
    tx.send(LoopMsg::Status(LoopStatus::new(
        "anthropic/x",
        Some("reviewer".to_string()),
    )))?;
    Ok(())
}

/// Type `text` into the loop, one character at a time.
fn type_text(tx: &std::sync::mpsc::Sender<LoopMsg>, text: &str) -> Result<()> {
    for ch in text.chars() {
        tx.send(LoopMsg::Key(LoopKey::Char(ch)))?;
    }
    Ok(())
}

/// The first region whose rows carry `needle`.
fn region_drawing<'a>(opened: &'a [Region], needle: &str) -> Result<&'a Region> {
    opened
        .iter()
        .find(|region| region.rows.iter().any(|row| row.contains(needle)))
        .ok_or_else(|| format!("the region that draws {needle}").into())
}

/// Whether `rows` carries any row of the framed composer.
fn carries_a_frame(rows: &[String]) -> bool {
    rows.iter()
        .any(|row| row.contains('\u{256d}') || row.contains('\u{2502}'))
}

/// The paint stream a gate card writes at `columns`: the resize that names the width, the
/// ask, and the deny that closes it.
fn gate_painted(columns: u16) -> Result<String> {
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns,
        rows: PANE,
    })?;
    tx.send(LoopMsg::Gate(Box::new(gate_ask(
        "edit",
        true,
        Some("--- a\n+++ b".to_string()),
    ))))?;
    tx.send(LoopMsg::Key(LoopKey::Char('d')))?;
    quit(&tx)?;
    run(&mut host)?;
    Ok(writer.painted())
}

/// The card's three framed rows, top to bottom: the rule it opens on, the keys row, and the
/// rule it closes on.
fn card_rows(card: &Region) -> Result<[String; 3]> {
    let top = card
        .rows
        .iter()
        .position(|row| row.starts_with(&format!("{MARGIN}{TOP_RULE}")))
        .ok_or("the card opens on the frame's top rule")?;
    let rows = card
        .rows
        .get(top..top + 3)
        .ok_or("the card's three framed rows")?;
    let [top, keys, bottom] = rows else {
        return Err("the card's three framed rows".into());
    };
    Ok([top.clone(), keys.clone(), bottom.clone()])
}

// endregion: --- Fixtures

// region:    --- Drivers

/// WHEN a selector is open, THEN the composer's frame is not painted, the overlay opens
/// on the query line, and its last row is the row directly above the status tail.
#[test]
fn test_paint_overlay_selector_takes_the_composers_place() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: WIDE,
        rows: PANE,
    })?;
    name_the_pair(&tx)?;
    type_text(&tx, "/")?;
    tx.send(LoopMsg::Key(LoopKey::Esc))?;
    quit(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check
    let painted = writer.painted();
    let opened = regions(&painted);
    let overlay = region_drawing(&opened, "Query:")?;
    assert!(
        !carries_a_frame(&overlay.rows),
        "the composer frame is not painted while the overlay is open: {:?}",
        overlay.rows
    );
    assert_eq!(
        overlay.rows.first().map(String::as_str),
        Some(format!("{MARGIN}Query:").as_str()),
        "the overlay opens on the query line: {:?}",
        overlay.rows
    );
    assert_eq!(
        overlay.rows.last().map(String::as_str),
        Some(status_row().as_str()),
        "the status line closes the block: {:?}",
        overlay.rows
    );
    let above_the_tail = overlay.rows.len().saturating_sub(2);
    assert!(
        overlay
            .rows
            .get(above_the_tail)
            .is_some_and(|row| row.starts_with(format!("{MARGIN}  /").as_str())),
        "the overlay's last row is the row directly above the tail: {:?}",
        overlay.rows
    );
    assert_origin_chain(&painted, WIDE, PANE)
}

/// WHEN a gate ask is open, THEN the card paints the input frame's own rows in the
/// composer's place: the rules and ONE decision keys row between them, with the
/// draft's prompt column gone, and the card closes directly on the status tail.
#[test]
fn test_paint_overlay_gate_card_takes_the_composers_place() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: WIDE,
        rows: PANE,
    })?;
    name_the_pair(&tx)?;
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
    let card = region_drawing(&opened, "allow once")?;
    let top = card
        .rows
        .iter()
        .position(|row| row.starts_with(&format!("{MARGIN}{TOP_RULE}")))
        .ok_or("the card opens on the frame's top rule")?;
    assert!(
        card.rows
            .get(top + 1)
            .is_some_and(|row| row.contains("allow once")),
        "the keys row stands inside the frame: {:?}",
        card.rows
    );
    assert!(
        card.rows
            .get(top + 2)
            .is_some_and(|row| row.starts_with(&format!("{MARGIN}{BOTTOM_RULE}"))),
        "the card closes on the frame's bottom rule: {:?}",
        card.rows
    );
    assert!(
        !card.rows.iter().any(|row| row.contains('\u{276f}')),
        "the composer's prompt column is not painted under the card: {:?}",
        card.rows
    );
    assert_eq!(
        card.rows.last().map(String::as_str),
        Some(status_row().as_str()),
        "the status line closes the block: {:?}",
        card.rows
    );
    let above_the_tail = card.rows.len().saturating_sub(2);
    assert!(
        card.rows
            .get(above_the_tail)
            .is_some_and(|row| row.starts_with(&format!("{MARGIN}{BOTTOM_RULE}"))),
        "the card's last row is the row directly above the tail: {:?}",
        card.rows
    );
    assert_origin_chain(&painted, WIDE, PANE)
}

/// WHEN a gate ask paints at a width narrower than the keys row and the frame's two sides,
/// THEN every framed row SHALL be exactly the width the pane gives the frame, the sides
/// SHALL carry through, and the keys row SHALL clip at the frame's inside: the box never
/// breaks open and the terminal never wraps a row of it.
#[test]
fn test_paint_overlay_gate_card_stays_closed_at_a_narrow_width() -> Result<()> {
    for columns in GATE_PINS {
        // -- Setup & Fixtures
        let painted = gate_painted(columns)?;
        let width = usize::from(columns) - 1;

        // -- Exec
        let opened = regions(&painted);
        let card = region_drawing(&opened, "[a]")?;
        let [top, keys, bottom] = card_rows(card)?;

        // -- Check
        for (name, row) in [
            ("top rule", &top),
            ("keys row", &keys),
            ("bottom rule", &bottom),
        ] {
            assert_eq!(
                display_width(row),
                width,
                "the {name} is the pane's margin and the frame's own columns at {columns}: \
                 {row:?}"
            );
        }
        assert!(
            top.starts_with(&format!("{MARGIN}{TOP_RULE}")) && top.ends_with(TOP_RIGHT),
            "the top rule closes the frame at {columns}: {top:?}"
        );
        assert!(
            keys.starts_with(&format!("{MARGIN}{SIDE}")) && keys.ends_with(SIDE),
            "the sides carry through the keys row at {columns}: {keys:?}"
        );
        assert!(
            bottom.starts_with(&format!("{MARGIN}{BOTTOM_RULE}")) && bottom.ends_with(BOTTOM_RIGHT),
            "the bottom rule closes the frame at {columns}: {bottom:?}"
        );
        let inside = keys
            .strip_prefix(&format!("{MARGIN}{SIDE}"))
            .and_then(|rest| rest.strip_suffix(SIDE))
            .ok_or("the keys row between the frame's sides")?
            .trim_end();
        assert!(
            GATE_KEYS_ROW.starts_with(inside),
            "the keys row clips a prefix of the card's own row at {columns}: {keys:?}"
        );
        assert!(
            display_width(inside) < display_width(GATE_KEYS_ROW),
            "the clip happens because the frame is narrower than the keys at {columns}: {keys:?}"
        );
        assert_origin_chain(&painted, columns, PANE)?;
    }
    Ok(())
}

/// WHEN the overlay closes, THEN the composer's frame returns to its place and no
/// overlay row is left above the status tail.
#[test]
fn test_paint_overlay_close_restores_the_composers_place() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: WIDE,
        rows: PANE,
    })?;
    name_the_pair(&tx)?;
    type_text(&tx, "/")?;
    tx.send(LoopMsg::Key(LoopKey::Esc))?;
    quit(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check
    let painted = writer.painted();
    let opened = regions(&painted);
    let restored = opened.last().ok_or("the last region")?;
    assert!(
        carries_a_frame(&restored.rows),
        "the frame is back in the composer's place: {:?}",
        restored.rows
    );
    assert!(
        !restored
            .rows
            .iter()
            .any(|row| row.contains("Query:") || row.starts_with(&format!("{MARGIN}  /"))),
        "no overlay row is left above the status tail: {:?}",
        restored.rows
    );
    assert_eq!(
        restored.rows.last().map(String::as_str),
        Some(status_row().as_str())
    );
    assert_origin_chain(&painted, WIDE, PANE)
}

/// WHEN a resize arrives while the overlay is open, THEN the viewport is cleared, the
/// rows the user last saw are rewritten, and the overlay repaints from there: the
/// overlay rides the same origin arithmetic a composer does.
#[test]
fn test_paint_overlay_survives_a_resize() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: WIDE,
        rows: PANE,
    })?;
    name_the_pair(&tx)?;
    type_text(&tx, "/")?;
    tx.send(LoopMsg::Resize {
        columns: NARROW,
        rows: SHORT_PANE,
    })?;
    tx.send(LoopMsg::Key(LoopKey::Esc))?;
    quit(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check
    let painted = writer.painted();
    let opened = regions(&painted);
    let clear = opened
        .iter()
        .enumerate()
        .filter(|(_, region)| region.opened == Opened::Clear)
        .map(|(index, _)| index)
        .next_back()
        .ok_or("the resize's clear")?;
    let rewritten = block_rows(&opened[clear].rows.join("\n"), NARROW);
    assert_eq!(
        opened.get(clear + 1).map(|region| region.opened),
        Some(Opened::Erase(origin_below(
            1,
            rewritten,
            usize::from(SHORT_PANE)
        ))),
        "the overlay repaints under the tail the clear rewrote: {:?}",
        opened[clear].rows
    );
    let after = &opened[clear + 1];
    assert!(
        after.rows.iter().any(|row| row.contains("Query:")),
        "the overlay is still open after the resize: {:?}",
        after.rows
    );
    assert!(
        !carries_a_frame(&after.rows),
        "no frame is painted under the overlay: {:?}",
        after.rows
    );
    assert_origins(&opened, NARROW, SHORT_PANE, clear)
}

// endregion: --- Drivers
