use super::*;

// --- tool_success rehydration tests ---

/// A call whose stored result carried no error flag rehydrates as a success —
/// the verdict flag decides the status, whatever the output text looks like.
#[test]
fn hydrate_unflagged_tool_results_rehydrate_as_success() -> Result<()> {
    // -- Setup & Fixtures
    // (name, call id, result text)
    let cases: Vec<(&str, &str, &str)> = vec![
        (
            "toolset error text",
            "call_fail_1",
            "Toolset error: command exited with code 1",
        ),
        ("plain success text", "call_ok_1", "file contents here"),
        ("permission denied text", "call_perm_1", "Permission denied"),
        (
            "doom loop text",
            "call_doom_1",
            "Doom loop detected: 'nu' called 5 times with identical arguments",
        ),
        (
            "tool quote text",
            "call_quote_1",
            "Tool 'nonexistent' is not available.",
        ),
        (
            "enriched denial text",
            "call_denial_1",
            "Permission denied by rule 'global:*' (scope: global)",
        ),
        (
            "unmatched failure text",
            "call_unmatched_1",
            "read failed: No such file or directory (os error 2)",
        ),
    ];

    // -- Exec & Check
    for (name, call_id, text) in cases {
        let entries = tool_call_entries(call_id, text, false)?;
        let records = hydrate(&entries);
        assert_eq!(
            outcomes(&records).first().map(|outcome| outcome.status()),
            Some(ToolStatus::Success),
            "{name}: unflagged calls must rehydrate as success — the verdict flag decides"
        );
    }
    Ok(())
}

// --- multi-call display pairing tests ---

/// A display-yielding result pairs with its own call: with calls [A, B, C] in
/// one assistant message, each call keeps its place and its own identity.
#[test]
fn hydrate_multi_call_turn_pairs_display_with_owning_call() -> Result<()> {
    // -- Setup & Fixtures
    let entries = multi_call_entries(&[
        ("call_nu_a", "nu", json!({"command": "ls"})),
        ("call_get_b", "c5t__get_task", json!({"task_id": "b"})),
        ("call_get_c", "c5t__get_task", json!({"task_id": "c"})),
    ])?;

    // -- Exec
    let records = hydrate(&entries);

    // -- Check: one row per call, in call order. The display is derived by the
    // surface from each row's data, so the log carries no display rows.
    assert_eq!(
        row_kinds(&records),
        vec!["tool", "tool", "tool"],
        "the nu call keeps its place ahead of the get_task rows"
    );
    assert_eq!(
        call_names(&records),
        vec!["nu", "c5t__get_task", "c5t__get_task"]
    );

    Ok(())
}

/// Every display-yielding call in one assistant message keeps its own identity,
/// in call order.
#[test]
fn hydrate_multi_call_turn_interleaves_every_display() -> Result<()> {
    // -- Setup & Fixtures
    let entries = multi_call_entries(&[
        ("call_nu_a", "nu", json!({"command": "ls"})),
        ("call_nu_b", "nu", json!({"command": "pwd"})),
        ("call_nu_c", "nu", json!({"command": "date"})),
    ])?;

    // -- Exec
    let records = hydrate(&entries);

    // -- Check: one row per call, in call order. The log carries data; the
    // surface derives each display from the call it belongs to.
    assert_eq!(
        row_kinds(&records),
        vec!["tool", "tool", "tool"],
        "one row per call, in call order"
    );
    assert_eq!(
        call_names(&records),
        vec!["nu", "nu", "nu"],
        "every call keeps its own identity"
    );
    let arguments: Vec<&str> = started_calls(&records)
        .iter()
        .map(|call| call.arguments.as_str())
        .collect();
    assert_eq!(
        arguments,
        vec![
            r#"{"command":"ls"}"#,
            r#"{"command":"pwd"}"#,
            r#"{"command":"date"}"#
        ],
        "each call keeps its own arguments"
    );

    Ok(())
}

/// A ToolResult whose call id has no matching ToolCall yields no row. The
/// payload embeds a valid `display` object so the pin bites: a regression that
/// derives and emits a display for an orphan result would otherwise pass this
/// test vacuously.
#[test]
fn hydrate_orphan_tool_result_emits_no_display() -> Result<()> {
    // -- Setup & Fixtures
    let entries = vec![Message::User {
        content: vec![UserContent::ToolResult(ToolResult {
            call: CallId::from_wire("call_orphan"),
            name: ToolName::new("nu")?,
            content: vec![ToolResultContent::Text(Text::new(
                json!({
                    "stdout": "",
                    "stderr": "",
                    "exit_code": 0,
                    "display": {
                        "sections": [{
                            "kind": "plain",
                            "content": "orphan display"
                        }]
                    }
                })
                .to_string(),
            ))],
            is_error: false,
        })],
    }];

    // -- Exec
    let records = hydrate(&entries);

    // -- Check
    assert!(
        records.is_empty(),
        "an orphan result must emit no row, got: {records:?}"
    );

    Ok(())
}

/// A persisted verdict flag decides the status, regardless of the output text.
#[test]
fn hydrate_flagged_tool_results_use_persisted_verdict() -> Result<()> {
    // -- Case 1: is_error=false wins over failure-shaped text
    let entries = tool_call_entries(
        "call_flag_ok_1",
        "Tool 'nonexistent' is not available.",
        false,
    )?;
    let records = hydrate(&entries);
    assert_eq!(
        row_kinds(&records),
        vec!["tool"],
        "the flag must not change the row count"
    );
    assert_eq!(
        outcomes(&records).first().map(|outcome| outcome.status()),
        Some(ToolStatus::Success),
        "a stored success flag must win over the `Tool '` text"
    );

    // -- Case 2: is_error=true rehydrates as failure
    let entries = tool_call_entries(
        "call_flag_fail_1",
        "read failed: No such file or directory (os error 2)",
        true,
    )?;
    let records = hydrate(&entries);
    assert_eq!(row_kinds(&records), vec!["tool"]);
    assert_eq!(
        outcomes(&records).first().map(|outcome| outcome.status()),
        Some(ToolStatus::Failed),
        "a stored failure flag must rehydrate as failure"
    );

    Ok(())
}

// -- Test Support

/// Build [assistant with one ToolCall per `calls` entry, user with one
/// ToolResult per entry]. Every result text is a JSON object, so the
/// result-sourced display path is reachable for each call.
fn multi_call_entries(calls: &[(&str, &str, serde_json::Value)]) -> Result<Vec<Message>> {
    let tool_calls = calls
        .iter()
        .map(|(call_id, tool_name, arguments)| {
            Ok(AssistantContent::ToolCall(ToolCall::new(
                CallId::from_wire(*call_id),
                ToolFunction::new(ToolName::new(*tool_name)?, arguments.clone()),
            )))
        })
        .collect::<Result<Vec<_>>>()?;
    let tool_results = calls
        .iter()
        .map(|(call_id, tool_name, _)| {
            Ok(UserContent::ToolResult(ToolResult {
                call: CallId::from_wire(*call_id),
                name: ToolName::new(*tool_name)?,
                content: vec![ToolResultContent::Text(Text::new(
                    json!({"stdout": "", "stderr": "", "exit_code": 0}).to_string(),
                ))],
                is_error: false,
            }))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(vec![
        Message::Assistant(AssistantMessage::new(tool_calls)),
        Message::User {
            content: tool_results,
        },
    ])
}
