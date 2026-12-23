//! The mouse selection's copy on release: one request per release, the route the
//! environment selected, and the payload snapshotted before the deferred drag frame
//! paints.

use super::*;

use crate::runtime::frame_timing::FrameKind;

/// The pane a mouse-copy fixture paints into.
const COPY_COLUMNS: u16 = 40;
const COPY_ROWS: u16 = 12;

/// A coordinator over one short user line, its pane covering the whole frame:
/// columns 0 and 1 are the lane head, `qzxjkvw` sits on 2..8 of plan row 1.
fn mouse_copy_coordinator() -> Result<RuntimeCoordinator> {
    let mut coordinator = RuntimeCoordinator::new(COPY_COLUMNS, COPY_ROWS, None);
    coordinator.state.transcript.push_entry(
        agnt_render::transcript::entry::TranscriptEntry::Message(
            agnt_render::transcript::entry::MessageEntry {
                role: agnt_render::transcript::ir::MessageRole::User,
                markdown: "qzxjkvw".to_string(),
                timestamp_millis: None,
                model: None,
                agent: None,
            },
        ),
    );
    coordinator
        .state
        .transcript
        .rebuild_memo(usize::from(COPY_COLUMNS - 2));
    coordinator.state.scroll.transcript_area = Rect::new(0, 0, COPY_COLUMNS, COPY_ROWS);
    coordinator.state.scroll.total_visual_rows = coordinator.state.transcript.total_visual_rows();
    Ok(coordinator)
}

/// The payload the fixture's drag selects: the cells `2..=5` of the content row.
const COPY_PAYLOAD: &str = "qzxj";

/// The press, the drag and the release of the fixture's gesture.
fn mouse_gesture(column: u16) -> [TerminalEvent; 3] {
    [
        TerminalEvent::Press {
            column: 2,
            row: 1,
            shift: false,
        },
        TerminalEvent::Drag { column, row: 1 },
        TerminalEvent::Release { column, row: 1 },
    ]
}

/// WHEN the left button releases on a selection, THEN the reducer stages exactly one
/// clipboard request carrying the selected cells' text, and no press or drag stages
/// one (Q3).
#[test]
fn test_coordinator_mouse_release_stages_one_clipboard_request() -> Result<()> {
    // -- Setup & Fixtures: a surface over the fixture line.
    let mut coordinator = mouse_copy_coordinator()?;
    let [press, drag, release] = mouse_gesture(5);

    // -- Exec & Check: the press anchors and copies nothing.
    coordinator
        .state
        .reduce_terminal_event(&press, Some(&coordinator.cancel_controller));
    assert_eq!(
        coordinator.state.input.take_clipboard_request(),
        None,
        "a press stages no copy"
    );

    // -- Exec & Check: the drag extends and still copies nothing.
    coordinator
        .state
        .reduce_terminal_event(&drag, Some(&coordinator.cancel_controller));
    assert_eq!(
        coordinator.state.input.take_clipboard_request(),
        None,
        "a drag stages no copy"
    );

    // -- Exec: the release ends the gesture.
    coordinator
        .state
        .reduce_terminal_event(&release, Some(&coordinator.cancel_controller));

    // -- Check: one request, holding the selected cells, and nothing left behind it.
    assert_eq!(
        coordinator.state.input.take_clipboard_request(),
        Some(COPY_PAYLOAD.to_string()),
        "the release copies the cells the drag selected"
    );
    assert_eq!(
        coordinator.state.input.take_clipboard_request(),
        None,
        "exactly one request per release"
    );
    assert!(
        coordinator.state.scroll.cell_selection.is_some(),
        "the highlight stays after the copy (Q8)"
    );
    Ok(())
}

/// WHEN the release folds through the surface, THEN the copy reaches the clipboard
/// route the environment selected.
#[test]
fn test_coordinator_mouse_release_copies_through_the_clipboard_route() -> Result<()> {
    // -- Setup & Fixtures: a surface routed through OSC 52, whose write is recorded.
    let mut coordinator = mouse_copy_coordinator()?;
    coordinator.clipboard_target = ClipboardTarget::Osc52 {
        frame: Osc52Frame::Plain,
        out: ok_escape_writer,
    };

    // -- Exec: the whole gesture through the terminal-event path.
    for event in mouse_gesture(5) {
        coordinator.handle_terminal_event(event);
    }

    // -- Check: the route received the escape of the selected cells' text.
    assert!(
        escape_recorded(&osc52_sequence(COPY_PAYLOAD, Osc52Frame::Plain)),
        "the flush must write the copied cells through the route"
    );
    Ok(())
}

/// WHEN the release fold runs before the deferred drag frame paints, THEN the payload
/// is the range at release: the frame that lands later copies nothing and moves
/// nothing (Q11).
#[tokio::test(start_paused = true)]
async fn test_coordinator_mouse_release_snapshots_before_the_deferred_drag_frame() -> Result<()> {
    // -- Setup & Fixtures: a surface routed through OSC 52, inside the frame interval.
    let mut coordinator = mouse_copy_coordinator()?;
    coordinator.clipboard_target = ClipboardTarget::Osc52 {
        frame: Osc52Frame::Plain,
        out: ok_escape_writer,
    };
    coordinator.pending_frame = None;
    coordinator.last_render_at = std::time::Instant::now();
    let copied = osc52_sequence(COPY_PAYLOAD, Osc52Frame::Plain);
    let before = escape_count(&copied);
    let [press, drag, release] = mouse_gesture(5);

    // -- Exec: press, drag, and release all inside the interval, so the drag's frame
    // is still deferred when the copy lands.
    for event in [press, drag, release] {
        coordinator.handle_terminal_event(event);
    }

    // -- Check: the copy is staged before any frame painted, for the release range.
    assert_eq!(
        escape_count(&copied) - before,
        1,
        "the release copies its own cells once"
    );
    assert_eq!(
        coordinator.frame_timing().frames_painted(),
        0,
        "precondition: the deferred drag frame has not painted yet"
    );
    assert_eq!(
        coordinator.pending_frame,
        Some(FrameKind::Recomposed),
        "precondition: the drag frame still waits on its deadline"
    );

    // -- Exec: the deadline passes and the deferred frame paints.
    tokio::time::advance(Duration::from_millis(24)).await;
    let mut terminal =
        ratatui::Terminal::new(ratatui::backend::TestBackend::new(COPY_COLUMNS, COPY_ROWS))?;
    let mut live = Some(&mut terminal);
    coordinator.render_if_needed(&mut live)?;

    // -- Check: the frame painted, the payload stayed the release's, and no second
    // copy was staged by the paint.
    assert_eq!(coordinator.frame_timing().frames_painted(), 1);
    assert_eq!(
        escape_count(&copied) - before,
        1,
        "the paint stages no second copy"
    );
    let selection = coordinator
        .state
        .scroll
        .cell_selection
        .ok_or("the selection stays after the copy")?;
    assert_eq!(selection.cursor.plan_row, 1);
    assert_eq!(selection.cursor.column, 5, "the cursor is the release cell");
    Ok(())
}
