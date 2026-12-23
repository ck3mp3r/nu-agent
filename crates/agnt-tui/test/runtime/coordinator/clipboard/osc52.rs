//! The OSC 52 target: the escape written on the loop task, and the failure it
//! reports on the status line.

use super::*;

/// WHEN the yank runs in Auto mode inside tmux, THE OSC 52 escape SHALL reach the
/// output handle inside the flush, on the loop task, with no blocking copy and no
/// failure on the status line.
#[test]
fn test_runtime_coordinator_osc52_copy_writes_the_escape_on_the_loop_task() -> Result<()> {
    // -- Setup & Fixtures: a coordinator routed through OSC 52 for a tmux session.
    let mut coordinator = RuntimeCoordinator::new(80, 24, None);
    coordinator.clipboard_target = ClipboardTarget::Osc52 {
        frame: Osc52Frame::Tmux,
        out: ok_escape_writer,
    };
    coordinator
        .state
        .input
        .set_clipboard_request("row one".to_string());

    // -- Exec
    coordinator.flush_clipboard_request();

    // -- Check: the framed escape was written by the flush itself.
    assert!(
        escape_recorded(&osc52_sequence("row one", Osc52Frame::Tmux)),
        "the flush must write the tmux-framed escape"
    );
    assert!(
        coordinator.clipboard_copy.is_none(),
        "an OSC 52 escape needs no blocking handle"
    );
    assert!(
        coordinator.state.status.message.status_line().is_empty(),
        "a written copy leaves the status line alone, got: {:?}",
        coordinator.state.status.message.status_line()
    );
    Ok(())
}

/// WHEN the OSC 52 output refuses the escape, THE status line SHALL report the
/// failure and THE loop SHALL owe a repaint.
#[test]
fn test_runtime_coordinator_osc52_failure_sets_the_status_message() -> Result<()> {
    // -- Setup & Fixtures: the frame already delivered, then a failing handle.
    let mut coordinator = RuntimeCoordinator::new(80, 24, None);
    coordinator.clipboard_target = ClipboardTarget::Osc52 {
        frame: Osc52Frame::Plain,
        out: failing_escape_writer,
    };
    coordinator.pending_frame = None;
    coordinator
        .state
        .input
        .set_clipboard_request("row two".to_string());

    // -- Exec
    coordinator.flush_clipboard_request();

    // -- Check
    assert_eq!(
        coordinator.state.status.message.status_line(),
        "Clipboard copy failed: no terminal output"
    );
    assert!(
        escape_recorded(&osc52_sequence("row two", Osc52Frame::Plain)),
        "the failing write names the escape it attempted"
    );
    assert!(
        coordinator.pending_frame.is_some(),
        "a failed copy owes a repaint"
    );
    assert!(coordinator.clipboard_copy.is_none());
    Ok(())
}
