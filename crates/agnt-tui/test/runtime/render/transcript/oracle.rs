//! The cross-surface transcript oracle: the pane's painted cells decide the rows
//! the drawer paints for the same session.
//!
//! The fixture is the session a user reported running the binary: the boot banner,
//! one assistant turn with its reasoning rail and its reply, a tool call the gate
//! cards with its preview and then completes, a user prompt, and a second reasoning
//! rail. The pane paints it from the records and the drawer folds the same records,
//! so the two surfaces are the same session drawn twice.
//!
//! The further fixtures are the spacing the pair rule owes a banded card: two
//! gated calls back to back, and a bare call standing below a card with another
//! bare call under it. The chrome fixture grows a transcript past its pane and
//! pins where the boot banner goes as it scrolls.
//!
//! The pane's painted cells ARE the requirement. The drawer's expected rows are
//! derived from those cells at runtime: row count, row order, row text, the lane
//! gutter, and which surface each row sits on. Nothing here is written down from
//! one surface's own output.

// region:    --- Modules

#[path = "oracle/fixtures.rs"]
mod fixtures;

#[path = "oracle/streamed_table.rs"]
mod streamed_table;

#[path = "oracle/chrome_scroll.rs"]
mod chrome_scroll;

use fixtures::*;

// endregion: --- Modules

use super::*;

use crate::interaction::reducer::RenderInput;
use agnt_kernel::SessionRecord;
use agnt_render::Theme;
use agnt_render::transcript::render::RowContext;
use agnt_tty::policy::{ContentTier, UiPolicy, Verbosity};
use agnt_tty::renderer::{RenderInput as DrawerInput, UiRenderer};
use agnt_tty::transcript_view::TranscriptView;

/// The transcript's width, as both surfaces see it.
const WIDTH: usize = 40;
/// The pane the transcript is drawn in: the drawer's width, plus the two columns
/// the pane reserves on its right.
const COLUMNS: u16 = 42;
/// A height taller than the fixture, used to measure the frame before the oracle
/// is painted at its own row count.
const TALL: u16 = 40;
/// The prompt the user submits between the two rails.
const PROMPT: &str = "what changed in the drawer?";

/// WHEN the fixture's records fold into both surfaces, THEN the drawer SHALL
/// paint the rows the pane paints for them: the same row count, in the same
/// order, with the same text, the same lane gutter, and the same surface under
/// each row.
#[test]
fn test_oracle_drawer_rows_are_the_pane_cells_for_the_fixture() -> Result<()> {
    let records = fixture();
    assert_surfaces_agree(&records)
}

/// WHEN the user's first message is the list's head, THEN it SHALL paint the box it
/// paints mid-list: its own bled rail row above the prose and its own below, with
/// only the manager's bare gaps between it and its successor.
#[test]
fn test_oracle_head_user_block_rows_are_the_pane_cells() -> Result<()> {
    let records = first_message();
    assert_surfaces_agree(&records)
}

/// WHEN the gate's card stands on the pane while its call runs, THEN the drawer
/// SHALL paint the same rows the pane paints for that moment: the card the call
/// carries, banded, with the margin row that closes it.
#[test]
fn test_oracle_pending_card_rows_are_the_pane_cells() -> Result<()> {
    let records = pending_moment();
    assert_surfaces_agree(&records)
}

/// WHEN two banded cards stand back to back, THEN the pane SHALL paint exactly one
/// bare row on its own base between the first card's band edge and the second
/// card's call row — the blank the manager owes a preview-carrying card, never a
/// row of either card — and the drawer SHALL paint the same rows.
#[test]
fn test_oracle_banded_cards_are_one_bare_row_apart() -> Result<()> {
    // -- Setup & Fixtures
    let records = two_cards();
    let pane = pane_rows(&records)?;

    // -- Exec: the card's call rows are its name row and the arrowed payload
    // under it, so the payload's own path names the card that owns it.
    let payload = pane
        .iter()
        .position(|row| row.text.contains("→ src/planner.rs (diff)"))
        .ok_or_else(|| format!("the second card's payload row is painted: {pane:?}"))?;
    let second = payload
        .checked_sub(1)
        .ok_or_else(|| format!("the second card paints no name row: {pane:?}"))?;
    let gap = second
        .checked_sub(1)
        .and_then(|index| pane.get(index))
        .ok_or_else(|| format!("the second card paints no row above it: {pane:?}"))?;
    let band = second
        .checked_sub(2)
        .and_then(|index| pane.get(index))
        .ok_or_else(|| format!("the two cards paint no rows between them: {pane:?}"))?;

    // -- Check: the first card's own band edge closes one row above the gap, and
    // the gap is the pane's base, not a card's surface.
    assert!(
        band.text.is_empty() && band.on_surface && !band.user_surface,
        "the row above the gap is the first card's own band edge: {band:?}"
    );
    assert!(
        gap.text.is_empty() && !gap.on_surface && !gap.user_surface,
        "one bare row on the pane's base stands between the two cards: {gap:?}"
    );

    // -- Check: both surfaces paint those rows.
    assert_surfaces_agree(&records)
}

/// WHEN a bare call stands below a banded card, THEN the pane SHALL paint one bare
/// row between the card's band edge and the call; WHEN two bare calls stand in
/// turn, THEN they SHALL stand flush, the second call's name row directly under
/// the first call's payload row.
#[test]
fn test_oracle_bare_calls_below_a_banded_card_stand_flush() -> Result<()> {
    // -- Setup & Fixtures
    let records = card_then_bare_calls();
    let pane = pane_rows(&records)?;

    // -- Exec: each bare call is its name row and the arrowed payload row under
    // it, so the payload's path names the call that owns it.
    let first_payload = pane
        .iter()
        .position(|row| row.text.contains("→ a.rs"))
        .ok_or_else(|| format!("the first bare call's payload row is painted: {pane:?}"))?;
    let second_payload = pane
        .iter()
        .position(|row| row.text.contains("→ b.rs"))
        .ok_or_else(|| format!("the second bare call's payload row is painted: {pane:?}"))?;
    let first_bare = first_payload
        .checked_sub(1)
        .ok_or_else(|| format!("the first bare call paints no name row: {pane:?}"))?;
    let second_bare = second_payload
        .checked_sub(1)
        .ok_or_else(|| format!("the second bare call paints no name row: {pane:?}"))?;
    let gap = first_bare
        .checked_sub(1)
        .and_then(|index| pane.get(index))
        .ok_or_else(|| format!("the first bare call paints no row above it: {pane:?}"))?;
    let band = first_bare
        .checked_sub(2)
        .and_then(|index| pane.get(index))
        .ok_or_else(|| format!("the card paints no rows above the bare call: {pane:?}"))?;

    // -- Check: the card's band edge, the manager's bare row, the call rows.
    assert!(
        band.text.is_empty() && band.on_surface && !band.user_surface,
        "the row above the gap is the card's own band edge: {band:?}"
    );
    assert!(
        gap.text.is_empty() && !gap.on_surface && !gap.user_surface,
        "one bare row on the pane's base stands between the card and the call: {gap:?}"
    );

    // -- Check: the two bare calls are one block, their rows adjacent.
    assert_eq!(
        second_bare,
        first_payload + 1,
        "two bare calls stand flush: {pane:?}"
    );

    // -- Check: both surfaces paint those rows.
    assert_surfaces_agree(&records)
}

/// WHEN the same user block is the list's head and when it stands mid-list, THEN
/// its box SHALL be the same in both positions: a bled rail row above the prose,
/// the prose, the footer pair, and a bled rail row below it.
///
/// Only a block that carries its own margin paints it in both positions: a box
/// read from a neighbour moves when the neighbour does.
#[test]
fn test_oracle_user_block_box_is_position_independent() -> Result<()> {
    for (position, records) in [("head", first_message()), ("interior", fixture())] {
        // -- Setup & Fixtures: the pane paints the block.
        let rows = pane_rows(&records)?;
        let prose = rows
            .iter()
            .position(|row| row.text.contains(PROMPT))
            .ok_or("the pane paints the prompt's prose row")?;
        let footer = prose
            + rows
                .iter()
                .skip(prose)
                .position(|row| row.text.contains("gpt-5"))
                .ok_or("the pane paints the prompt's footer row")?;

        // -- Check: the margin above the prose, and the margin below the footer.
        let above = prose
            .checked_sub(1)
            .and_then(|index| rows.get(index))
            .ok_or_else(|| {
                format!("{position}: the block paints no row above its prose: {rows:?}")
            })?;
        assert!(
            is_bled_blank(above),
            "{position}: the row above the prose is the block's own bled rail row: {above:?}"
        );
        let below = rows.get(footer + 1).ok_or_else(|| {
            format!("{position}: the block paints no row below its footer: {rows:?}")
        })?;
        assert!(
            is_bled_blank(below),
            "{position}: the row below the footer is the block's own bled rail row: {below:?}"
        );
    }
    Ok(())
}

/// Whether `row` is a blank row on the user surface, carrying its rail.
fn is_bled_blank(row: &PaneRow) -> bool {
    row.user_surface
        && row.rail == USER_RAIL.to_string()
        && row.text.trim_start_matches(USER_RAIL).trim().is_empty()
}

/// Both surfaces draw the same session `records`, and the drawer's rows are the
/// pane's cells.
fn assert_surfaces_agree(records: &[SessionRecord]) -> Result<()> {
    // -- Setup & Fixtures: the pane paints the records.
    let pane_rows = pane_rows(records)?;
    let painted: Vec<SurfaceRow> = pane_rows.iter().map(PaneRow::surface).collect();

    // -- Exec: the drawer folds the same records, as the loop runs it.
    let drawer_rows = drawer_rows(records)?;

    // -- Check: row count and order first, so a missing row names itself.
    assert_eq!(
        drawer_rows.len(),
        painted.len(),
        "the drawer paints {} rows where the pane paints {}:\n  pane:   {painted:?}\n  drawer: {drawer_rows:?}",
        drawer_rows.len(),
        painted.len(),
    );
    for (index, (drawn, painted)) in drawer_rows.iter().zip(&painted).enumerate() {
        assert_eq!(
            drawn.text, painted.text,
            "row {index} must say what the pane says: {drawn:?} vs {painted:?}"
        );
        assert_eq!(
            drawn.rail, painted.rail,
            "row {index} must carry the pane's lane gutter: {drawn:?} vs {painted:?}"
        );
        assert_eq!(
            drawn.user_surface, painted.user_surface,
            "row {index} must sit on the pane's surface: {drawn:?} vs {painted:?}"
        );
    }
    Ok(())
}

// region:    --- Pane

/// One row of either surface, reduced to what the two can agree on.
#[derive(Debug, PartialEq, Eq)]
struct SurfaceRow {
    /// The row's text, trailing blanks trimmed.
    text: String,
    /// The cell the row's lane gutter holds.
    rail: String,
    /// Whether the row sits on the user surface.
    user_surface: bool,
}

/// One row the pane paints: the facts both surfaces state, and the surface the
/// pane's own cells name.
#[derive(Debug, PartialEq, Eq)]
struct PaneRow {
    /// The row's text, trailing blanks trimmed.
    text: String,
    /// The cell the row's lane gutter holds.
    rail: String,
    /// Whether the row sits on the user surface.
    user_surface: bool,
    /// Whether the row sits on a surface at all. The pane's two surface slots
    /// resolve to one palette colour, so this is what tells a banded card's own
    /// edge rows from the blank row the manager places on the pane's base.
    on_surface: bool,
}

impl PaneRow {
    /// The facts the drawer states too.
    fn surface(&self) -> SurfaceRow {
        SurfaceRow {
            text: self.text.clone(),
            rail: self.rail.clone(),
            user_surface: self.user_surface,
        }
    }
}

/// The rows the pane paints for `records`, in frame order.
fn pane_rows(records: &[SessionRecord]) -> Result<Vec<PaneRow>> {
    let mut coord = RuntimeCoordinator::new(COLUMNS, TALL, None);
    for record in records {
        coord.reduce_render_input(RenderInput::Record(record));
    }
    // One paint settles the measure; the frame then paints at its own height, so
    // the pane neither bottom-aligns nor scrolls it.
    let _ = render_transcript_pane_to_backend(&mut coord, COLUMNS, TALL, true, 0);
    let rows = coord.state.transcript.total_visual_rows();
    // The pane opens on its boot chrome, and the plan's rows stand under it: the
    // frame is painted tall enough for both, and the rows read here are the plan's.
    let chrome = coord
        .state
        .boot_chrome
        .rows(&RowContext::new(WIDTH, false, 0))
        .len();
    let height = u16::try_from(chrome.saturating_add(rows))?;
    let terminal = render_transcript_pane_to_backend(&mut coord, COLUMNS, height, true, 0);

    // The pane's two surface slots resolve to one palette colour, so one cell
    // reading names both: a row on either surface paints it, and a row the
    // manager places on the pane's base paints none.
    let surface_bg = coord.theme.row_user_bg;
    (chrome..usize::from(height))
        .map(|y| {
            let Ok(y) = u16::try_from(y) else {
                return Err("the frame's rows fit a terminal".into());
            };
            let text: String = (0..COLUMNS - 2)
                .map(|x| cell_symbol(&terminal, x, y))
                .collect();
            let rail = cell_symbol(&terminal, 0, y);
            // The bled rail is what names the user surface: the gutter cell a user
            // row carries, over the surface's own background.
            let cell_bg = cell_bg(&terminal, 1, y);
            let on_surface = cell_bg == Some(surface_bg);
            let user_surface = rail == USER_RAIL.to_string() && on_surface;
            Ok(PaneRow {
                text: text.trim_end().to_string(),
                rail,
                user_surface,
                on_surface,
            })
        })
        .collect()
}

// endregion: --- Pane

// region:    --- Drawer

/// The rows the drawer paints for `records`, in frame order.
///
/// The drawer is the session's, as the loop runs it: one item list, the dispatch
/// into it, and every record folded into the same list.
fn drawer_rows(records: &[SessionRecord]) -> Result<Vec<SurfaceRow>> {
    let mut view = drawer();
    for record in records {
        view.draw(DrawerInput::Record(record));
    }
    Ok(view
        .pending_rows()
        .iter()
        .map(|row| surface_row(row))
        .collect())
}

/// One drawer at the fixture's width, painting nowhere: the loop takes the rows
/// it answers, never its writer.
fn drawer() -> TranscriptView<std::io::Sink> {
    TranscriptView::new(std::io::sink(), WIDTH, false, policy(), Theme::default())
}

/// The policy the drawer paints at: no suppression, the full content.
fn policy() -> UiPolicy {
    UiPolicy {
        quiet: false,
        verbosity: Verbosity::Normal,
        tier: ContentTier::Bodies,
    }
}

/// One painted row as the drawer writes it, reduced to the facts the pane also
/// states: the text, the lane gutter, and the surface.
fn surface_row(row: &str) -> SurfaceRow {
    // With colour off the drawer writes no surface, so the surface a row sits on
    // is its gutter: a row on the user surface is the only one that carries it.
    SurfaceRow {
        text: row.trim_end().to_string(),
        rail: row.chars().next().unwrap_or(' ').to_string(),
        user_surface: row.starts_with(USER_RAIL),
    }
}

/// The cell a row on the user surface carries in its lane gutter.
const USER_RAIL: char = '\u{254e}';

// endregion: --- Drawer
