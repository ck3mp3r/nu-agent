//! The permission decision: the action, the matched rule, and the ask hook.

use std::future::Future;

use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::tools::handler::ToolSource;
use agnt_kernel::PermissionDecision as UiPermissionDecision;

use super::grants::SessionGrantCache;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionAction {
    Allow,
    Ask,
    Deny,
}

impl PermissionAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Ask => "ask",
            Self::Deny => "deny",
        }
    }

    pub(super) fn from_str(value: &str) -> Option<Self> {
        match value {
            "allow" => Some(Self::Allow),
            "ask" => Some(Self::Ask),
            "deny" => Some(Self::Deny),
            _ => None,
        }
    }
}

/// Which rules may reach the model's tool surface.
///
/// The visible surface is what the model picks from, so a rule the run cannot
/// honour must not be offered: a surface with no one to answer a card would
/// spend a turn per call only to be denied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolVisibility {
    /// Only an `allow` rule is offered. Every tool the run cannot authorise on
    /// the spot stays out of the model's list.
    AllowOnly,
    /// Every rule but `deny` is offered, so an `ask` rule can still be approved
    /// by the surface that asks.
    DenyExcluded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskChoice {
    AllowOnce,
    AllowAlways,
    Deny,
}

impl From<UiPermissionDecision> for AskChoice {
    fn from(decision: UiPermissionDecision) -> Self {
        match decision {
            UiPermissionDecision::AllowOnce => AskChoice::AllowOnce,
            UiPermissionDecision::AllowAlways => AskChoice::AllowAlways,
            UiPermissionDecision::Deny => AskChoice::Deny,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AskContext {
    /// The preview content only the producer can supply — an edit's proposed
    /// diff. Data, not a picture: the surface decides how to draw it.
    pub preview: Option<String>,
    /// Whether the gate has a card to show for this call at all. A tool whose
    /// card the drawer derives from the call's arguments (a `nu` command) shows
    /// one with no producer content; a tool with no card shows none.
    pub shows_preview: bool,
}

pub trait AskApprovalHook: Send + Sync {
    fn choose(
        &mut self,
        decision: &PermissionDecision,
        tool_name: &str,
        source: ToolSource,
        args: &JsonValue,
        ask_context: &AskContext,
    ) -> impl Future<Output = AskChoice> + Send;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionDiagnostic {
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionRuleMatch {
    pub identity: String,
    pub scope: &'static str,
    pub target_field: Option<String>,
    pub pattern: String,
    pub action: PermissionAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionDecision {
    pub action: PermissionAction,
    pub matched_rule: PermissionRuleMatch,
    pub diagnostics: Vec<PermissionDiagnostic>,
}

impl PermissionDecision {
    pub(crate) fn apply_ask_choice(
        self,
        choice: AskChoice,
        grant_cache: &mut SessionGrantCache,
        tool_name: &str,
        source: ToolSource,
        args: &JsonMap<String, JsonValue>,
    ) -> Self {
        match choice {
            AskChoice::AllowOnce => Self {
                action: PermissionAction::Allow,
                ..self
            },
            AskChoice::AllowAlways => {
                grant_cache.insert_allow_always(&self, tool_name, source, args);
                Self {
                    action: PermissionAction::Allow,
                    ..self
                }
            }
            AskChoice::Deny => Self {
                action: PermissionAction::Deny,
                ..self
            },
        }
    }
}
