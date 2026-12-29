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

// region:    --- Types

/// The ink a Status segment wears: the emphasized value ink, or the muted
/// detail ink the drawer resolves from the theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StatusInk {
    Value,
    Detail,
}

/// One painted piece of a Status fact's value: the text and the ink it wears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StatusSegment {
    pub text: String,
    pub ink: StatusInk,
}

impl StatusSegment {
    fn value(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ink: StatusInk::Value,
        }
    }

    fn detail(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ink: StatusInk::Detail,
        }
    }
}

/// One fact the Status panel paints: the label column entry and the value
/// entries that stand beside it. Each entry wraps at the value column; the
/// second and later entries paint under the first with the label column empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StatusFact {
    pub label: &'static str,
    /// A word the label column carries after the label — the model's phase —
    /// painted in the detail ink, so no wrap of the value can orphan it.
    pub note: Option<String>,
    pub entries: Vec<Vec<StatusSegment>>,
}

impl StatusFact {
    /// A fact with one value entry and no note beside its label.
    fn value(label: &'static str, entries: Vec<Vec<StatusSegment>>) -> Self {
        Self {
            label,
            note: None,
            entries,
        }
    }
}

// endregion: --- Types

impl AppState {
    /// The Status panel's facts, in paint order: the agent and the model with its
    /// phase, the MCP census, the visible tool count, the failures, and the log
    /// path when the instance records one.
    pub(crate) fn status_facts(&self) -> Vec<StatusFact> {
        let (configured, enabled, connecting, disabled, failed) = self.status.mcp.mcp_counts();
        let model_phase = self.model_activity().label();
        let mut facts = Vec::new();

        if let Some(agent) = self.status.identity.active_agent_identity() {
            facts.push(StatusFact::value(
                "Agent",
                vec![vec![StatusSegment::value(agent)]],
            ));
        }
        facts.push(StatusFact {
            label: "Model",
            note: Some(format!("({model_phase})")),
            entries: vec![vec![StatusSegment::value(
                self.status.identity.active_model.identity(),
            )]],
        });
        facts.push(StatusFact::value(
            "MCP",
            vec![mcp_census_entry(
                configured, enabled, connecting, disabled, failed,
            )],
        ));
        facts.push(StatusFact::value(
            "LLM-visible MCP tools",
            vec![vec![StatusSegment::value(
                self.status.mcp.llm_visible_mcp_tool_count().to_string(),
            )]],
        ));
        facts.push(StatusFact::value(
            "Failures",
            self.status.mcp.failure_entries(),
        ));
        if let Some(path) = &self.status.identity.instance_log_path {
            facts.push(StatusFact::value(
                "Log",
                vec![vec![StatusSegment::value(path.display().to_string())]],
            ));
        }
        facts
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
    /// The failures the panel paints: one entry per failed server, its sanitized
    /// name and the sanitized reason it recorded, or the healthy entry when none
    /// failed.
    pub(crate) fn failure_entries(&self) -> Vec<Vec<StatusSegment>> {
        let failures = self.failed_mcp_servers_with_reasons();
        if failures.is_empty() {
            return vec![vec![StatusSegment::value("none (healthy)")]];
        }
        failures
            .into_iter()
            .map(|(name, reason)| {
                let mut entry = vec![StatusSegment::value(single_line_sanitized(name))];
                if let Some(reason) = reason {
                    entry.push(StatusSegment::detail(" ("));
                    entry.push(StatusSegment::detail(single_line_sanitized(reason)));
                    entry.push(StatusSegment::detail(")"));
                }
                entry
            })
            .collect()
    }
}

/// The MCP census as one entry of `key=count` pairs: each key muted, each count
/// emphasized, so a count always reads with its key.
fn mcp_census_entry(
    configured: usize,
    enabled: usize,
    connecting: usize,
    disabled: usize,
    failed: usize,
) -> Vec<StatusSegment> {
    let counts = [
        ("configured", configured),
        ("enabled", enabled),
        ("connecting", connecting),
        ("disabled", disabled),
        ("failed", failed),
    ];
    let mut entry = Vec::new();
    for (index, (key, count)) in counts.into_iter().enumerate() {
        if index > 0 {
            entry.push(StatusSegment::detail(" "));
        }
        entry.push(StatusSegment::detail(format!("{key}=")));
        entry.push(StatusSegment::value(count.to_string()));
    }
    entry
}

// endregion: --- Support
