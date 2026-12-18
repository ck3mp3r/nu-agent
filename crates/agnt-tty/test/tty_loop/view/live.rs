//! The live block's composition: which rows the surface keeps, in what order, and what
//! stands in the composer's place while an overlay is open.

use crate::tty_loop::model::LoopModel;
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::picker::PickerPools;
use crate::tty_loop::status::LoopStatus;
use crate::tty_loop::view::view_live_block;

use super::super::support::gate_ask;
use super::support::{NOW, WIDE, inner, paint};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The margin every row of the block opens with: the pane's own first column.
const MARGIN: &str = " ";

/// The margin the status block opens with: the pane's column and the one column the
/// block keeps inside its own edge, so the footer lines up with the composer's text.
const STATUS_MARGIN: &str = "  ";

/// The status line the named identity pair paints: the tail's one row here, led by
/// the status block's own margin.
fn status_row() -> String {
    format!("{STATUS_MARGIN}\u{25cb} reviewer \u{2503} anthropic/x \u{2503} 0")
}

/// The columns the composer's frame is composed at: the pane the block stands in.
fn frame_columns() -> usize {
    usize::from(agnt_render::layout::pane_columns(WIDE))
}

/// A model at [`WIDE`] over the default pools, with the identity pair the footer names.
fn named() -> LoopModel {
    let mut model = LoopModel::new(WIDE, PickerPools::default());
    model.update(LoopMsg::Status(LoopStatus::new(
        "anthropic/x",
        Some("reviewer".to_string()),
    )));
    model
}

/// Fold `text` into `model`, one character at a time.
fn type_text(model: &mut LoopModel, text: &str) {
    for ch in text.chars() {
        model.update(LoopMsg::Key(LoopKey::Char(ch)));
    }
}

/// The block's rows, as the surface paints them.
fn rows(model: &LoopModel) -> Vec<String> {
    view_live_block(model, model.columns(), &paint(), NOW)
        .split('\n')
        .map(str::to_string)
        .collect()
}

// endregion: --- Fixtures

// region:    --- Composers place

/// WHEN nothing overlays the composer, THEN the framed composer stands in its place and
/// no overlay row is drawn.
#[test]
fn test_view_live_block_paints_the_framed_composer_alone() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = named();
    type_text(&mut model, "hello");

    // -- Exec
    let rows = rows(&model);
    let block = rows.join("\n");

    // -- Check
    assert!(
        block.contains('\u{256d}'),
        "the framed composer is in the block: {block:?}"
    );
    assert!(
        !block.contains("Query:"),
        "no overlay row is drawn: {block:?}"
    );
    assert_eq!(
        rows.last().map(String::as_str),
        Some(status_row().as_str()),
        "the status line closes the block: {block:?}"
    );
    Ok(())
}

/// WHEN a selector is open, THEN the composer's frame leaves the block, the overlay
/// opens on the query line, and its last row is the row directly above the status tail.
#[test]
fn test_view_live_block_puts_the_selector_in_the_composers_place() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = named();
    type_text(&mut model, "/");

    // -- Exec
    let rows = rows(&model);
    let block = rows.join("\n");
    let tail = rows.len().saturating_sub(2);

    // -- Check
    assert_eq!(
        rows.first().map(String::as_str),
        Some(format!("{MARGIN}Query:").as_str()),
        "the overlay opens on the query line: {block:?}"
    );
    assert!(
        !block.contains('\u{256d}') && !block.contains('\u{2502}'),
        "the composer frame is not painted while the overlay is open: {block:?}"
    );
    assert_eq!(
        rows.last().map(String::as_str),
        Some(status_row().as_str()),
        "the status line closes the block: {block:?}"
    );
    assert!(
        rows.get(tail)
            .is_some_and(|row| row.starts_with(format!("{MARGIN}  /").as_str())),
        "the overlay's last row is the row directly above the tail: {block:?}"
    );
    Ok(())
}

/// WHEN the queued stack and an overlay coexist, THEN the stack keeps its own rows
/// above the overlay: the overlay takes the composer's place and nothing above it.
#[test]
fn test_view_live_block_keeps_the_queue_above_the_overlay() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = named();
    type_text(&mut model, "first");
    model.update(LoopMsg::Key(LoopKey::Enter));
    type_text(&mut model, "queued behind");
    model.update(LoopMsg::Key(LoopKey::Enter));
    type_text(&mut model, "/");

    // -- Exec
    let rows = rows(&model);
    let queued = rows
        .iter()
        .position(|row| row.trim_start().starts_with('\u{254e}'));
    let overlay = rows
        .iter()
        .position(|row| row == &format!("{MARGIN}Query:"));

    // -- Check
    let queued = queued.ok_or("the queued row")?;
    let overlay = overlay.ok_or("the overlay's query row")?;
    assert!(
        queued < overlay,
        "the stack paints above the overlay: {rows:?}"
    );
    Ok(())
}

/// WHEN the overlay closes, THEN the composer's frame comes back in its place and no
/// overlay row is left above the status tail.
#[test]
fn test_view_live_block_restores_the_composer_when_the_overlay_closes() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = named();
    type_text(&mut model, "/");
    model.update(LoopMsg::Key(LoopKey::Esc));

    // -- Exec
    let rows = rows(&model);
    let block = rows.join("\n");

    // -- Check
    assert!(block.contains('\u{256d}'), "the frame is back: {block:?}");
    assert!(
        !block.contains("Query:"),
        "no overlay row is left: {block:?}"
    );
    assert_eq!(rows.last().map(String::as_str), Some(status_row().as_str()));
    Ok(())
}

/// WHEN a gate ask is open, THEN the card takes the composer's place: the input
/// frame's rows with its decision keys row between them, the draft's own cells gone,
/// and no row of the ask inside it. The card closes directly on the status tail.
#[test]
fn test_view_live_block_puts_the_gate_card_in_the_composers_place() -> Result<()> {
    // -- Setup & Fixtures
    let columns = frame_columns();
    let mut model = named();
    type_text(&mut model, "draft");
    model.update(LoopMsg::Gate(Box::new(gate_ask(
        "edit",
        true,
        Some("--- a\n+++ b".to_string()),
    ))));
    let rule = "\u{2500}".repeat(columns - 2);
    let controls = format!(
        "{MARGIN}\u{2502}{}\u{2502}",
        inner("[a] allow once  [A] allow always  [d] deny", columns)
    );
    let top = format!("{MARGIN}\u{256d}{rule}\u{256e}");
    let bottom = format!("{MARGIN}\u{2570}{rule}\u{256f}");

    // -- Exec
    let rows = rows(&model);
    let block = rows.join("\n");
    let card = rows.len().saturating_sub(4);

    // -- Check: the frame's three rows stand where the composer's did, directly above
    // the status tail.
    assert_eq!(
        rows.get(card),
        Some(&top),
        "the card opens on the frame's top rule: {block:?}"
    );
    assert_eq!(
        rows.get(card + 1),
        Some(&controls),
        "the card's one inner row is the decision keys: {block:?}"
    );
    assert_eq!(
        rows.get(card + 2),
        Some(&bottom),
        "the card closes on the frame's bottom rule: {block:?}"
    );
    assert!(
        !block.contains('\u{276f}'),
        "the composer's prompt column is not painted under the card: {block:?}"
    );
    for text in ["[permission]", "+++ b", "draft"] {
        assert!(
            !block.contains(text),
            "no {text:?} row in the card: {block:?}"
        );
    }
    assert_eq!(
        rows.last().map(String::as_str),
        Some(status_row().as_str()),
        "the status line closes the block: {block:?}"
    );
    Ok(())
}

// endregion: --- Composers place
