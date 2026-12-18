//! The info panels' paint stream: what the terminal is written while a panel stands in the
//! composer's place, and what a close restores.
//!
//! One row per surface: the five panels a slash command opens all take the composer's place,
//! so each golden opens its panel, reads the region the paint wrote, and closes it again.
//! The `/stats` band is the one surface beside the composer, so its golden pins both rows —
//! the band's counter and the frame — in one region.

use crate::tty_loop::LoopPaint;
use crate::tty_loop::effect::{Effect, LoopFlow};
use crate::tty_loop::facts::SessionFacts;
use crate::tty_loop::host::{FALLBACK_COLUMNS, FALLBACK_ROWS, LoopHost};
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::status::LoopStatus;
use crate::tty_loop::test::support::{RecordingWriter, Region, gate_ask, quit, regions};

use super::support::assert_origin_chain;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The paint width the panel tests drive: wide enough for each panel's head whole.
const WIDE: u16 = 80;

/// The pane height the panel tests drive: taller than any block they paint.
const PANE: u16 = 40;

/// The status line the named identity pair paints: the tail's one row here, led by
/// the status block's own margin — the pane's column and the block's inner column.
fn status_row() -> String {
    "  \u{25cb} reviewer \u{2503} anthropic/x \u{2503} 0".to_string()
}

/// The frame's top rule, as the composer's own frame draws it.
const TOP_RULE: &str = "\u{256d}";

/// A host over a recording writer on the production fallback surface, reading the messages
/// `tx` sends.
///
/// Every test here resizes the surface before it opens a panel, and the rows it names —
/// `WIDE` by `PANE` — are the ones the panels paint at and the walk measures: the start is
/// named too, so the boot banner and the first frame do not read the pane the run began in.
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

/// The message that opens each panel, and the row its table opens with.
fn panels() -> Vec<(LoopMsg, &'static str)> {
    vec![
        (LoopMsg::Help, "[help] commands"),
        (LoopMsg::StatusBlock(SessionFacts::default()), "[status]"),
        (LoopMsg::McpBlock(Vec::new()), "MCPs ("),
        (LoopMsg::SkillsBlock(Vec::new()), "Skills"),
        (LoopMsg::PluginsBlock(Vec::new()), "Plugins ("),
    ]
}

// endregion:    --- Fixtures

// region:    --- Drivers

/// WHEN a panel opens, THEN the composer's frame is not painted and the panel's own table
/// takes its place above the status tail; WHEN `Esc` closes it, THEN the frame returns — one
/// golden per surface, and the same rule for all five.
#[test]
fn test_paint_panels_take_the_composers_place_per_surface() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: WIDE,
        rows: PANE,
    })?;
    name_the_pair(&tx)?;
    let panels = panels();
    for (message, _) in &panels {
        tx.send(message.clone())?;
        tx.send(LoopMsg::Key(LoopKey::Esc))?;
    }
    quit(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check: every panel stands in the composer's place, and its last row is the row
    // directly above the status tail.
    let painted = writer.painted();
    let opened = regions(&painted);
    for (_, first_row) in &panels {
        let panel = region_drawing(&opened, first_row)?;
        assert!(
            !carries_a_frame(&panel.rows),
            "the composer frame is not painted while the panel is open: {:?}",
            panel.rows
        );
        assert_eq!(
            panel.rows.last().map(String::as_str),
            Some(status_row().as_str()),
            "the status line closes the block: {:?}",
            panel.rows
        );
        let above_the_tail = panel.rows.len().saturating_sub(2);
        assert!(
            panel
                .rows
                .get(above_the_tail)
                .is_some_and(|row| !row.is_empty()),
            "the panel's last row is the row directly above the tail: {:?}",
            panel.rows
        );
    }

    // -- Check: the frame is back in the composer's place after the last close.
    let restored = opened.last().ok_or("the last region")?;
    assert!(
        carries_a_frame(&restored.rows),
        "the frame returns when the last panel closes: {:?}",
        restored.rows
    );
    assert_eq!(
        restored.rows.last().map(String::as_str),
        Some(status_row().as_str())
    );
    assert_origin_chain(&painted, WIDE, PANE)
}

/// WHEN the gate's card opens, THEN its rows paint in the composer's place exactly as a
/// panel's do: the one predicate covers the card too.
#[test]
fn test_paint_panels_share_the_place_with_the_gate_card() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: WIDE,
        rows: PANE,
    })?;
    name_the_pair(&tx)?;
    tx.send(LoopMsg::McpBlock(Vec::new()))?;
    tx.send(LoopMsg::Gate(Box::new(gate_ask("edit", false, None))))?;
    tx.send(LoopMsg::Key(LoopKey::Esc))?;
    tx.send(LoopMsg::Key(LoopKey::Esc))?;
    quit(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check
    let painted = writer.painted();
    let opened = regions(&painted);
    let card = region_drawing(&opened, "allow once")?;
    assert!(
        card.rows
            .iter()
            .any(|row| row.starts_with(&format!(" {TOP_RULE}"))),
        "the card paints the input frame's own rows: {:?}",
        card.rows
    );
    assert!(
        !card.rows.iter().any(|row| row.contains('\u{276f}')),
        "the composer's prompt column is not painted under the card: {:?}",
        card.rows
    );
    assert!(
        !card.rows.iter().any(|row| row.contains("MCPs (")),
        "the panel does not paint under the card: {:?}",
        card.rows
    );
    assert_origin_chain(&painted, WIDE, PANE)
}

/// WHEN `/stats` toggles the band, THEN the band and the composer paint in one region: the
/// band sits under the status line and never occludes the input, so the frame stays.
#[test]
fn test_paint_stats_band_keeps_the_composer_visible() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: WIDE,
        rows: PANE,
    })?;
    name_the_pair(&tx)?;
    tx.send(LoopMsg::ToggleStats)?;
    quit(&tx)?;

    // -- Exec
    run(&mut host)?;

    // -- Check
    let painted = writer.painted();
    let opened = regions(&painted);
    let band = region_drawing(&opened, "tokens: unreported")?;
    assert!(
        carries_a_frame(&band.rows),
        "the composer stays while the band is on: {:?}",
        band.rows
    );
    let tail = band
        .rows
        .iter()
        .position(|row| row == &status_row())
        .ok_or("the status line")?;
    let counters = band
        .rows
        .iter()
        .position(|row| row.contains("tokens:"))
        .ok_or("the band's counter row")?;
    assert!(
        tail < counters,
        "the band paints under the status line: {:?}",
        band.rows
    );
    assert_origin_chain(&painted, WIDE, PANE)
}

// endregion:    --- Drivers
