use std::borrow::Cow;
use std::path::Path;

use agnt_render::footer::{self, FooterFacts, FooterPart};
use agnt_runtime::llm::{SessionCost, SessionCostTotal};
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::{
    rendering::theme::TuiTheme,
    state::{AppState, McpSkillsState, StatusMessage, StatusMessageKind},
    view::TuiView,
};

use super::format::{ellipsize, format_pwd, single_line_sanitized};

impl AppState {
    /// The Status panel's block, one line per fact: the model and its phase, the
    /// MCP census, the visible tool count, the failures, and the log path when the
    /// instance records one.
    pub(crate) fn status_lines(&self) -> Vec<String> {
        let (configured, enabled, connecting, disabled, failed) = self.status.mcp.mcp_counts();
        let model_phase = self.model_activity().label();
        let active_model_identity = self.status.identity.active_model.identity();
        let active_model_identity = active_model_identity.as_str();

        let failure_line = self.status.mcp.failure_line(64, 48, 100);

        let model_line = match self.status.identity.active_agent_identity() {
            Some(agent) => format!(
                "agent: {agent} | Model: {} ({model_phase})",
                ellipsize(active_model_identity, 60)
            ),
            None => format!(
                "Model: {} ({model_phase})",
                ellipsize(active_model_identity, 60)
            ),
        };

        let mut lines = vec![
            model_line,
            format!(
                "MCP: configured={configured} enabled={enabled} connecting={connecting} disabled={disabled} failed={failed}"
            ),
            format!(
                "LLM-visible MCP tools: {}",
                self.status.mcp.llm_visible_mcp_tool_count()
            ),
            failure_line,
        ];
        if let Some(path) = &self.status.identity.instance_log_path {
            lines.push(format!("Log: {}", path.display()));
        }
        lines
    }

    pub(crate) fn status_left_content(
        &self,
        busy_millis: Option<u128>,
        theme: &TuiTheme,
        available_width: usize,
    ) -> Line<'static> {
        let model = self.status.identity.active_model.identity();
        let agent = self
            .status
            .identity
            .active_agent_identity()
            .filter(|agent| !agent.is_empty());
        let agent_label = agent.map(|agent| match &self.status.identity.active_persona_icon {
            Some(icon) => Cow::Owned(format!("{agent} {icon}")),
            None => Cow::Borrowed(agent),
        });
        let facts = FooterFacts {
            busy_millis,
            agent: agent_label,
            model: model.as_str(),
            usage: Some(self.status.tokens.footer_usage()),
            branch: None,
            cwd: None,
        };
        Line::from(styled(facts.left(available_width), busy_millis, theme))
    }

    /// What the model is doing, as data. The producer decides the variant; the
    /// label the status line paints is the drawer's derivation from it.
    pub(crate) fn model_activity(&self) -> ModelActivity {
        match self.phase {
            crate::state::UiPhase::Busy | crate::state::UiPhase::AbortPending => {
                ModelActivity::Busy
            }
            crate::state::UiPhase::Idle => {
                if self.compaction.in_progress() {
                    ModelActivity::Busy
                } else {
                    ModelActivity::Idle
                }
            }
        }
    }
}

pub(crate) fn status_right_content(
    repo_branch: Option<&str>,
    cwd: Option<&Path>,
    theme: &TuiTheme,
) -> Option<Line<'static>> {
    let home = std::env::var("HOME").ok();
    let cwd_label = cwd
        .map(|cwd| format_pwd(cwd, home.as_deref()))
        .filter(|label| !label.is_empty());
    let facts = FooterFacts {
        busy_millis: None,
        agent: None,
        model: "",
        usage: None,
        branch: repo_branch,
        cwd: cwd_label.as_deref(),
    };
    let segments = facts.right();
    if segments.is_empty() {
        return None;
    }
    Some(Line::from(styled(segments, None, theme)))
}

/// What the model is doing, as data. The producer decides the variant; the label
/// the status line paints is the drawer's derivation from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModelActivity {
    Busy,
    Idle,
}

impl ModelActivity {
    pub(crate) fn is_busy(self) -> bool {
        matches!(self, Self::Busy)
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Busy => "busy",
            Self::Idle => "idle",
        }
    }
}

// region:    --- TuiView

impl TuiView for StatusMessage {
    fn message_line(&self, theme: &TuiTheme, available_width: usize) -> Option<Line<'static>> {
        let status_line = self.status_line();
        if status_line.is_empty() {
            return None;
        }
        let style = match self.kind() {
            StatusMessageKind::Warning => theme.status_failed,
            StatusMessageKind::Neutral | StatusMessageKind::Notice => theme.subtle_meta,
        };
        Some(Line::from(Span::styled(
            ellipsize(status_line, available_width),
            style,
        )))
    }
}

/// A session's money as the footer prints it: the sum, and whether some call was
/// not fully priced so the total is a lower bound.
impl TuiView for SessionCost {
    fn cost_total(&self) -> Option<footer::CostTotal> {
        match self.total() {
            SessionCostTotal::Unpriced => None,
            SessionCostTotal::Priced { total, lower_bound } => {
                Some(footer::CostTotal { total, lower_bound })
            }
        }
    }
}

// endregion: --- TuiView

// region:    --- Support

/// The footer's segments as themed spans: the role each segment carries selects
/// its style, so both ends of the footer draw one vocabulary.
fn styled(
    segments: Vec<agnt_render::footer::FooterSegment>,
    busy_millis: Option<u128>,
    theme: &TuiTheme,
) -> Vec<Span<'static>> {
    segments
        .into_iter()
        .map(|segment| {
            let busy = busy_millis.is_some();
            Span::styled(segment.text, footer_style(segment.part, busy, theme))
        })
        .collect()
}

/// The style a footer segment's role names on this surface.
fn footer_style(part: FooterPart, busy: bool, theme: &TuiTheme) -> Style {
    match part {
        FooterPart::Indicator if busy => theme.status_running,
        FooterPart::Indicator => theme.status_done,
        FooterPart::Agent => theme.role_assistant,
        FooterPart::Separator => theme.role_separator,
        FooterPart::Model | FooterPart::Usage | FooterPart::Cwd => theme.subtle_meta,
        FooterPart::Branch => theme.focus,
        FooterPart::Gap => Style::default(),
    }
}

impl McpSkillsState {
    /// The failures line: every failed server with its reason when one was
    /// recorded, each name and reason cut to its budget, and the whole line cut
    /// to `max_line_chars`.
    fn failure_line(
        &self,
        max_name_chars: usize,
        max_reason_chars: usize,
        max_line_chars: usize,
    ) -> String {
        let failures = self.failed_mcp_servers_with_reasons();
        if failures.is_empty() {
            return "Failures: none (healthy)".to_string();
        }

        let joined = failures
            .into_iter()
            .map(|(name, reason)| {
                let name = single_line_sanitized(name);
                match reason {
                    Some(reason) => format!(
                        "{} ({})",
                        ellipsize(&name, max_name_chars),
                        ellipsize(&single_line_sanitized(reason), max_reason_chars)
                    ),
                    None => ellipsize(&name, max_name_chars),
                }
            })
            .collect::<Vec<_>>()
            .join(", ");

        format!("Failures: {}", ellipsize(&joined, max_line_chars))
    }
}

// endregion: --- Support
