//! The loop's views: the boot banner, the selector block, the gate block, the
//! framed composer, the fact blocks, the status line, and the render-stats band.
//!
//! Every view is a function of a model and its own datum — the composer and the
//! selector also take the width they paint at, and every view takes the ink the
//! mode resolved — and nothing else: no writer, no terminal, no clock. The host
//! decides when to paint and where; what a row says is decided here, from the
//! state alone, so the decision table and the goldens are the same kind of test.
//!
//! The vocabulary is the TUI's, written as text: the banner is centered on the
//! width it paints at, the composer is the rounded input frame with its mode
//! indicator column and its caret, the selector, the gate card, and the info panel are
//! the overlays that take the composer's place while one is open, and the status line is
//! the footer's one-liner. Every row a view returns is measured in display columns,
//! because that is what a terminal wraps on.
//!
//! A view decides what a row says and which of the theme's roles each span wears,
//! and never paints: the spans carry a [`StyleHint`], and the seam on the line
//! paints them, so the styled bytes are the same twice and a row painted with
//! colors off is the text alone.
//!
//! [`StyleHint`]: agnt_render::transcript::ir::StyleHint

// region:    --- Modules

use crate::tty_loop::LoopPaint;
use crate::tty_loop::model::{LoopModel, Overlay};

mod facts;
mod frame;
mod live;
mod panel;
mod prompt;
mod reports;
mod selector;
pub(crate) mod support;

pub(crate) use facts::{view_help, view_status_block};
pub(crate) use frame::{view_boot_banner, view_composer_frame};
pub(crate) use live::{view_gate, view_message, view_quit_hint, view_stats_band, view_status};
pub(crate) use panel::view_panel;
pub(crate) use prompt::view_queued;
pub(crate) use reports::{view_command_unrun, view_switch_report};
pub(crate) use selector::view_selector;
pub(crate) use support::{inset, status_inset};

// endregion: --- Modules

// region:    --- Live block

/// The live block: everything the surface keeps on screen, top to bottom.
///
/// The order is the TUI's bottom box under the running turn's own rows: the rows
/// of the entries the fold is still growing, the prompts queued behind the turn, the one
/// block that stands in the composer's place — the gate's card, an open picker's table, or
/// an open panel while one of them is up, the framed composer otherwise —, then the
/// transient line the last press wrote, the quit confirmation's hint while an arm is live,
/// and the status line under it, with the render-stats band under that while `/stats` has it
/// on.
///
/// The composer's frame is keyed on one predicate, [`LoopModel::overlay_open`]: while it
/// is true the frame is not painted at all, and it returns exactly when the last occupying
/// surface closes. One rule covers the palette, every picker, the gate's card, and every
/// info panel, so no surface can hide the input without saying so, and none can leave a
/// frame under a block that takes the same keys. `/stats` is the one surface that is no
/// overlay: its band toggles beside the composer under the status line and never occludes
/// the input, so the frame stays.
///
/// The overlay is bottom-anchored where it lands: it takes the composer's place in the box,
/// so its last row is the row directly above the status tail — the row the frame's bottom
/// occupied — and the queue behind a running turn keeps its own rows above it. Both are
/// measured from the block's own bottom, which is what makes opening and closing an overlay
/// move nothing above the tail but the rows it stands on.
///
/// The composition lives here because it is the one block every view below is placed in:
/// it reads the model and answers rows, and the host writes them where its region stands.
/// `now_millis` is the clock a running glyph animates at, read by the host that paints and
/// never by the model. The status line's indicator is one of those glyphs, so the host
/// reads it here too: `Some` while a turn owns the line, `None` when the session is idle.
///
/// `columns` is the terminal's width, spent the way the TUI's pane spends it: every row is
/// inset by the shared pane margin, the frame and the overlays take the columns between the
/// margins, and the rows drawn inside the pane — the live tail, the queue, the overlays'
/// inner rows, and the status block — also keep the columns the TUI reserves on their right.
/// The status block keeps one more column on its left, so its rows open on the column the
/// composer's own text opens on.
pub(crate) fn view_live_block(
    model: &LoopModel,
    columns: u16,
    paint: &LoopPaint,
    now_millis: u128,
) -> String {
    let frame_columns = agnt_render::layout::pane_columns(columns);
    let inner_columns = crate::transcript_view::content_columns(columns);
    let mut rows: Vec<String> = Vec::with_capacity(9);
    for row in model.stream_rows(inner_columns, paint, now_millis) {
        rows.push(inset(&row, columns));
    }
    for row in view_queued(model.composer(), inner_columns, paint) {
        rows.push(inset(&row, columns));
    }
    if model.overlay_open() {
        rows.extend(view_overlay(model, columns, paint, now_millis));
    } else {
        rows.push(inset(
            &view_composer_frame(model.composer(), frame_columns, paint),
            columns,
        ));
    }
    if let Some(note) = model.message() {
        rows.push(status_inset(
            &view_message(note, inner_columns, paint),
            columns,
        ));
    }
    if let Some(hint) = view_quit_hint(model.quit_confirmation_armed(), inner_columns, paint) {
        rows.push(status_inset(&hint, columns));
    }
    let busy_millis = model.composer().locked().then_some(now_millis);
    let status = view_status(model.status(), busy_millis, inner_columns, paint).join("\n");
    rows.push(status_inset(&status, columns));
    if model.stats_visible() {
        let band = view_stats_band(&model.stats_band(), inner_columns, paint).join("\n");
        rows.push(status_inset(&band, columns));
    }
    rows.join("\n")
}

// endregion:    --- Live block

// region:    --- The overlay

/// The rows of the surface standing in the composer's place.
///
/// One arm per surface [`LoopModel::overlay_open`] counted, and the empty arm is the
/// composer's place — which the caller has already answered with the frame, so an
/// overlay that closed between the guard and this match paints no row rather than a frame
/// under itself.
///
/// An open ask, picker, or panel is what the user is answering, and the composer's own
/// cells under it would read as a line that takes the same keys — the TUI hides the
/// input's text the same way, drawing its popup over the input box. The overlay
/// therefore takes the composer's place in the box rather than standing above it, and
/// the gate's card is the input frame itself with the decision keys where the draft was.
fn view_overlay(
    model: &LoopModel,
    columns: u16,
    paint: &LoopPaint,
    now_millis: u128,
) -> Vec<String> {
    let frame_columns = agnt_render::layout::pane_columns(columns);
    let inner_columns = crate::transcript_view::content_columns(columns);
    match model.overlay() {
        Some(Overlay::Gate(_)) => vec![inset(&view_gate(frame_columns, paint), columns)],
        Some(Overlay::Selector(selector)) => vec![inset(
            &view_selector(selector, model.status(), frame_columns, paint, now_millis),
            columns,
        )],
        Some(Overlay::Panel(panel)) => view_panel(panel, model, inner_columns, paint)
            .iter()
            .map(|row| inset(row, columns))
            .collect(),
        None => Vec::new(),
    }
}

// endregion: --- The overlay
