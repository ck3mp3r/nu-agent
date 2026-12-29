use super::*;

use crate::rendering::theme::TuiTheme;
use crate::state::{AppState, McpServerState, McpServerUsabilityState};
use ratatui::text::Line;
use unicode_width::UnicodeWidthStr;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The text of one painted row.
fn row_text(line: &Line<'_>) -> String {
    line.spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect()
}

/// A state whose model is `identity`.
fn state_with_model(identity: &str) -> AppState {
    let mut state = AppState::default();
    state.status.identity.active_model = agnt_kernel::ActiveModel::new(identity);
    state
}

/// WHEN the Status panel renders, THEN every row SHALL open with a label cell of
/// one width in the meta ink, and its value SHALL paint in the emphasized ink.
#[test]
fn test_status_shape_label_column_and_inks() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let mut state = state_with_model("openai/gpt-4o-mini");
    state.set_active_agent_identity("coder");

    // -- Exec
    let (_, lines) = state.status_panel_lines(80, &theme);

    // -- Check: every row opens with the label in the meta ink, and every value
    // opens on the same column after the one-column gap.
    assert!(lines.len() >= 5, "the panel paints every fact");
    for line in &lines {
        let label = line.spans.first().ok_or("should open with a label span")?;
        assert_eq!(
            label.style, theme.subtle_meta,
            "the label must wear the meta ink: {label:?}"
        );
        let chars: Vec<char> = row_text(line).chars().collect();
        assert!(
            chars.len() > 22,
            "a labelled row carries a value past the label column: {chars:?}"
        );
        assert_eq!(
            chars[21], ' ',
            "one gap column separates the label column from the value"
        );
        assert_ne!(
            chars[22], ' ',
            "every value opens on the shared value column"
        );
    }

    // -- Check: the agent row's value wears the emphasized ink.
    let agent = lines
        .iter()
        .find(|line| row_text(line).starts_with("Agent"))
        .ok_or("should paint the Agent row")?;
    let value = agent
        .spans
        .iter()
        .find(|span| span.content.as_ref() == "coder")
        .ok_or("should paint the agent identity")?;
    assert_eq!(
        value.style, theme.input_text,
        "the value must wear the emphasized ink"
    );
    Ok(())
}

/// WHEN the model fact renders, THEN THE phase word SHALL sit in the label
/// column beside `Model`, so no wrap of the value can orphan it.
#[test]
fn test_status_shape_phase_sits_beside_the_model_label() -> Result<()> {
    // -- Setup & Fixtures: an identity long enough to wrap its value.
    let theme = TuiTheme::default();
    let state = state_with_model("provider/super-long-model-name-that-needs-to-wrap");

    // -- Exec: a width that forces the value across several rows.
    let (_, lines) = state.status_panel_lines(40, &theme);
    let rows: Vec<String> = lines.iter().map(row_text).collect();

    // -- Check: the phase rides the Model row's label cell, never alone.
    let model_index = rows
        .iter()
        .position(|row| row.starts_with("Model"))
        .ok_or("should paint the Model row")?;
    assert_eq!(
        rows[model_index][..21].trim_end(),
        "Model (idle)",
        "the phase must sit in the label column beside the model label: {rows:?}"
    );
    let phase_rows: Vec<&String> = rows.iter().filter(|row| row.contains("(idle)")).collect();
    assert_eq!(
        phase_rows.len(),
        1,
        "the phase word paints exactly once: {rows:?}"
    );
    assert!(
        rows.len() > 5,
        "the long identity must wrap across rows: {rows:?}"
    );
    Ok(())
}

/// WHEN a value exceeds the value column, THEN its rows SHALL fit the panel
/// width, wrap with the value column as their indent, and keep the whole text
/// with no ellipsis.
#[test]
fn test_status_shape_long_values_wrap_without_ellipsis() -> Result<()> {
    // -- Setup & Fixtures
    const WIDTH: u16 = 40;
    let theme = TuiTheme::default();
    let mut state = state_with_model("openai/gpt-4o-mini");
    let path = "/home/dev/.local/state/nu-agent-dev/logs/agent-4242.log";
    state
        .status
        .identity
        .set_instance_log_path(Some(std::path::PathBuf::from(path)));

    // -- Exec
    let (_, lines) = state.status_panel_lines(WIDTH, &theme);
    let rows: Vec<String> = lines.iter().map(row_text).collect();

    // -- Check: every row fits the panel and none carries an ellipsis.
    for row in &rows {
        assert!(
            UnicodeWidthStr::width(row.as_str()) <= usize::from(WIDTH),
            "every row must fit the panel width: {row:?}"
        );
        assert!(!row.contains('…'), "no row may ellipsize: {row:?}");
    }

    // -- Check: the log rows carry the whole path, continuation rows indented.
    let log_rows = status_fact_rows_for_test(&rows, "Log");
    assert!(log_rows.len() > 1, "the long path must wrap: {log_rows:?}");
    assert_eq!(
        log_rows.concat(),
        path,
        "the wrapped rows must carry every character of the path"
    );
    for row in &rows {
        if row.starts_with(' ') {
            assert!(
                row.starts_with(&" ".repeat(22)),
                "a continuation row indents to the value column: {row:?}"
            );
        }
    }
    Ok(())
}

/// WHEN the census renders, THEN each count SHALL paint in the emphasized ink
/// beside its muted key, and no wrap SHALL split a pair.
#[test]
fn test_status_shape_census_pairs_stay_together() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let mut state = state_with_model("openai/gpt-4o-mini");
    state.status.mcp.set_mcp_servers(vec![McpServerState {
        name: "gh".to_string(),
        state: McpServerUsabilityState::Enabled,
    }]);

    // -- Exec: a width that wraps the census across rows.
    let (_, lines) = state.status_panel_lines(40, &theme);
    let rows: Vec<String> = lines.iter().map(row_text).collect();

    // -- Check: every `key=count` pair stays whole across the wrapped rows.
    let census = status_fact_rows_for_test(&rows, "MCP").join(" ");
    assert_eq!(
        census, "configured=1 enabled=1 connecting=0 disabled=0 failed=0",
        "a wrap never splits a count from its key: {census:?}"
    );
    let census_line = lines
        .iter()
        .find(|line| row_text(line).contains("configured="))
        .ok_or("should paint the census")?;
    let key = census_line
        .spans
        .iter()
        .find(|span| span.content.as_ref() == "configured=")
        .ok_or("should paint the census key")?;
    let count = census_line
        .spans
        .iter()
        .find(|span| span.content.as_ref() == "1")
        .ok_or("should paint the census count")?;
    assert_eq!(key.style, theme.tool_meta, "the key wears the detail ink");
    assert_eq!(
        count.style, theme.input_text,
        "the count wears the emphasized ink"
    );
    Ok(())
}

/// WHEN servers failed, THEN each failure SHALL paint on its own row with its
/// name and reason in full (sanitized), distinguishable from the next.
#[test]
fn test_status_shape_failures_render_one_row_each() -> Result<()> {
    // -- Setup & Fixtures
    const WIDTH: u16 = 40;
    let theme = TuiTheme::default();
    let mut state = state_with_model("openai/gpt-4o-mini");
    state.status.mcp.set_mcp_servers(vec![
        McpServerState {
            name: "gh".to_string(),
            state: McpServerUsabilityState::Failed,
        },
        McpServerState {
            name: "k8s".to_string(),
            state: McpServerUsabilityState::Failed,
        },
    ]);
    let reason = "service error: connection refused by the endpoint";
    assert!(state.status.mcp.set_mcp_server_state_by_name_with_reason(
        "gh",
        McpServerUsabilityState::Failed,
        Some(reason.to_string())
    ));

    // -- Exec
    let (_, lines) = state.status_panel_lines(WIDTH, &theme);
    let rows: Vec<String> = lines.iter().map(row_text).collect();
    let values: Vec<String> = lines
        .iter()
        .map(row_text)
        .filter_map(|row| row.get(22..).map(str::to_string))
        .collect();

    // -- Check: one entry per failed server, the reason whole and unsplit.
    let failures_start = rows
        .iter()
        .position(|row| row.starts_with("Failures"))
        .ok_or("should paint the Failures row")?;
    let first = &rows[failures_start];
    assert!(
        first.starts_with("Failures") && first.contains("gh (service"),
        "the first failure opens with its name and reason: {first:?}"
    );
    let gh_text: String = rows[failures_start..]
        .iter()
        .take_while(|row| row.starts_with("Failures") || row.starts_with(' '))
        .map(|row| row.trim_start())
        .collect::<Vec<_>>()
        .join(" ");
    let squashed = |text: &str| text.split_whitespace().collect::<String>();
    assert!(
        squashed(&gh_text).contains(&squashed(reason)),
        "the reason renders in full: {gh_text:?}"
    );
    assert!(
        values.iter().any(|value| value.trim() == "k8s"),
        "the second failure keeps its own row: {values:?}"
    );
    Ok(())
}

/// WHEN no MCP server failed, THEN the failure group SHALL render its healthy
/// wording as the value of the Failures row.
#[test]
fn test_status_shape_healthy_failures_row() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let state = state_with_model("openai/gpt-4o-mini");

    // -- Exec
    let (_, lines) = state.status_panel_lines(80, &theme);
    let rows: Vec<String> = lines.iter().map(row_text).collect();

    // -- Check
    let failures = rows
        .iter()
        .find(|row| row.starts_with("Failures"))
        .ok_or("should paint the Failures row")?;
    assert_eq!(
        failures.get(22..),
        Some("none (healthy)"),
        "the healthy wording stays as the value: {failures:?}"
    );
    Ok(())
}
