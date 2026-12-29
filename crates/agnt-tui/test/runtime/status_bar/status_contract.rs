use super::*;

/// The clap dump an MCP server writes when its command line is wrong: three
/// stacked blocks that a status row must never inherit.
const CLAP_STARTUP_DUMP: &str = "error: unexpected argument '--add-paths' found\n\n  tip: a similar argument exists: \
     '--add-path'\n\nUsage: nu-mcp --add-path <ADD_PATHS>";

/// A state whose one MCP server is failed with `reason` as its stored reason.
fn failing_mcp_state(reason: &str) -> Result<AppState> {
    let mut state = AppState::default();
    state
        .status
        .mcp
        .set_mcp_servers(vec![crate::state::McpServerState {
            name: "nu".to_string(),
            state: McpServerUsabilityState::Failed,
        }]);
    assert!(state.status.mcp.set_mcp_server_state_by_name_with_reason(
        "nu",
        McpServerUsabilityState::Failed,
        Some(reason.to_string())
    ));
    Ok(state)
}

/// The failure fact's first value row from `state`.
fn failure_line(state: &mut AppState) -> Result<String> {
    let lines = crate::runtime::status_lines_for_test(state, "openai/gpt-4o-mini");
    let line = crate::runtime::status_row_value_for_test(&lines, "Failures")
        .ok_or_else(|| "the status content must carry a failure line".to_string())?;
    Ok(line)
}

/// The status contract reports the model identity with its busy/idle state and
/// excludes input-mode, backend, poll, error, and hint lines.
#[test]
fn status_contract_model_line_and_exclusions() -> Result<()> {
    // -- Exec & Check: the model line reports identity and busy/idle.
    let mut state = AppState::default();
    let idle_lines = crate::runtime::status_lines_for_test(&mut state, "openai/gpt-4o-mini");
    assert_eq!(
        crate::runtime::status_row_label_for_test(&idle_lines, "Model").as_deref(),
        Some("Model (idle)")
    );
    assert_eq!(
        crate::runtime::status_row_value_for_test(&idle_lines, "Model").as_deref(),
        Some("openai/gpt-4o-mini")
    );
    state.phase = UiPhase::Busy;
    let busy_lines = crate::runtime::status_lines_for_test(&mut state, "openai/gpt-4o-mini");
    assert_eq!(
        crate::runtime::status_row_label_for_test(&busy_lines, "Model").as_deref(),
        Some("Model (busy)")
    );

    // -- Exec & Check: input-mode, backend, poll, error, and hint lines are excluded.
    let mut state = AppState::default();
    let lines = crate::runtime::status_lines_for_test(&mut state, "openai/gpt-4o-mini");
    assert!(!lines.iter().any(|line| line.starts_with("Input mode:")));
    assert!(!lines.iter().any(|line| line.starts_with("Input backend:")));
    assert!(!lines.iter().any(|line| line.starts_with("Input poll:")));
    assert!(!lines.iter().any(|line| line.starts_with("Input error:")));
    assert!(!lines.iter().any(|line| line.starts_with("Hint:")));
    Ok(())
}

/// The status contract reports MCP counts, the LLM-visible tool count, failure
/// names and reasons, and a compact deterministic narrow layout.
#[test]
fn status_contract_mcp_counts_failures_and_narrow_layout() -> Result<()> {
    // -- Exec & Check: configured/enabled/disabled/failed counts.
    let mut state = AppState::default();
    state.status.mcp.set_mcp_servers(vec![
        crate::state::McpServerState {
            name: "gh".to_string(),
            state: McpServerUsabilityState::Enabled,
        },
        crate::state::McpServerState {
            name: "k8s".to_string(),
            state: McpServerUsabilityState::Disabled,
        },
        crate::state::McpServerState {
            name: "docs".to_string(),
            state: McpServerUsabilityState::Failed,
        },
    ]);
    let lines = crate::runtime::status_lines_for_test(&mut state, "openai/gpt-4o-mini");
    assert_eq!(
        crate::runtime::status_row_value_for_test(&lines, "MCP").as_deref(),
        Some("configured=3 enabled=1 connecting=0 disabled=1 failed=1")
    );

    // -- Exec & Check: the LLM-visible tool count uses runtime truth and updates.
    let mut visible = AppState::default();
    visible.status.mcp.set_llm_visible_mcp_tool_count(5);
    let before = crate::runtime::status_lines_for_test(&mut visible, "openai/gpt-4o-mini");
    assert_eq!(
        crate::runtime::status_row_value_for_test(&before, "LLM-visible MCP tools").as_deref(),
        Some("5")
    );
    visible.status.mcp.set_llm_visible_mcp_tool_count(2);
    let after = crate::runtime::status_lines_for_test(&mut visible, "openai/gpt-4o-mini");
    assert_eq!(
        crate::runtime::status_row_value_for_test(&after, "LLM-visible MCP tools").as_deref(),
        Some("2")
    );

    // -- Exec & Check: failures show names and reasons; healthy shows none.
    let mut failed = AppState::default();
    failed.status.mcp.set_mcp_servers(vec![
        crate::state::McpServerState {
            name: "gh".to_string(),
            state: McpServerUsabilityState::Failed,
        },
        crate::state::McpServerState {
            name: "k8s".to_string(),
            state: McpServerUsabilityState::Failed,
        },
    ]);
    assert!(failed.status.mcp.set_mcp_server_state_by_name_with_reason(
        "gh",
        McpServerUsabilityState::Failed,
        Some("timeout".to_string())
    ));
    assert!(failed.status.mcp.set_mcp_server_state_by_name_with_reason(
        "k8s",
        McpServerUsabilityState::Failed,
        None
    ));
    let failed_lines = crate::runtime::status_lines_for_test(&mut failed, "openai/gpt-4o-mini");
    assert_eq!(
        crate::runtime::status_fact_rows_for_test(&failed_lines, "Failures"),
        vec!["gh (timeout)".to_string(), "k8s".to_string()],
        "each failed server keeps its own row"
    );
    assert!(failed.status.mcp.set_mcp_server_state_by_name_with_reason(
        "gh",
        McpServerUsabilityState::Enabled,
        None
    ));
    assert!(failed.status.mcp.set_mcp_server_state_by_name_with_reason(
        "k8s",
        McpServerUsabilityState::Enabled,
        None
    ));
    let healthy_lines = crate::runtime::status_lines_for_test(&mut failed, "openai/gpt-4o-mini");
    assert_eq!(
        crate::runtime::status_row_value_for_test(&healthy_lines, "Failures").as_deref(),
        Some("none (healthy)")
    );

    // -- Exec & Check: a narrow layout is compact and ellipsizes deterministically.
    let mut narrow = AppState {
        phase: UiPhase::Busy,
        ..Default::default()
    };
    narrow
        .status
        .mcp
        .set_mcp_servers(vec![crate::state::McpServerState {
            name: "very-long-mcp-server-name-that-must-be-truncated".to_string(),
            state: McpServerUsabilityState::Failed,
        }]);
    assert!(narrow.status.mcp.set_mcp_server_state_by_name_with_reason(
        "very-long-mcp-server-name-that-must-be-truncated",
        McpServerUsabilityState::Failed,
        Some("very long failure reason that should be truncated to keep the status line readable"
            .to_string())
    ));
    narrow.status.mcp.set_llm_visible_mcp_tool_count(42);
    let lines = crate::runtime::status_lines_for_test(
        &mut narrow,
        "provider/super-long-model-name-that-needs-truncation",
    );
    let rendered = lines.join("\n");
    assert!(
        !rendered.contains('…'),
        "the panel never ellipsizes a value: {rendered}"
    );
    assert!(
        rendered.contains("provider/super-long-model-name-that-needs-truncation"),
        "the model identity renders in full: {rendered}"
    );
    assert!(
        rendered.contains(
            "very long failure reason that should be truncated to keep the status line readable"
        ),
        "the failure reason renders in full: {rendered}"
    );
    assert!(!rendered.contains("Hint: Ctrl-P -> MCPs"));
    let compact = crate::runtime::compact_status_line_for_test(
        "provider/super-long-model-name-that-needs-truncation",
        None,
    );
    let compact_text: String = compact.spans.iter().map(|s| s.content.as_ref()).collect();
    let compact_narrow = crate::runtime::status::test::compact_status_line_with_branch_for_test(
        "provider/super-long-model-name-that-needs-truncation",
        Some("feature/very-long-branch-name-that-needs-truncation"),
        None,
        24,
    );
    let compact_narrow_text: String = compact_narrow
        .spans
        .iter()
        .map(|s| s.content.as_ref())
        .collect();
    assert!(!compact_text.starts_with("❯ "));
    assert!(!compact_text.contains('|'));
    assert!(compact_narrow_text.contains("..."));
    assert!(!compact_narrow_text.contains('|'));
    Ok(())
}

/// The failure fact is ONE terminal row carrying the whole sanitized reason:
/// the multi-line clap dump collapses to one control-free line, in full.
#[test]
fn test_status_mcp_failure_line_single_lines_a_multiline_reason() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = failing_mcp_state(CLAP_STARTUP_DUMP)?;

    // -- Exec
    let line = failure_line(&mut state)?;

    // -- Check
    assert!(
        !crate::runtime::status::test::carries_control_byte(&line),
        "the failure row must carry no control byte, got: {line:?}"
    );
    assert_eq!(
        line,
        format!(
            "nu ({})",
            crate::runtime::status::format::single_line_sanitized(CLAP_STARTUP_DUMP)
        ),
        "the failure row must normalize the reason to one row without cutting it"
    );
    assert!(
        line.contains("Usage: nu-mcp --add-path <ADD_PATHS>"),
        "the tail of the reason survives: {line:?}"
    );
    assert!(
        !line.contains('…'),
        "the reason is never ellipsized: {line:?}"
    );
    Ok(())
}

/// Every status content line is control-free with the multi-line reason in
/// state: the band paints one content line per terminal row.
#[test]
fn test_status_build_status_lines_control_free_with_multiline_reason() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = failing_mcp_state(CLAP_STARTUP_DUMP)?;

    // -- Exec
    let lines = crate::runtime::status_lines_for_test(&mut state, "openai/gpt-4o-mini");

    // -- Check
    assert!(
        !lines.is_empty(),
        "the status content must not be empty, got: {lines:?}"
    );
    for line in &lines {
        assert!(
            !crate::runtime::status::test::carries_control_byte(line),
            "every status content line must be control-free, got: {line:?}"
        );
    }
    Ok(())
}

/// A single-line reason renders verbatim, however long: the panel keeps the
/// whole reason and cuts nothing.
#[test]
fn test_status_mcp_failure_line_keeps_single_line_reason_output() -> Result<()> {
    // -- Setup & Fixtures
    let mut short_state = failing_mcp_state("timeout")?;
    let long_reason = "x".repeat(60);
    let mut long_state = failing_mcp_state(&long_reason)?;

    // -- Exec
    let short = failure_line(&mut short_state)?;
    let long = failure_line(&mut long_state)?;

    // -- Check
    assert_eq!(short, "nu (timeout)");
    assert_eq!(long, format!("nu ({})", "x".repeat(60)));
    Ok(())
}
