//! Frame pacing: which pending frame may paint on the pass that raised it.
//!
//! A state change is not throttled — the fold already re-measured what it moved,
//! so deferring the frame delivers a whole-window reflow late. The frame interval
//! stays on the clock-only frame, whose patch is cheap.

use super::*;

use crate::runtime::frame_timing::FrameKind;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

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
    coordinator.render_if_needed(&mut live)?;

    // -- Check
    assert_eq!(coordinator.pending_frame, None);
    assert_eq!(coordinator.frame_timing().frames_painted(), 1);

    // -- Exec & Check: a second step inside the new interval waits again.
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
