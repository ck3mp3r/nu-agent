//! The drag deadline: a frame a drag fold deferred paints when the loop's
//! deadline wakes it, not on the render tick that follows it.

use super::*;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;

use agnt_render::transcript::entry::{MessageEntry, TranscriptEntry};
use agnt_render::transcript::ir::MessageRole;

// region:    --- Test Support

/// The row width the pane paints at for the coordinator's 120-column frame.
const ROW_WIDTH: usize = 118;

// endregion: --- Test Support

/// WHEN a drag fold lands inside the frame interval, THE loop SHALL defer the
/// frame and SHALL paint it when the drag deadline wakes the loop.
#[tokio::test(start_paused = true)]
async fn test_render_loop_paints_the_deferred_drag_frame_on_the_deadline() -> Result<()> {
    // -- Setup & Fixtures: a transcript the drag can select in, no frame owed yet,
    // and a frame painted just now.
    let bus = Bus::default();
    let bus_for_loop = bus.clone();
    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));
    coordinator.state.scroll.transcript_area = Rect::new(0, 0, 120, 30);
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
    // The press that anchors the selection lands before the loop runs, so the deferred
    // frame under test is the drag's alone.
    coordinator.state.reduce_terminal_event(
        &TerminalEvent::Press {
            column: 5,
            row: 2,
            shift: false,
        },
        None,
    );
    coordinator.pending_frame = None;
    coordinator.last_render_at = Instant::now();
    let cancel_controller = CancelController::default();
    let (event_tx, _event_rx) = mpsc::channel::<OrchestratorEvent>(64);
    let (terminal_tx, terminal_rx) = mpsc::channel::<TerminalInput>(64);
    let (_branch_tx, branch_rx) = mpsc::channel::<()>(8);

    // The loop owns the terminal it paints into, so the test backend is built
    // beside it and the frame counts are the loop's own reading.
    let loop_handle = tokio::spawn(async move {
        let mut terminal = test_terminal();
        let mut live = Some(&mut terminal);
        run_render_loop(
            &mut coordinator,
            &cancel_controller,
            event_tx,
            terminal_rx,
            &mut live,
            crate::interactive::RenderLoopChannels {
                branch_rx: Some(branch_rx),
                theme_persist_tx: None,
                stream: bus_for_loop.stream(),
                narration: bus_for_loop.narration(),
                control: bus_for_loop.control(),
                lifecycle: bus_for_loop.lifecycle(),
                facts: Some(bus_for_loop.facts().subscribe()),
                dispositions: bus_for_loop.dispositions(),
            },
        )
        .await;
        coordinator
    });
    tokio::task::yield_now().await;

    // -- Exec: one drag step inside the interval, folded by the loop.
    terminal_tx
        .send(stamped(TerminalEvent::Drag { column: 6, row: 4 }))
        .await
        .map_err(|_| "should send the drag")?;
    tokio::task::yield_now().await;

    // -- Exec: the drag deadline passes, and the loop wakes on it.
    tokio::time::advance(Duration::from_millis(24)).await;
    tokio::task::yield_now().await;
    drop(terminal_tx);
    let coordinator = tokio::time::timeout(Duration::from_secs(1), loop_handle)
        .await
        .map_err(|_| "the loop must exit when the terminal channel closes")?
        .map_err(|err| format!("the loop task must not panic: {err}"))?;

    // -- Check: the deferred frame painted, and the loop owes none.
    assert_eq!(
        coordinator.frame_timing().frames_painted(),
        1,
        "the deadline wake paints the deferred drag frame"
    );
    assert_eq!(
        coordinator.pending_frame, None,
        "the painted frame is consumed"
    );
    Ok(())
}

// region:    --- Test Support

/// A terminal the loop paints into: the test backend stands in for the
/// crossterm one, and its construction cannot fail.
fn test_terminal() -> Terminal<TestBackend> {
    match Terminal::new(TestBackend::new(120, 30)) {
        Ok(terminal) => terminal,
        Err(never) => match never {},
    }
}

// endregion: --- Test Support
