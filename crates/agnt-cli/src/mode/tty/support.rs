//! The mode's small shared helpers: the pane's content width and the two
//! cooperative-cancel primitives.

use agnt_runtime::bus::{CancelEvent, CancelTx};

use crate::mode::log_surface::columns;

// region:    --- Support

/// The columns a transcript row is planned at: the pane this surface paints in, less
/// the side margin the pane keeps and the columns it reserves on the right.
///
/// The loop's chrome is composed at the same pane, so a row planned here stands under
/// the margin the rest of the pane keeps.
pub(crate) fn content_columns(is_terminal: bool) -> usize {
    let columns = u16::try_from(columns(is_terminal)).unwrap_or(u16::MAX);
    usize::from(agnt_tty::transcript_view::content_columns(columns))
}

/// Publish the one cooperative cancel signal on the bus.
///
/// Every cancel source this surface observes — SIGINT and an A2A task cancel —
/// converges here: the executor's cancel arm turns the signal into the turn-end
/// bracket, so this surface only speaks the signal.
pub(crate) async fn request_cancel(cancel: &CancelTx) {
    let _ = cancel.send(CancelEvent::Requested).await;
}

/// Await the next task-cancel id, or never complete when no channel is bound.
///
/// Returns `None` when the channel is present but closed, and releases the
/// receiver so a caller selecting over this future does not spin on a closed
/// channel.
pub(crate) async fn next_task_cancel(
    rx: &mut Option<tokio::sync::mpsc::UnboundedReceiver<String>>,
) -> Option<String> {
    match rx {
        Some(inner) => {
            let received = inner.recv().await;
            if received.is_none() {
                *rx = None;
            }
            received
        }
        None => std::future::pending().await,
    }
}

// endregion: --- Support
