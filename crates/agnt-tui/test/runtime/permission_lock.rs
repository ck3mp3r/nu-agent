//! Permission-card keys under the input lock, exercised through the real
//! insert-mode key path so the textarea is observable.

use super::*;

/// A card key approves the card while the turn holds the input lock, and a
/// non-card Char key leaves the textarea untouched.
#[test]
fn coordinator_permission_card_keys_bypass_input_lock() -> Result<()> {
    // -- Setup & Fixtures: locked, card up, seeded textarea.
    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));
    coordinator.state.input_locked = true;
    coordinator.textarea.insert_str("seeded");
    coordinator
        .state
        .permission
        .open_prompt("ask-0000000000000001");

    // -- Exec: a non-card Char key.
    coordinator.handle_terminal_event(TerminalEvent::Key(TerminalKey::Char('x')));

    // -- Check: no decision, card open, textarea unchanged.
    assert!(coordinator.state.permission.has_prompt());
    assert!(
        coordinator
            .state
            .permission
            .take_next_submission()
            .is_none(),
        "a non-card key must not submit a permission decision"
    );
    assert_eq!(coordinator.textarea.lines().join("\n"), "seeded");

    // -- Exec: the approval key.
    coordinator.handle_terminal_event(TerminalEvent::Key(TerminalKey::Char('a')));

    // -- Check: the card is approved and the textarea is still untouched.
    assert!(!coordinator.state.permission.has_prompt());
    let submission = coordinator
        .state
        .permission
        .take_next_submission()
        .ok_or("should have permission submission")?;
    assert_eq!(submission.decision, PermissionDecision::AllowOnce);
    assert_eq!(coordinator.textarea.lines().join("\n"), "seeded");
    Ok(())
}

/// WHEN a permission request opens a card, THEN the composer SHALL paint one
/// content row — the decision keys — and SHALL NOT carry the request's summary
/// anywhere, inside the plain input frame.
#[tokio::test]
async fn permission_card_renders_one_decision_row_without_the_summary() -> Result<()> {
    // -- Setup & Fixtures: a live gate request carrying a serialized command.
    const SUMMARY: &str = "{\"command\":\"rm -rf build\"}";
    let mut driver = RenderLoopDriver::new(120, 30);
    let request_id =
        agnt_runtime::protocol::events::RequestId::from_minted("perm-0000000000000031");
    let record = agnt_runtime::protocol::events::PermissionRecord::Requested {
        request_id: request_id.clone(),
        call: agnt_runtime::protocol::events::ToolCall::new(
            agnt_render::transcript::ir::ToolName("nu".to_string()),
            agnt_runtime::tools::handler::ToolSource::Builtin,
            SUMMARY,
        ),
        rule_identity: "nu:ask".to_string(),
        scope: "call".to_string(),
        pattern: "*".to_string(),
        target_field: None,
        mode: None,
        summary: SUMMARY.to_string(),
        shows_preview: false,
        preview: None,
    };

    // -- Exec
    driver
        .advance_with_frame(&[DriveEvent::Permission(Box::new(record))])
        .await?;

    // -- Check: the card fills the composer's frame on one row.
    let text = driver.buffer_text();
    let rows: Vec<&str> = text.lines().collect();
    let decisions = rows
        .iter()
        .rposition(|row| row.contains("[a] allow once  [A] allow always  [d] deny"))
        .ok_or("should render the decision keys")?;
    let top = decisions
        .checked_sub(1)
        .and_then(|row| rows.get(row))
        .ok_or("should render the frame above the decision row")?;
    assert!(
        top.contains('╭'),
        "the decision keys must open the input frame's content: {top:?}"
    );
    let bottom = rows
        .get(decisions + 1)
        .ok_or("should render the frame under the decision row")?;
    assert!(
        bottom.contains('╰'),
        "the decision keys must close the input frame: {bottom:?}"
    );

    // -- Check: no composer row carries the request's serialized command.
    let card_rows = &rows[decisions - 1..=decisions + 1];
    assert!(
        card_rows.iter().all(|row| !row.contains(SUMMARY)),
        "the composer card must not show the summary: {card_rows:?}"
    );
    assert!(
        driver.state().permission.has_prompt(),
        "the ask's card stays open while the keys wait"
    );
    Ok(())
}

/// A paste while the turn holds the input lock and no card is up is dropped:
/// the textarea keeps its seeded content, matching the typed-key path where a
/// Char key is consumed without a textarea write.
#[test]
fn coordinator_paste_dropped_while_input_locked_without_card() -> Result<()> {
    // -- Setup & Fixtures: locked, no card, seeded textarea.
    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));
    coordinator.state.input_locked = true;
    coordinator.textarea.insert_str("seeded");
    assert!(!coordinator.state.permission.has_prompt());

    // -- Exec
    coordinator.handle_terminal_event(TerminalEvent::Paste("pasted".to_string()));

    // -- Check: the textarea is untouched and no card appeared.
    assert_eq!(coordinator.textarea.lines().join("\n"), "seeded");
    assert!(!coordinator.state.permission.has_prompt());
    Ok(())
}

/// A paste while a permission card is up is dropped: the textarea keeps its
/// seeded content and the card submits no decision, matching the typed-key
/// path where the card owns every key.
#[test]
fn coordinator_paste_dropped_while_permission_card_up() -> Result<()> {
    // -- Setup & Fixtures: unlocked, card up, seeded textarea.
    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));
    coordinator.textarea.insert_str("seeded");
    coordinator
        .state
        .permission
        .open_prompt("ask-0000000000000002");

    // -- Exec
    coordinator.handle_terminal_event(TerminalEvent::Paste("pasted".to_string()));

    // -- Check: the textarea is untouched, the card stays up, no decision.
    assert_eq!(coordinator.textarea.lines().join("\n"), "seeded");
    assert!(coordinator.state.permission.has_prompt());
    assert!(
        coordinator
            .state
            .permission
            .take_next_submission()
            .is_none(),
        "a paste must not submit a permission decision"
    );
    Ok(())
}
