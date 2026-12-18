//! The pair gap a block owes the neighbour a slice plan would have dropped.
//!
//! The live tail stands under rows that are already on the terminal. A block
//! planned as a frame's head has no predecessor, so the planner clips its pair gap
//! to zero — which is what dropped the user turn's spacers. The drawer owns the
//! item list, so the dispatch enters it and the rows the loop paints are the
//! plan's own slice: the gap first, then the block's own rows.

use agnt_render::planner::EntryFamily;
use agnt_render::{Theme, ThemeName};

use crate::renderer::{RenderInput, UiRenderer};
use crate::transcript_view::TranscriptView;

use super::margins_support::{NARROW, Result, frame, gap_above, plan, session};
use super::support::{
    inference, inference_chunk, inference_completed, inference_started, policy, prompt,
};

// region:    --- The echoed prompt

/// WHEN a prompt is dispatched under a settled reply, THEN the drawer's rows SHALL
/// be its own frame slice: the pair the plan gives the two — two rows, the first
/// bare and the second on the user surface under the block's rail — the block's
/// rows, and the row the block closes on under it.
#[test]
fn test_margins_echo_is_the_plans_pair_gap() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let call = inference();
    let mut view = TranscriptView::new(std::io::sink(), NARROW, true, policy(), theme);
    view.draw(RenderInput::Record(&inference_started(call)));
    view.draw(RenderInput::Record(&inference_chunk(call, "the reply")));
    view.draw(RenderInput::Record(&inference_completed()));
    let _ = view.pending_rows();

    // -- Exec: the loop hands the drawer the prompt's record, as it dispatches it.
    view.draw(RenderInput::Record(&prompt("hello there")));
    let rows = view.pending_rows();

    // -- Check: the pair, the block, and the row the frame closes on.
    assert!(
        rows.len() > 4,
        "the pair, the block and its closing row: {rows:?}"
    );
    assert!(
        !rows[0].contains(&surface(&theme)),
        "the first separator sits on the pane: {:?}",
        rows[0]
    );
    assert!(
        rows[1].contains(&surface(&theme)) && rows[1].contains('╎'),
        "the second separator carries the user surface under the rail: {:?}",
        rows[1]
    );
    assert!(
        rows[2].contains("hello there") && rows[2].contains('╎'),
        "the block's own row, under its rail: {:?}",
        rows[2]
    );
    let closing = rows.last().ok_or("the frame's closing row")?;
    assert!(
        closing.contains(&surface(&theme)) && closing.contains('╎'),
        "the closing row bleeds the user surface too: {closing:?}"
    );
    Ok(())
}

// endregion:    --- The echoed prompt

// region:    --- The one frame

/// WHEN the frame is planned, THEN the two user-turn pairs SHALL carry the
/// planner's own boundary blocks, and the row at each SHALL be one bare row: the
/// bled row on either side is the block's own margin, not a row of the pair.
#[test]
fn test_margins_user_pairs_keep_the_tables_gap_and_bleed() -> Result<()> {
    // -- Fetch the frame once per width.
    for width in [NARROW, 120] {
        let records = session();
        let plan = plan(&records, width);
        let rows = frame(&records, width, false, &Theme::default());

        // -- Check: the pair under the first user turn, and the block's own close
        // above it.
        let reasoning = plan
            .items
            .iter()
            .find(|planned| planned.entry == Some(EntryFamily::Reasoning))
            .ok_or("the session holds a rail")?;
        let (start, gap) = gap_above(&plan, reasoning.index);
        assert_eq!(
            gap, 1,
            "width {width}: user -> reasoning is the table's one"
        );
        assert_eq!(
            rows.get(start).map(|row| row.as_str()),
            Some(""),
            "width {width}: the pair's row stands on the pane"
        );
        assert_eq!(
            rows.get(start.saturating_sub(1)).map(|row| row.as_str()),
            Some("╎ "),
            "width {width}: the row above it is the block's own closing margin"
        );

        // -- Check: the block the closing user turn opens on, and the pair above it.
        let closing = plan
            .items
            .iter()
            .rev()
            .find(|planned| planned.entry == Some(EntryFamily::User))
            .ok_or("the session closes on a user turn")?;
        let (start, gap) = gap_above(&plan, closing.index);
        assert_eq!(
            gap, 1,
            "width {width}: assistant -> user is the table's one"
        );
        assert_eq!(
            rows.get(start).map(|row| row.as_str()),
            Some(""),
            "width {width}: the pair's row stands on the pane"
        );
        assert_eq!(
            rows.get(start + 1).map(|row| row.as_str()),
            Some("╎ "),
            "width {width}: the block opens on its own bled margin"
        );
    }
    Ok(())
}

/// WHEN the frame is split at its frontier, THEN the finished rows and the live
/// tail SHALL be the frame's own rows: the live composition equals the settled
/// frame's vector, row for row, at both widths.
#[test]
fn test_margins_live_composition_is_the_frames_own_rows() -> Result<()> {
    // -- Exec & Check
    for width in [NARROW, 120] {
        let records = session();
        // A turn whose last record is a streamed answer: the frontier is open.
        let mut view =
            TranscriptView::new(std::io::sink(), width, false, policy(), Theme::default());
        for record in &records {
            view.draw(RenderInput::Record(record));
        }
        let settled = view.rows();
        let pending = view.pending_rows();
        assert_eq!(
            pending, settled,
            "width {width}: the split is the frame's own rows"
        );
    }
    Ok(())
}

// endregion:    --- The one frame

// region:    --- Support

/// The surface a row of the user block paints, as the drawer writes it.
fn surface(theme: &Theme) -> String {
    format!(
        "48;2;{};{};{}",
        theme.user_surface.r, theme.user_surface.g, theme.user_surface.b
    )
}

// endregion:    --- Support
