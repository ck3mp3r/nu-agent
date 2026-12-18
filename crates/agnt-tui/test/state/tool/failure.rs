use super::*;

// ---------------------------------------------------------------------------
// A failed or cancelled settle: the glyph, and the card the gate set
// ---------------------------------------------------------------------------

/// WHEN a tool's own script reports the failure, THE tool entry SHALL draw no
/// body of its own: the row keeps the failure glyph and the card the gate record
/// set under it, and the sentence rides the record the TTY and the ACP client
/// read. The plugin's result text is the flattened sentence, never the
/// `{result, display}` record a success answers, so the drawer derives no body
/// from it.
#[test]
fn failed_settle_keeps_its_card_and_draws_no_body() -> Result<()> {
    // -- Setup & Fixtures: the tool's own sentence behind the source its gate
    // card carries.
    let mut state = AppState::default();
    let arguments = r#"{"kind":"stateDiagram-v2","source":"stateDiagram-v2\n  [*] --> Idle"}"#;
    let sentence = "cannot render: stateDiagram-v2";
    reduce_ui(&mut state, started("render_mermaid", arguments));
    fold_record(
        &mut state,
        SessionRecord::Permission(permission_requested(
            tool_call("render_mermaid", arguments),
            Some("stateDiagram-v2\n  [*] --> Idle"),
        )),
    );

    // -- Exec
    reduce_ui(
        &mut state,
        completed_with(
            "render_mermaid",
            agnt_runtime::tools::handler::ToolSource::Closure,
            arguments,
            ToolOutcome::Failed {
                text: sentence.to_string(),
                error: ErrorRecord {
                    kind: ToolErrorKind::ToolResultError,
                    message: sentence.to_string(),
                    details: None,
                },
            },
        ),
    );

    // -- Check: the row is failed, it draws no body, and its card stays.
    assert_eq!(state.transcript.len(), 1, "one entry per call");
    let tool = tool_entry_at(&state, 0)?;
    assert_eq!(tool.status, ItemStatus::Failed);
    assert!(
        tool.result.is_none(),
        "a failed settle draws no body of its own"
    );
    let preview = tool.preview.as_ref().ok_or("the card stays on the row")?;
    assert!(display_lines(preview).contains("stateDiagram-v2"));
    Ok(())
}

/// WHEN a call settles as `Cancelled`, THE tool entry SHALL keep today's
/// rendering: the cancelled glyph, its card, and no body of its own. The reason
/// rides the record the TTY and ACP read; the row's content slot stays the
/// producer's card, which is the thing a denial most needs to show.
#[test]
fn cancelled_settle_keeps_its_card_and_draws_no_body() -> Result<()> {
    // -- Setup & Fixtures: the executor's not-run pair for a call a stop left
    // undispatched, behind the gate card the call would have run.
    let mut state = AppState::default();
    let arguments = r#"{"command":"ls"}"#;
    let message = agnt_runtime::hook::chain::CANCELLED_DISPATCH_MESSAGE;
    reduce_ui(&mut state, started("nu", arguments));
    fold_record(
        &mut state,
        SessionRecord::Permission(permission_requested(tool_call("nu", arguments), Some("ls"))),
    );

    // -- Exec
    reduce_ui(
        &mut state,
        completed_with(
            "nu",
            agnt_runtime::tools::handler::ToolSource::Builtin,
            arguments,
            ToolOutcome::Cancelled {
                text: String::new(),
                error: ErrorRecord {
                    kind: ToolErrorKind::Cancelled,
                    message: message.to_string(),
                    details: None,
                },
            },
        ),
    );

    // -- Check: the row is cancelled, it draws no body, and its card stays.
    assert_eq!(state.transcript.len(), 1, "one entry per call");
    let tool = tool_entry_at(&state, 0)?;
    assert_eq!(tool.status, ItemStatus::Cancelled);
    assert!(
        tool.result.is_none(),
        "a cancelled settle draws no body of its own"
    );
    let preview = tool.preview.as_ref().ok_or("the card stays on the row")?;
    assert!(display_lines(preview).contains("ls"));
    Ok(())
}
