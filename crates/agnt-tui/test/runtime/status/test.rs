use std::{fs, path::Path, process::Command};

use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use crate::{rendering::theme::TuiTheme, state::AppState};

use super::format::{compact_token_count, ellipsize, status_indicator, tail_ellipsize};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

pub(crate) fn run_git(dir: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(args)
        .output()
        .map_err(|e| format!("failed to run git command: {e}"))?;
    assert!(
        output.status.success(),
        "git command failed in {}: git {}\nstdout: {}\nstderr: {}",
        dir.display(),
        args.join(" "),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub(crate) fn init_repo_with_branch(path: &Path, branch: &str) -> Result<()> {
    run_git(path, &["init"])?;
    run_git(path, &["config", "user.email", "nu-agent@test.local"])?;
    run_git(path, &["config", "user.name", "nu-agent-test"])?;
    fs::write(path.join("README.md"), "seed\n").map_err(|e| format!("failed to seed file: {e}"))?;
    run_git(path, &["add", "README.md"])?;
    run_git(path, &["commit", "-m", "seed"])?;
    run_git(path, &["checkout", "-b", branch])?;
    Ok(())
}

const BRANCH_ICON_PREFIX: &str = "\u{e725} ";
const BRANCH_ICON_PREFIX_WIDTH: usize = 2;

pub(crate) fn compact_status_line(
    active_model_identity: &str,
    repo_branch: Option<&str>,
    now_millis: Option<u128>,
    available_width: usize,
    theme: &TuiTheme,
) -> Line<'static> {
    format_lane_1(
        active_model_identity,
        repo_branch,
        now_millis,
        available_width,
        theme,
    )
}

pub(crate) fn resolve_repo_branch_for_test(caller_cwd: &Path) -> Option<String> {
    let context = super::discover_git_repo_context(caller_cwd)?;
    let head_state = super::read_head_state(&context)?;
    head_state.branch_label()
}

pub(crate) fn lane_2_status_line(
    state: &AppState,
    available_width: usize,
    theme: &TuiTheme,
) -> Line<'static> {
    let current = state.status.tokens.latest_total_tokens.unwrap_or(0);
    let token_str = match state.status.tokens.context_window_max_tokens() {
        Some(max) if max > 0 => {
            let pct = ((current as u128).saturating_mul(100) / (max as u128)).min(100) as u64;
            format!("{} ({pct}%)", compact_token_count(current))
        }
        _ => compact_token_count(current),
    };
    match state
        .status
        .identity
        .active_agent_identity()
        .filter(|a| !a.is_empty())
    {
        Some(agent) => {
            let left = if let Some(ref icon) = state.status.identity.active_persona_icon {
                format!("{icon} {agent}")
            } else {
                agent.to_string()
            };
            let left_cells = 2 + 1 + agent.len();
            let right = &token_str;
            let padding = available_width.saturating_sub(left_cells + right.len());
            Line::from(vec![
                Span::styled(left, theme.role_assistant),
                Span::raw(" ".repeat(padding)),
                Span::styled(token_str, theme.subtle_meta),
            ])
        }
        None => align_right_lane_2_line(&token_str, available_width, theme),
    }
}

pub(crate) fn align_right_lane_2_line(
    line: &str,
    available_width: usize,
    theme: &TuiTheme,
) -> Line<'static> {
    let content = if line.chars().count() <= available_width {
        let pad = available_width.saturating_sub(line.chars().count());
        format!("{}{line}", " ".repeat(pad))
    } else {
        tail_ellipsize(line, available_width)
    };
    Line::from(vec![Span::styled(content, theme.subtle_meta)])
}

pub(crate) fn compact_status_line_with_branch_for_test(
    active_model_identity: &str,
    repo_branch: Option<&str>,
    now_millis: Option<u128>,
    available_width: usize,
) -> Line<'static> {
    compact_status_line(
        active_model_identity,
        repo_branch,
        now_millis,
        available_width,
        &TuiTheme::default(),
    )
}

pub(crate) fn format_lane_1(
    model: &str,
    repo_branch: Option<&str>,
    now_millis: Option<u128>,
    available_width: usize,
    theme: &TuiTheme,
) -> Line<'static> {
    let indicator = status_indicator(now_millis);
    let prefix_width = 2usize;
    let inner_width = available_width.saturating_sub(prefix_width);
    let display_model = model.to_string();

    let indicator_style = if now_millis.is_some() {
        theme.status_running
    } else {
        theme.status_done
    };

    match repo_branch.filter(|branch| !branch.is_empty()) {
        Some(branch) => {
            let (model_segment, padding_str, branch_segment) =
                format_lane_1_parts(&display_model, branch, inner_width);
            Line::from(vec![
                Span::styled(indicator.to_string(), indicator_style),
                Span::raw(" "),
                Span::styled(model_segment, theme.subtle_meta),
                Span::raw(padding_str),
                Span::styled(branch_segment, theme.focus),
            ])
        }
        None => {
            let model_segment = tail_ellipsize(&display_model, inner_width);
            Line::from(vec![
                Span::styled(indicator.to_string(), indicator_style),
                Span::raw(" "),
                Span::styled(model_segment, theme.subtle_meta),
            ])
        }
    }
}

pub(crate) fn format_lane_1_parts(
    model: &str,
    branch: &str,
    available_width: usize,
) -> (String, String, String) {
    let fields_max = available_width;

    if fields_max == 0 {
        return (String::new(), String::new(), String::new());
    }

    let gap_min = usize::from(fields_max > 1);
    let fields_budget = fields_max.saturating_sub(gap_min);

    let model_chars = model.chars().count();
    let branch_chars = branch.chars().count();
    let branch_display_chars = branch_chars.saturating_add(BRANCH_ICON_PREFIX_WIDTH);

    let (model_max, branch_max) = if model_chars + branch_display_chars <= fields_budget {
        (model_chars, branch_display_chars)
    } else {
        let model_only_budget = fields_budget.saturating_sub(branch_display_chars);
        if model_only_budget > 3 {
            (model_only_budget, branch_display_chars)
        } else {
            let branch_budget = fields_budget / 2;
            (fields_budget.saturating_sub(branch_budget), branch_budget)
        }
    };

    let model_segment = tail_ellipsize(model, model_max);
    let branch_segment = format_branch_segment(branch, branch_max);
    let padding = fields_budget
        .saturating_sub(model_segment.chars().count() + branch_segment.chars().count())
        + gap_min;

    (model_segment, " ".repeat(padding), branch_segment)
}

pub(crate) fn format_branch_segment(branch: &str, branch_max: usize) -> String {
    if branch_max <= BRANCH_ICON_PREFIX_WIDTH {
        return tail_ellipsize(branch, branch_max);
    }
    let label_budget = branch_max - BRANCH_ICON_PREFIX_WIDTH;
    let label = tail_ellipsize(branch, label_budget);
    format!("{BRANCH_ICON_PREFIX}{label}")
}

pub(crate) fn status_indicator_for_test(now_millis: Option<u128>) -> &'static str {
    status_indicator(now_millis)
}

/// True when `text` carries a C0 control byte or DEL: a status-band line is one
/// terminal row, so its text may carry none.
pub(crate) fn carries_control_byte(text: &str) -> bool {
    text.chars().any(|ch| ch < '\u{20}' || ch == '\u{7f}')
}

#[test]
fn status_bar_uses_persona_icon_when_set() {
    let mut state = AppState {
        status: crate::state::StatusState {
            identity: crate::state::IdentityState {
                active_persona_icon: Some("🧠".to_string()),
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };
    state.set_active_agent_identity("test-agent");
    state.status.identity.active_model = agnt_kernel::ActiveModel::new("openai/gpt-4o-mini");
    let line = super::status_left_content(None, &state, &TuiTheme::default(), 120);
    let joined: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    assert!(
        joined.contains("🧠"),
        "status bar must use persona icon when set, got: {joined:?}"
    );
    assert!(
        !joined.contains("🪸"),
        "status bar must NOT use hardcoded emoji pool"
    );

    let contents: Vec<&str> = line.spans.iter().map(|s| s.content.as_ref()).collect();
    let agent_at = contents.iter().position(|span| span.contains("test-agent"));
    let model_at = contents
        .iter()
        .position(|span| span.contains("openai/gpt-4o-mini"));
    assert!(
        matches!((agent_at, model_at), (Some(agent), Some(model)) if agent < model),
        "the agent leads the identity pair, spans={contents:?}"
    );

    assert!(
        joined.contains("test-agent 🧠"),
        "the persona glyph follows the agent name, got: {joined:?}"
    );
}

#[test]
fn status_bar_no_icon_when_persona_icon_none() {
    let mut state = AppState {
        status: crate::state::StatusState {
            identity: crate::state::IdentityState {
                active_persona_icon: None,
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };
    state.set_active_agent_identity("test-agent");
    state.status.identity.active_model = agnt_kernel::ActiveModel::new("openai/gpt-4o-mini");
    let line = super::status_left_content(None, &state, &TuiTheme::default(), 120);
    let joined: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    assert!(
        !joined.contains("🧠"),
        "status bar must not show icon when none set"
    );
    assert!(
        !joined.contains("🪸"),
        "status bar must not use hardcoded emoji pool"
    );
}

#[test]
fn status_message_line_empty_returns_none() -> Result<()> {
    // -- Setup & Fixtures
    let state = AppState::default();

    // -- Exec
    let line = super::status_message_line(&state, &TuiTheme::default(), 100);

    // -- Check
    assert!(line.is_none());
    Ok(())
}

#[test]
fn status_message_line_returns_ellipsized_text() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state
        .status
        .message
        .set_message("This is a long status message");

    // -- Exec
    let line = super::status_message_line(&state, &TuiTheme::default(), 20)
        .ok_or("should return a line")?;

    // -- Check
    let joined: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    assert_eq!(joined, "This is a long stat…");
    Ok(())
}

#[test]
fn status_message_line_returns_full_text_when_fits() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.status.message.set_message("Response ready");

    // -- Exec
    let line = super::status_message_line(&state, &TuiTheme::default(), 100)
        .ok_or("should return a line")?;

    // -- Check
    let joined: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    assert_eq!(joined, "Response ready");
    Ok(())
}

#[test]
fn status_message_line_neutral_uses_subtle_meta_style() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.status.message.set_message("Response ready");

    // -- Exec
    let line = super::status_message_line(&state, &TuiTheme::default(), 100)
        .ok_or("should return a line")?;

    // -- Check
    let span = line.spans.first().ok_or("should have a span")?;
    assert_eq!(span.style, TuiTheme::default().subtle_meta);
    Ok(())
}

#[test]
fn status_message_line_warning_uses_status_failed_style() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.status.message.set_warning("Memory append failed");

    // -- Exec
    let line = super::status_message_line(&state, &TuiTheme::default(), 100)
        .ok_or("should return a line")?;

    // -- Check
    let span = line.spans.first().ok_or("should have a span")?;
    assert_eq!(span.style, TuiTheme::default().status_failed);
    Ok(())
}

#[test]
fn test_format_ellipsize_wide_glyphs_keep_cell_budget() -> Result<()> {
    // -- Setup & Fixtures
    let input = "日本語";

    // -- Exec & Check: each glyph is two cells wide, so a 3-cell budget keeps a
    // single glyph before the ellipsis.
    let three_cells = ellipsize(input, 3);
    assert_eq!(three_cells, "日…");
    assert_eq!(UnicodeWidthStr::width(three_cells.as_str()), 3);

    let two_cells = ellipsize(input, 2);
    assert_eq!(two_cells, "…");
    assert_eq!(UnicodeWidthStr::width(two_cells.as_str()), 1);
    Ok(())
}

#[test]
fn test_format_tail_ellipsize_wide_glyphs_keep_cell_budget() -> Result<()> {
    // -- Setup & Fixtures
    let input = "日本語テスト";

    // -- Exec
    let out = tail_ellipsize(input, 6);

    // -- Check: a 6-cell budget leaves 3 cells for the suffix, one 2-cell glyph.
    assert_eq!(out, "...ト");
    assert_eq!(UnicodeWidthStr::width(out.as_str()), 5);
    Ok(())
}

/// Every status-band line is clipped through `ellipsize`, so a control byte in
/// the input must not reach the returned string.
#[test]
fn test_status_format_ellipsize_strips_control_bytes() -> Result<()> {
    // -- Setup & Fixtures: a fitting multi-line input and the same input clipped.
    let input = "error: bad\n\n  tip: try\tthis\r\nUsage: nu";

    // -- Exec
    let fitting = ellipsize(input, 200);
    let clipped = ellipsize(input, 12);

    // -- Check
    for out in [&fitting, &clipped] {
        assert!(
            !carries_control_byte(out),
            "ellipsize must return a control-free string, got: {out:?}"
        );
    }
    assert!(
        fitting.contains("error: bad") && fitting.contains("Usage: nu"),
        "a fitting line keeps its text, got: {fitting:?}"
    );
    Ok(())
}

/// `tail_ellipsize` clips the status band's right-hand segments, so it strips
/// control bytes for the same one-row contract.
#[test]
fn test_status_format_tail_ellipsize_strips_control_bytes() -> Result<()> {
    // -- Setup & Fixtures: a fitting multi-line input and the same input clipped.
    let input = "main\nbranch\tname\r\nwith a tail that must be clipped";

    // -- Exec
    let fitting = tail_ellipsize(input, 200);
    let clipped = tail_ellipsize(input, 12);

    // -- Check
    for out in [&fitting, &clipped] {
        assert!(
            !carries_control_byte(out),
            "tail_ellipsize must return a control-free string, got: {out:?}"
        );
    }
    assert!(
        fitting.contains("mainbranch"),
        "a fitting segment keeps its text, got: {fitting:?}"
    );
    Ok(())
}

#[test]
fn test_status_content_status_left_content_wide_glyph_identities_fit_width() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.status.identity.active_model = agnt_kernel::ActiveModel::new("モデル日本語テスト");
    state.set_active_agent_identity("エージェント");
    let available_width = 30;

    // -- Exec
    let line = super::status_left_content(None, &state, &TuiTheme::default(), available_width);

    // -- Check
    let joined: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    let width = UnicodeWidthStr::width(joined.as_str());
    assert!(
        width <= available_width,
        "status line must fit {available_width} cells, got {width}: {joined:?}"
    );
    Ok(())
}
