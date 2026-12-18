//! The render-stats band's place in the live block: two rows under the status line
//! while `/stats` has it on, and no band row at all while it is off.
//!
//! The rows' bytes are the view's goldens' subject; what this file holds is where
//! they stand, and that nothing else on the surface moves them.

use crate::tty_loop::LoopPaint;
use crate::tty_loop::effect::{Effect, LoopFlow};
use crate::tty_loop::host::{FALLBACK_COLUMNS, FALLBACK_ROWS, LoopHost};
use crate::tty_loop::msg::LoopMsg;
use crate::tty_loop::status::LoopStatus;

use super::support::{RecordingWriter, quit, regions};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The columns the band paints at: wide enough to hold both rows whole.
const WIDE: u16 = 160;

/// A host over a recording writer on the production fallback surface, with the sender its
/// messages arrive on.
///
/// Both tests resize to `WIDE` before `/stats` is confirmed, and the band's own rows need
/// that width to read whole: naming the start keeps the boot banner and the first frame off
/// the pane the run began in, so the only widths a run paints at are the two named here.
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
            super::support::surface_at(LoopPaint::default(), crate::transcript_view::DEFAULT_WIDTH),
            FALLBACK_COLUMNS,
            FALLBACK_ROWS,
        ),
        writer,
        tx,
    )
}

/// Stop the cycle on the quit key, and continue on every other effect.
fn quit_on_ctrl_c(effect: Effect) -> LoopFlow {
    if effect == Effect::Quit {
        LoopFlow::Stop
    } else {
        LoopFlow::Continue
    }
}

// endregion:    --- Fixtures

// region:    --- Tests

/// WHEN `/stats` is confirmed, THEN the band paints two rows directly under the
/// status line, at the bottom of the live block.
#[test]
fn test_host_paints_the_stats_band_under_the_status_line() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: WIDE,
        rows: 40,
    })?;
    tx.send(LoopMsg::Status(LoopStatus::new("anthropic/x", None)))?;
    tx.send(LoopMsg::ToggleStats)?;
    quit(&tx)?;

    // -- Exec
    host.run(quit_on_ctrl_c)?;

    // -- Check
    let painted = writer.painted();
    let last = regions(&painted).pop().ok_or("a painted region")?;
    let count = last.rows.len();
    let status = last
        .rows
        .iter()
        .position(|row| row.contains("anthropic/x"))
        .ok_or("the status line paints")?;
    assert_eq!(
        status + 1,
        count - 2,
        "the band starts directly under the status line: {:?}",
        last.rows
    );
    assert!(
        last.rows[count - 2].contains("tokens:"),
        "the data row is the band's first row: {:?}",
        last.rows
    );
    assert!(
        last.rows[count - 1].contains("tokens: newest call total"),
        "the legend decodes it under the data row: {:?}",
        last.rows
    );
    Ok(())
}

/// WHEN `/stats` is confirmed a second time, THEN the band is gone and the status
/// line is the block's last row again.
#[test]
fn test_host_hides_the_stats_band_on_the_second_toggle() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: WIDE,
        rows: 40,
    })?;
    tx.send(LoopMsg::Status(LoopStatus::new("anthropic/x", None)))?;
    tx.send(LoopMsg::ToggleStats)?;
    tx.send(LoopMsg::ToggleStats)?;
    quit(&tx)?;

    // -- Exec
    host.run(quit_on_ctrl_c)?;

    // -- Check
    let painted = writer.painted();
    let last = regions(&painted).pop().ok_or("a painted region")?;
    assert!(
        last.rows.iter().all(|row| !row.contains("tokens:")),
        "a hidden band paints no band glyph: {:?}",
        last.rows
    );
    assert!(
        last.rows
            .last()
            .is_some_and(|row| row.contains("anthropic/x")),
        "the status line is the block's last row: {:?}",
        last.rows
    );
    Ok(())
}

// endregion:    --- Tests
