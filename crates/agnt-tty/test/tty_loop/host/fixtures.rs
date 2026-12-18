//! The fixtures every host sibling drives: one host over a recording writer, the
//! channel its messages arrive on, and the drawer a settled frame lives in.

// region:    --- Modules

use crate::tty_loop::LoopPaint;
use crate::tty_loop::effect::{Effect, LoopFlow};
use crate::tty_loop::host::{FALLBACK_COLUMNS, FALLBACK_ROWS, LoopHost};
use crate::tty_loop::msg::LoopMsg;

use super::super::support::RecordingWriter;

// endregion: --- Modules

// region:    --- Fixtures

/// A host over a recording writer on the production fallback surface, with the sender its
/// messages arrive on.
///
/// These tests never resize, so every row they read is painted at the size named here. The
/// fallback is wide enough that the echo's identity-pair row and the queued prompt rows stay
/// one row each, which is the shape the row counts and offsets assert: at a narrower pane the
/// same block wraps and those counts would measure the pane instead of the composition.
pub(crate) fn host() -> (
    LoopHost<RecordingWriter>,
    RecordingWriter,
    std::sync::mpsc::Sender<LoopMsg>,
) {
    let (host, writer, tx, _drawer) = host_with_drawer(LoopPaint::default());
    (host, writer, tx)
}

/// The same host, with the session's drawer in hand.
///
/// A test that wants the echo spaced against a settled frame settles that frame
/// into this drawer first — the list is the session's, and the turn that painted
/// the frame folded it there.
pub(crate) fn host_with_drawer(
    paint: LoopPaint,
) -> (
    LoopHost<RecordingWriter>,
    RecordingWriter,
    std::sync::mpsc::Sender<LoopMsg>,
    super::super::support::Drawer,
) {
    let writer = RecordingWriter::default();
    let (tx, rx) = std::sync::mpsc::channel();
    let surface = super::super::support::surface_at(paint, crate::transcript_view::DEFAULT_WIDTH);
    let drawer = std::sync::Arc::clone(&surface.transcript);
    (
        LoopHost::from_size(writer.clone(), rx, surface, FALLBACK_COLUMNS, FALLBACK_ROWS),
        writer,
        tx,
        drawer,
    )
}

// endregion: --- Fixtures

// region:    --- Drivers

/// Stop the cycle on the quit key, and continue on every other effect.
pub(crate) fn quit_on_ctrl_c(effect: Effect) -> LoopFlow {
    if effect == Effect::Quit {
        LoopFlow::Stop
    } else {
        LoopFlow::Continue
    }
}

// endregion: --- Drivers
