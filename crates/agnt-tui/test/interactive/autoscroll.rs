//! The autoscroll tick on the loop's clock: a held pointer that rests outside the
//! transcript's rows scrolls the pane and extends the selection every 30 ms, one
//! row just outside the edge up to five far out, and the timer stops on release and
//! on re-entry (Q15, Q17, Q18, Q20).

use super::*;

use agnt_render::transcript::entry::{MessageEntry, TranscriptEntry};
use agnt_render::transcript::ir::MessageRole;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

// region:    --- Test Support

/// The frame the loop paints, and the user lines the fixture pushes: each takes
/// three planned rows, sixty together, so the pane has room to scroll.
const COLUMNS: u16 = 40;
const ROWS: u16 = 24;
const LINES: usize = 20;
/// A row well below the transcript pane the frame's layout gives: any bottom edge
/// the layout picks leaves the tick at its fastest step.
const FAR_BELOW: u16 = 30;

/// One autoscroll tick, the cadence the coordinator arms.
const TICK: Duration = Duration::from_millis(30);

/// A coordinator over a transcript taller than its pane.
fn autoscroll_coordinator() -> Result<RuntimeCoordinator> {
    let mut coordinator = RuntimeCoordinator::new(COLUMNS, ROWS, Some(false));
    for index in 0..LINES {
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
    coordinator
        .state
        .transcript
        .rebuild_memo(usize::from(COLUMNS - 2));
    coordinator.state.scroll.total_visual_rows = coordinator.state.transcript.total_visual_rows();
    Ok(coordinator)
}

/// A terminal the loop paints into: the test backend stands in for the crossterm
/// one, and its construction cannot fail.
fn test_terminal() -> Terminal<TestBackend> {
    match Terminal::new(TestBackend::new(COLUMNS, ROWS)) {
        Ok(terminal) => terminal,
        Err(never) => match never {},
    }
}

/// Advance the paused clock one autoscroll tick and let the loop fold it.
async fn advance_tick() {
    tokio::time::advance(TICK).await;
    tokio::task::yield_now().await;
    tokio::task::yield_now().await;
}

// endregion: --- Test Support

/// WHEN the left button is held with the pointer below the pane, THEN the loop wakes
/// on the autoscroll tick, scrolls the pane and extends the selection (Q15, Q17, Q20).
#[tokio::test(start_paused = true)]
async fn test_render_loop_autoscrolls_while_the_pointer_stays_outside() -> Result<()> {
    // -- Setup & Fixtures: the loop over a transcript taller than its pane.
    let bus = Bus::default();
    let bus_for_loop = bus.clone();
    let mut coordinator = autoscroll_coordinator()?;
    let cancel_controller = CancelController::default();
    let (event_tx, _event_rx) = mpsc::channel::<OrchestratorEvent>(64);
    let (terminal_tx, terminal_rx) = mpsc::channel::<TerminalInput>(64);
    let (_branch_tx, branch_rx) = mpsc::channel::<()>(8);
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

    // -- Exec: a press inside the pane, then a drag well below its last row.
    terminal_tx
        .send(stamped(TerminalEvent::Press {
            column: 5,
            row: 1,
            shift: false,
        }))
        .await
        .map_err(|_| "should send the press")?;
    tokio::task::yield_now().await;
    terminal_tx
        .send(stamped(TerminalEvent::Drag {
            column: 5,
            row: FAR_BELOW,
        }))
        .await
        .map_err(|_| "should send the drag")?;
    tokio::task::yield_now().await;

    // -- Exec: the clock passes the tick the drag armed.
    advance_tick().await;
    drop(terminal_tx);
    let coordinator = tokio::time::timeout(Duration::from_secs(1), loop_handle)
        .await
        .map_err(|_| "the loop must exit when the terminal channel closes")?
        .map_err(|err| format!("the loop task must not panic: {err}"))?;

    // -- Check: the loop woke on the tick and scrolled the pane, and the timer stays
    // armed while the pointer is still held outside.
    assert!(
        coordinator.state.scroll.scroll_offset > 0,
        "the autoscroll tick scrolled the pane: {}",
        coordinator.state.scroll.scroll_offset
    );
    assert!(
        coordinator.autoscroll_due.is_some(),
        "the timer stays armed while the pointer is outside"
    );

    // -- Check: the selection reached the pane's edge rows, in the pointer's column
    // inside the pane.
    let selection = coordinator
        .state
        .scroll
        .cell_selection
        .ok_or("the ticks extend the selection")?;
    assert!(
        selection.cursor.plan_row > 1,
        "the ticks carried the cursor below the pressed row: {}",
        selection.cursor.plan_row
    );
    let area = coordinator.state.scroll.transcript_area;
    assert_eq!(
        selection.cursor.column,
        usize::from(5u16.saturating_sub(area.x)),
        "the pointer's column inside the pane"
    );
    Ok(())
}

/// WHEN the button releases, THEN the timer stops and no tick follows (Q18).
#[tokio::test(start_paused = true)]
async fn test_render_loop_autoscroll_stops_on_release() -> Result<()> {
    // -- Setup & Fixtures: the loop over a transcript taller than its pane.
    let bus = Bus::default();
    let bus_for_loop = bus.clone();
    let mut coordinator = autoscroll_coordinator()?;
    let cancel_controller = CancelController::default();
    let (event_tx, _event_rx) = mpsc::channel::<OrchestratorEvent>(64);
    let (terminal_tx, terminal_rx) = mpsc::channel::<TerminalInput>(64);
    let (_branch_tx, branch_rx) = mpsc::channel::<()>(8);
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

    // -- Exec: a press, a drag below the pane, and the release before any tick lands.
    for event in [
        TerminalEvent::Press {
            column: 5,
            row: 1,
            shift: false,
        },
        TerminalEvent::Drag {
            column: 5,
            row: FAR_BELOW,
        },
        TerminalEvent::Release {
            column: 5,
            row: FAR_BELOW,
        },
    ] {
        terminal_tx
            .send(stamped(event))
            .await
            .map_err(|_| "should send the gesture")?;
        tokio::task::yield_now().await;
    }

    // -- Exec: the clock runs on well past the tick the drag armed.
    for _ in 0..10 {
        advance_tick().await;
    }
    drop(terminal_tx);
    let coordinator = tokio::time::timeout(Duration::from_secs(1), loop_handle)
        .await
        .map_err(|_| "the loop must exit when the terminal channel closes")?
        .map_err(|err| format!("the loop task must not panic: {err}"))?;

    // -- Check: the release left the timer disarmed, so no tick follows it. The
    // pane never scrolled past its last row.
    assert_eq!(coordinator.autoscroll_due, None, "the timer is stopped");
    assert!(
        coordinator.state.scroll.scroll_offset <= coordinator.state.scroll.max_scroll,
        "the ticks ran to the pane's last row and stopped there: {}",
        coordinator.state.scroll.scroll_offset
    );
    Ok(())
}

/// WHEN the pointer comes back into the transcript, THEN the timer stops and drag
/// steps resume (Q18).
#[tokio::test(start_paused = true)]
async fn test_render_loop_autoscroll_stops_on_reentry() -> Result<()> {
    // -- Setup & Fixtures: the loop over a transcript taller than its pane.
    let bus = Bus::default();
    let bus_for_loop = bus.clone();
    let mut coordinator = autoscroll_coordinator()?;
    let cancel_controller = CancelController::default();
    let (event_tx, _event_rx) = mpsc::channel::<OrchestratorEvent>(64);
    let (terminal_tx, terminal_rx) = mpsc::channel::<TerminalInput>(64);
    let (_branch_tx, branch_rx) = mpsc::channel::<()>(8);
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

    // -- Exec: a press, a drag below the pane, a tick, then a drag back inside.
    terminal_tx
        .send(stamped(TerminalEvent::Press {
            column: 5,
            row: 1,
            shift: false,
        }))
        .await
        .map_err(|_| "should send the press")?;
    tokio::task::yield_now().await;
    terminal_tx
        .send(stamped(TerminalEvent::Drag {
            column: 5,
            row: FAR_BELOW,
        }))
        .await
        .map_err(|_| "should send the drag")?;
    tokio::task::yield_now().await;
    advance_tick().await;
    terminal_tx
        .send(stamped(TerminalEvent::Drag { column: 5, row: 2 }))
        .await
        .map_err(|_| "should send the re-entry drag")?;
    tokio::task::yield_now().await;

    // -- Exec: the clock runs on well past the tick the drag armed.
    for _ in 0..10 {
        advance_tick().await;
    }
    drop(terminal_tx);
    let coordinator = tokio::time::timeout(Duration::from_secs(1), loop_handle)
        .await
        .map_err(|_| "the loop must exit when the terminal channel closes")?
        .map_err(|err| format!("the loop task must not panic: {err}"))?;

    // -- Check: the re-entry stopped the timer, and the drag step inside the pane
    // extended the selection to the pointer's own column.
    assert_eq!(coordinator.autoscroll_due, None, "re-entry stops the timer");
    let selection = coordinator
        .state
        .scroll
        .cell_selection
        .ok_or("the drag steps extend the selection")?;
    let area = coordinator.state.scroll.transcript_area;
    assert_eq!(
        selection.cursor.column,
        usize::from(5u16.saturating_sub(area.x)),
        "the pointer's column inside the pane"
    );
    Ok(())
}
