//! The pasteboard target: the blocking write, the one copy in flight, and the
//! failure the loop reports.

use super::*;

/// WHEN a copy fails, THE coordinator SHALL set the failure status message once
/// the tick folds the outcome, and SHALL NOT set it before the outcome lands.
#[tokio::test]
async fn test_runtime_coordinator_clipboard_failure_sets_the_status_message() -> Result<()> {
    // -- Setup & Fixtures
    let mut coordinator = RuntimeCoordinator::new(80, 24, None);
    coordinator.clipboard_target = ClipboardTarget::Pasteboard(failing_writer);
    coordinator
        .state
        .input
        .set_clipboard_request("failure-payload".to_string());

    // -- Exec
    coordinator.flush_clipboard_request();
    let failed_before_fold = coordinator.state.status.message.status_line().to_string();
    let _ = settle_copy(&mut coordinator).await?;

    // -- Check
    assert!(
        failed_before_fold.is_empty(),
        "the loop task must not report before the outcome is folded, got: {failed_before_fold:?}"
    );
    assert_eq!(
        coordinator.state.status.message.status_line(),
        "Clipboard copy failed: pasteboard unavailable"
    );
    assert!(
        recorded("failure-payload"),
        "the writer must receive the text"
    );
    Ok(())
}

/// WHEN a copy succeeds, THE coordinator SHALL NOT set a status message.
#[tokio::test]
async fn test_runtime_coordinator_clipboard_success_sets_no_message() -> Result<()> {
    // -- Setup & Fixtures
    let mut coordinator = RuntimeCoordinator::new(80, 24, None);
    coordinator.clipboard_target = ClipboardTarget::Pasteboard(ok_writer);
    coordinator
        .state
        .input
        .set_clipboard_request("success-payload".to_string());

    // -- Exec
    coordinator.flush_clipboard_request();
    let changed = settle_copy(&mut coordinator).await?;

    // -- Check
    assert!(!changed, "a successful copy changes nothing on screen");
    assert!(
        coordinator.state.status.message.status_line().is_empty(),
        "a successful copy must not set a message, got: {:?}",
        coordinator.state.status.message.status_line()
    );
    assert!(
        recorded("success-payload"),
        "the writer must receive the text"
    );
    Ok(())
}

/// WHILE a copy is in flight, THE request set meanwhile SHALL stay pending, and
/// THE loop SHALL start it only after the in-flight outcome is folded.
#[tokio::test]
async fn test_runtime_coordinator_clipboard_keeps_one_copy_in_flight() -> Result<()> {
    // -- Setup & Fixtures
    let mut coordinator = RuntimeCoordinator::new(80, 24, None);
    coordinator.clipboard_target = ClipboardTarget::Pasteboard(slow_writer);
    coordinator
        .state
        .input
        .set_clipboard_request("first-payload".to_string());

    // -- Exec: start one copy, then ask for another while it runs.
    coordinator.flush_clipboard_request();
    coordinator
        .state
        .input
        .set_clipboard_request("second-payload".to_string());
    coordinator.flush_clipboard_request();

    // -- Check: the second request is still pending, not sent.
    assert_eq!(
        coordinator.state.input.take_clipboard_request(),
        Some("second-payload".to_string()),
        "a request set during an in-flight copy must stay pending"
    );

    // -- Exec: fold the first outcome, then flush the pending request again.
    let _ = settle_copy(&mut coordinator).await?;
    coordinator
        .state
        .input
        .set_clipboard_request("third-payload".to_string());
    coordinator.flush_clipboard_request();
    let _ = settle_copy(&mut coordinator).await?;

    // -- Check
    assert!(
        recorded("first-payload"),
        "the first copy must reach the writer"
    );
    assert!(
        recorded("third-payload"),
        "the next copy must start after the fold"
    );
    Ok(())
}
