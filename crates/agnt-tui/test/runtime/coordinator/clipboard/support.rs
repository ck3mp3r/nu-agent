//! Shared fixtures for the clipboard test modules: the recording writers, the
//! escape counters, and the fold that settles a blocking copy.

pub(super) use std::time::Duration;

pub(super) use crate::interaction::input::TerminalEvent;
pub(super) use crate::runtime::RuntimeCoordinator;
pub(super) use crate::runtime::coordinator::clipboard::{
    ClipboardRoute, ClipboardTarget, Osc52Frame, base64_encode, clipboard_holds, osc52_sequence,
    resolve_clipboard_route, select_clipboard_route,
};
pub(super) use ratatui::layout::Rect;

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The texts the fake pasteboard writers received. Every test asserts on its own
/// payload, so parallel tests cannot interfere.
static RECORDED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The escapes the fake OSC 52 handles received.
static ESCAPES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn record(text: &str) {
    let mut recorded = RECORDED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    recorded.push(text.to_string());
}

pub(super) fn recorded(text: &str) -> bool {
    let recorded = RECORDED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    recorded.iter().any(|seen| seen == text)
}

fn record_escape(escape: &str) {
    let mut recorded = ESCAPES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    recorded.push(escape.to_string());
}

pub(super) fn escape_recorded(escape: &str) -> bool {
    let recorded = ESCAPES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    recorded.iter().any(|seen| seen == escape)
}

/// How many times the fake escapes recorded exactly `escape`.
pub(super) fn escape_count(escape: &str) -> usize {
    let recorded = ESCAPES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    recorded
        .iter()
        .filter(|seen| seen.as_str() == escape)
        .count()
}

pub(super) fn ok_writer(text: &str) -> core::result::Result<(), String> {
    record(text);
    Ok(())
}

pub(super) fn failing_writer(text: &str) -> core::result::Result<(), String> {
    record(text);
    Err("pasteboard unavailable".to_string())
}

/// A writer slow enough that the next flush still sees the copy in flight.
pub(super) fn slow_writer(text: &str) -> core::result::Result<(), String> {
    std::thread::sleep(Duration::from_millis(50));
    record(text);
    Ok(())
}

pub(super) fn ok_escape_writer(escape: &str) -> core::result::Result<(), String> {
    record_escape(escape);
    Ok(())
}

pub(super) fn failing_escape_writer(escape: &str) -> core::result::Result<(), String> {
    record_escape(escape);
    Err("no terminal output".to_string())
}

pub(super) fn copy_pending(coordinator: &RuntimeCoordinator) -> bool {
    coordinator.clipboard_copy.is_some()
}

/// Fold the copy the coordinator holds until it lands. Returns whether the fold
/// changed the rendered state. The blocking writer needs real time, so the wait
/// is bounded in wall-clock terms, not yields.
pub(super) async fn settle_copy(
    coordinator: &mut RuntimeCoordinator,
) -> core::result::Result<bool, String> {
    for _ in 0..250 {
        if !copy_pending(coordinator) {
            return Ok(false);
        }
        let changed = coordinator.poll_clipboard_outcome().await;
        if !copy_pending(coordinator) {
            return Ok(changed);
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    Err("the copy outcome must land within half a second".to_string())
}
