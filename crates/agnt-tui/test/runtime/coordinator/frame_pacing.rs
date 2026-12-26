//! Frame pacing: which pending frame may paint on the pass that raised it.
//!
//! A state change is not throttled — the fold already re-measured what it moved,
//! so deferring the frame delivers a whole-window reflow late. The frame interval
//! stays on the clock-only frame, whose patch is cheap, and on the frame a
//! transcript drag fold raised: a mouse sweep reports a position per step, and
//! the deferred frame composes from the state the sweep has reached.

use super::*;

use crate::interaction::input::{TerminalEvent, TerminalKey};
use crate::runtime::coordinator::clipboard::{ClipboardTarget, Osc52Frame};
use crate::runtime::frame_timing::FrameKind;
use agnt_render::transcript::entry::{MessageEntry, TranscriptEntry};
use agnt_render::transcript::ir::MessageRole;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;

/// The row width the pane paints at for the coordinator's 80-column frame.
const ROW_WIDTH: usize = 78;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A coordinator whose last frame is `age` old, with `pending` raised.
fn coordinator_with(
    age: Duration,
    pending: FrameKind,
) -> Result<(RuntimeCoordinator, Terminal<TestBackend>)> {
    let mut coordinator = RuntimeCoordinator::new(80, 24, None);
    coordinator.last_render_at = Instant::now() - age;
    coordinator.pending_frame = Some(pending);
    Ok((coordinator, Terminal::new(TestBackend::new(80, 24))?))
}

/// WHEN a state change is pending and the last frame is younger than the frame
/// interval, THE frame PAINTS on this pass — the toggle's reflow lands with the
/// press.
#[test]
fn test_runtime_coordinator_recomposed_paints_inside_the_interval() -> Result<()> {
    // -- Setup & Fixtures: a frame repainted a moment ago, then a state change.
    let (mut coordinator, mut terminal) = coordinator_with(Duration::ZERO, FrameKind::Recomposed)?;
    let mut live = Some(&mut terminal);
    assert!(
        coordinator.last_render_at.elapsed() < RuntimeCoordinator::MIN_FRAME_INTERVAL,
        "precondition: the last frame is inside the interval"
    );

    // -- Exec
    coordinator.render_if_needed(&mut live)?;

    // -- Check: the frame is consumed and painted.
    assert_eq!(
        coordinator.pending_frame, None,
        "a state-change frame is never retained"
    );
    assert_eq!(coordinator.frame_timing().frames_painted(), 1);
    Ok(())
}

/// WHEN only a spinner step is pending and the last frame is younger than the
/// interval, THE frame IS retained — clock-only frames keep their pacing.
#[test]
fn test_runtime_coordinator_clock_cells_defers_inside_the_interval() -> Result<()> {
    // -- Setup & Fixtures: a clock-only frame raised right after a frame.
    let (mut coordinator, mut terminal) = coordinator_with(Duration::ZERO, FrameKind::ClockCells)?;
    let mut live = Some(&mut terminal);

    // -- Exec
    coordinator.render_if_needed(&mut live)?;

    // -- Check: nothing painted, and the frame is still pending.
    assert_eq!(coordinator.pending_frame, Some(FrameKind::ClockCells));
    assert_eq!(coordinator.frame_timing().frames_painted(), 0);
    Ok(())
}

/// WHEN the interval has elapsed, THE clock-only frame PAINTS and stamps the
/// clock, so the next step is paced from this one.
#[test]
fn test_runtime_coordinator_clock_cells_paints_after_the_interval() -> Result<()> {
    // -- Setup & Fixtures: a clock-only frame raised a full interval ago.
    let (mut coordinator, mut terminal) = coordinator_with(
        RuntimeCoordinator::MIN_FRAME_INTERVAL * 2,
        FrameKind::ClockCells,
    )?;
    let mut live = Some(&mut terminal);

    // -- Exec
    let before_paint = Instant::now();
    coordinator.render_if_needed(&mut live)?;

    // -- Check
    assert_eq!(coordinator.pending_frame, None);
    assert_eq!(coordinator.frame_timing().frames_painted(), 1);
    assert!(
        coordinator.last_render_at >= before_paint,
        "the paint stamps the frame clock"
    );

    // -- Exec & Check: a second step inside the new interval waits again. The
    // frame clock is set just now, so the check cannot be decided by how long
    // the paint above took on a loaded runner.
    coordinator.last_render_at = Instant::now();
    coordinator.mark_clock_tick();
    coordinator.render_if_needed(&mut live)?;
    assert_eq!(coordinator.pending_frame, Some(FrameKind::ClockCells));
    assert_eq!(coordinator.frame_timing().frames_painted(), 1);
    Ok(())
}

/// WHEN a state change is pending and the spinner step arrives, THE state change
/// stays pending — a clock tick never downgrades a recomposition.
#[test]
fn test_runtime_coordinator_clock_tick_keeps_a_pending_recomposition() -> Result<()> {
    // -- Setup & Fixtures: a state change raised, then a spinner step.
    let (mut coordinator, _terminal) = coordinator_with(Duration::ZERO, FrameKind::ClockCells)?;

    // -- Exec
    coordinator.mark_render_needed();
    coordinator.mark_clock_tick();

    // -- Check
    assert_eq!(
        coordinator.pending_frame,
        Some(FrameKind::Recomposed),
        "the state change keeps the frame it raised"
    );
    Ok(())
}

/// WHEN a drag sweep lands faster than the frame interval, THE surface SHALL
/// paint at most one recomposed frame per interval, and THE frame SHALL compose
/// from the sweep's final cursor row: every step's state change reaches it.
#[tokio::test(start_paused = true)]
async fn test_runtime_coordinator_drag_sweep_defers_inside_the_interval() -> Result<()> {
    // -- Setup & Fixtures: a frame painted just now, over a transcript the drag
    // can select in.
    let (mut coordinator, mut terminal) = coordinator_over_transcript()?;
    let mut live = Some(&mut terminal);

    // -- Exec: six drag steps inside the interval, then the pass that would paint.
    for row in 1..=6u16 {
        fold_drag(&mut coordinator, row);
    }
    coordinator.render_if_needed(&mut live)?;

    // -- Check: nothing painted, one frame still pending, and the newest row is
    // the cursor it will compose from.
    assert_eq!(
        coordinator.frame_timing().frames_painted(),
        0,
        "a sweep inside the interval paints nothing"
    );
    assert_eq!(
        coordinator.pending_frame,
        Some(FrameKind::Recomposed),
        "the sweep keeps one frame pending"
    );
    assert_eq!(
        selection_cursor(&coordinator)?,
        6,
        "the newest drag row wins"
    );

    // -- Exec: the drag deadline passes.
    tokio::time::advance(RuntimeCoordinator::MIN_FRAME_INTERVAL * 2).await;
    coordinator.render_if_needed(&mut live)?;

    // -- Check: the one frame painted, from the sweep's final state.
    assert_eq!(
        coordinator.frame_timing().frames_painted(),
        1,
        "the sweep costs one frame per interval"
    );
    assert_eq!(
        coordinator.pending_frame, None,
        "the deferred frame is consumed"
    );
    assert_eq!(
        selection_cursor(&coordinator)?,
        6,
        "the painted frame carries the sweep's final row"
    );
    Ok(())
}

/// WHEN a drag fold lands inside the interval and a key fold follows, THE key's
/// frame SHALL paint at once: the drag alone owns the deferral, so any other
/// change to the pending frame preempts it.
#[test]
fn test_runtime_coordinator_key_frame_preempts_a_deferred_drag_frame() -> Result<()> {
    // -- Setup & Fixtures: a drag whose frame is deferred.
    let (mut coordinator, mut terminal) = coordinator_over_transcript()?;
    let mut live = Some(&mut terminal);
    fold_drag(&mut coordinator, 2);
    coordinator.render_if_needed(&mut live)?;
    assert_eq!(
        coordinator.frame_timing().frames_painted(),
        0,
        "precondition: the drag frame waits inside the interval"
    );
    assert_eq!(
        coordinator.pending_frame,
        Some(FrameKind::Recomposed),
        "precondition: the drag frame is pending"
    );

    // -- Exec: a key fold inside the same interval.
    coordinator.handle_terminal_event(TerminalEvent::Key(TerminalKey::Esc));
    coordinator.render_if_needed(&mut live)?;

    // -- Check: the key's frame painted on the pass that raised it.
    assert_eq!(
        coordinator.frame_timing().frames_painted(),
        1,
        "a key fold paints at once"
    );
    assert_eq!(
        coordinator.pending_frame, None,
        "the key's frame is consumed"
    );
    Ok(())
}

/// WHEN a drag fold lands while a clock-only frame is pending, THE pending frame
/// SHALL upgrade to a recomposition with the drag deadline armed, and THE paint
/// at the deadline SHALL recompose from the cursor row: a clock-cells-only paint
/// composes no state, so the sweep's steps would land on no frame at all.
#[tokio::test(start_paused = true)]
async fn test_runtime_coordinator_drag_upgrades_a_pending_clock_frame() -> Result<()> {
    // -- Setup & Fixtures: a spinner step pending inside the interval, so the
    // clock-only frame cannot paint yet.
    let (mut coordinator, mut terminal) = coordinator_over_transcript()?;
    let mut live = Some(&mut terminal);
    coordinator.pending_frame = Some(FrameKind::ClockCells);

    // -- Exec: one drag step lands while the clock frame waits.
    fold_drag(&mut coordinator, 3);

    // -- Check: the pending frame is the drag's recomposition, not the clock's
    // repaint.
    assert_eq!(
        coordinator.pending_frame,
        Some(FrameKind::Recomposed),
        "a drag upgrades a pending clock-only frame"
    );

    // -- Exec: the pass that would paint, then the drag deadline.
    coordinator.render_if_needed(&mut live)?;
    assert_eq!(
        coordinator.frame_timing().frames_painted(),
        0,
        "precondition: the deadline still holds the frame inside the interval"
    );
    tokio::time::advance(RuntimeCoordinator::MIN_FRAME_INTERVAL * 2).await;
    coordinator.render_if_needed(&mut live)?;

    // -- Check: one frame, and it recomposed the state the drag left.
    assert_eq!(
        coordinator.frame_timing().frames_painted(),
        1,
        "the deadline paints the upgraded frame"
    );
    assert_eq!(
        coordinator.frame_timing().recomposed_frames(),
        1,
        "the paint at the deadline recomposes"
    );
    assert_eq!(
        coordinator.frame_timing().clock_frames(),
        0,
        "no clock-cells-only frame is painted"
    );
    assert_eq!(
        selection_cursor(&coordinator)?,
        3,
        "the recomposed frame carries the drag's cursor row"
    );
    Ok(())
}

// region:    --- Drag autoscroll

/// A clipboard writer that drops the escape: the copy a release stages must not
/// reach the blocking pool a plain `#[test]` has no runtime for.
fn drop_escape(_escape: &str) -> core::result::Result<(), String> {
    Ok(())
}

/// WHEN the held pointer rests outside the transcript's rows, THEN the autoscroll
/// timer is armed; a re-entry, a release, or a press with no drag leaves it off
/// (Q15, Q18).
#[test]
fn test_runtime_coordinator_autoscroll_arms_outside_and_stops_on_release_and_reentry() -> Result<()>
{
    // -- Setup & Fixtures: a pane covering rows 0..24 over thirty scrollable rows.
    let (mut coordinator, _terminal) = coordinator_over_transcript()?;
    // The release copies the selection; the synchronous escape route keeps the
    // copy off the blocking pool, which this test has no runtime for.
    coordinator.clipboard_target = ClipboardTarget::Osc52 {
        frame: Osc52Frame::Plain,
        out: drop_escape,
    };
    coordinator.handle_terminal_event(TerminalEvent::Press {
        column: 5,
        row: 1,
        shift: false,
    });
    assert_eq!(
        coordinator.autoscroll_due, None,
        "a press without a drag arms no timer"
    );
    coordinator.handle_terminal_event(TerminalEvent::Drag { column: 5, row: 10 });
    assert_eq!(
        coordinator.autoscroll_due, None,
        "a pointer inside the pane asks for no autoscroll"
    );

    // -- Exec & Check: a pointer below the pane's last row arms one tick.
    coordinator.handle_terminal_event(TerminalEvent::Drag { column: 5, row: 24 });
    assert!(
        coordinator.autoscroll_due.is_some(),
        "a pointer below the pane arms the timer"
    );

    // -- Exec & Check: a pointer back inside the pane stops it, and a tick then
    // moves nothing.
    coordinator.handle_terminal_event(TerminalEvent::Drag { column: 5, row: 10 });
    assert_eq!(coordinator.autoscroll_due, None, "re-entry stops the timer");
    assert!(
        !coordinator.apply_autoscroll_tick(),
        "a tick after re-entry moves nothing"
    );
    assert_eq!(coordinator.state.scroll.scroll_offset, 0);

    // -- Exec & Check: the release stops it too, whatever cell it lands on, and a
    // tick after it moves nothing either.
    coordinator.handle_terminal_event(TerminalEvent::Drag { column: 5, row: 24 });
    assert!(coordinator.autoscroll_due.is_some());
    coordinator.handle_terminal_event(TerminalEvent::Release { column: 5, row: 24 });
    assert_eq!(
        coordinator.autoscroll_due, None,
        "the release stops the timer"
    );
    assert!(
        !coordinator.apply_autoscroll_tick(),
        "a tick after the release moves nothing"
    );
    assert_eq!(coordinator.state.scroll.scroll_offset, 0);

    // -- Exec & Check: a wheel notch outside the pane starts no autoscroll.
    coordinator.handle_terminal_event(TerminalEvent::Mouse(
        crate::interaction::input::TerminalMouse {
            up: false,
            column: 5,
            row: 24,
        },
    ));
    assert_eq!(
        coordinator.autoscroll_due, None,
        "a wheel notch starts no autoscroll"
    );
    Ok(())
}

/// WHEN the autoscroll tick runs, THEN the pane scrolls by the pointer's distance
/// from the edge — one row just outside, five far out — and the selection reaches
/// the pane's edge row (Q17, Q20).
#[test]
fn test_runtime_coordinator_autoscroll_tick_scrolls_by_distance() -> Result<()> {
    // -- Setup & Fixtures: a pane covering rows 0..24 over thirty scrollable rows.
    let (mut coordinator, _terminal) = coordinator_over_transcript()?;
    coordinator.handle_terminal_event(TerminalEvent::Press {
        column: 5,
        row: 1,
        shift: false,
    });

    // -- Exec: a tick with the pointer one row below the pane.
    coordinator.handle_terminal_event(TerminalEvent::Drag { column: 5, row: 24 });
    assert!(coordinator.apply_autoscroll_tick());

    // -- Check: one row scrolled, and the selection reached the pane's last row.
    assert_eq!(
        coordinator.state.scroll.scroll_offset, 1,
        "one row per tick just outside the edge"
    );
    let selection = coordinator
        .state
        .scroll
        .cell_selection
        .ok_or("the tick extends the selection")?;
    assert_eq!(selection.cursor.plan_row, 24, "the pane's bottom row");
    assert_eq!(selection.cursor.column, 5, "the pointer's own column");

    // -- Exec: a tick with the pointer five rows below the pane.
    coordinator.handle_terminal_event(TerminalEvent::Drag { column: 6, row: 29 });
    assert!(coordinator.apply_autoscroll_tick());

    // -- Check: five rows scrolled in one tick, the selection on the last row.
    assert_eq!(
        coordinator.state.scroll.scroll_offset, 6,
        "five rows per tick far out"
    );
    let selection = coordinator
        .state
        .scroll
        .cell_selection
        .ok_or("the tick extends the selection")?;
    assert_eq!(selection.cursor.plan_row, 29, "the last planned row");
    assert_eq!(
        selection.cursor.column, 6,
        "the pointer's column moved with it"
    );
    Ok(())
}

/// WHEN the held pointer rests above the pane's top edge, THEN the tick scrolls up
/// by the same distance and extends to the top edge row (Q17, Q20).
#[test]
fn test_runtime_coordinator_autoscroll_tick_scrolls_up_above_the_pane() -> Result<()> {
    // -- Setup & Fixtures: a pane covering rows 3..23, scrolled five rows down.
    let (mut coordinator, _terminal) = coordinator_over_transcript()?;
    coordinator.state.scroll.transcript_area = Rect::new(0, 3, 80, 20);
    coordinator.state.scroll.scroll_offset = 5;
    coordinator.handle_terminal_event(TerminalEvent::Press {
        column: 5,
        row: 5,
        shift: false,
    });
    assert_eq!(
        coordinator.state.scroll.scroll_offset, 5,
        "a press inside the pane leaves the offset alone"
    );

    // -- Exec: a tick with the pointer one row above the pane.
    coordinator.handle_terminal_event(TerminalEvent::Drag { column: 5, row: 2 });
    assert!(coordinator.apply_autoscroll_tick());

    // -- Check: one row up, and the selection reaches the pane's top row.
    assert_eq!(
        coordinator.state.scroll.scroll_offset, 4,
        "one row per tick just above the edge"
    );
    let selection = coordinator
        .state
        .scroll
        .cell_selection
        .ok_or("the tick extends the selection")?;
    assert_eq!(selection.cursor.plan_row, 4, "the pane's top row");
    Ok(())
}

// endregion: --- Drag autoscroll

// region:    --- Test Support

/// A coordinator over a transcript the last render placed: ten user lines in a pane
/// the frame covers, no frame owed, and the last frame painted just now, so the
/// frame interval is open.
fn coordinator_over_transcript() -> Result<(RuntimeCoordinator, Terminal<TestBackend>)> {
    let mut coordinator = RuntimeCoordinator::new(80, 24, None);
    coordinator.state.scroll.transcript_area = Rect::new(0, 0, 80, 24);
    for index in 0..10 {
        coordinator
            .state
            .transcript
            .push_entry(TranscriptEntry::Message(MessageEntry {
                role: MessageRole::User,
                markdown: format!("line {index}"),
                timestamp_millis: None,
                model: None,
                agent: None,
            }));
    }
    coordinator.state.transcript.rebuild_memo(ROW_WIDTH);
    coordinator.state.scroll.total_visual_rows = coordinator.state.transcript.total_visual_rows();
    coordinator.pending_frame = None;
    coordinator.last_render_at = Instant::now();
    Ok((coordinator, Terminal::new(TestBackend::new(80, 24))?))
}

/// Fold one drag gesture at `row` through the coordinator's terminal path: the
/// press that anchors and the drag that extends both defers its frame.
fn fold_drag(coordinator: &mut RuntimeCoordinator, row: u16) {
    coordinator.handle_terminal_event(TerminalEvent::Press {
        column: 5,
        row,
        shift: false,
    });
    coordinator.handle_terminal_event(TerminalEvent::Drag { column: 5, row });
}

/// The plan row the active selection's cursor sits on.
fn selection_cursor(coordinator: &RuntimeCoordinator) -> Result<usize> {
    let selection = coordinator
        .state
        .scroll
        .cell_selection
        .ok_or("a drag must leave a selection")?;
    Ok(selection.cursor.plan_row)
}

// endregion: --- Test Support
