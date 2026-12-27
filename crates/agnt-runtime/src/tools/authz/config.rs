//! The permission rule config: the rules a run evaluates, the overlay merge, and
//! the startup summary.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::tools::handler::builtin_tool::{BlockingTool, BuiltinTool};
use crate::tools::handler::glob::GlobTool;
use crate::tools::handler::grep::GrepTool;
use crate::tools::handler::nu::NuTool;
use crate::tools::handler::read::ReadTool;
use crate::tools::handler::tree_sitter::{AstTool, GrammarTool};

use super::decision::{
    PermissionAction, PermissionDecision, PermissionDiagnostic, PermissionRuleMatch, ToolVisibility,
};
use super::overlay::PermissionsOverlay;
use super::support::{match_pattern, toml_value_to_action};

#[derive(Debug, Clone)]
pub struct PermissionsConfig {
    global: PermissionAction,
    tool_rules: Vec<(String, PermissionAction)>,
    nested_field_rules: HashMap<String, HashMap<String, Vec<(String, PermissionAction)>>>,
    diagnostics: Vec<PermissionDiagnostic>,
    /// Which actions may reach the model's tool surface. The run's surface sets
    /// it; the rule parsers leave the widest reading.
    tool_visibility: ToolVisibility,
    /// How long an interactive permission card waits for a decision before it
    /// auto-denies. `None` waits forever.
    decision_timeout: Option<Duration>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionsSummary {
    pub global: PermissionAction,
    pub tool_rule_count: usize,
    pub nested_field_rule_count: usize,
}

/// Default auto-deny timeout for an unanswered permission card.
pub const DEFAULT_DECISION_TIMEOUT: Duration = Duration::from_secs(60);

/// TOML key for the decision timeout, in whole seconds. `0` disables it.
const DECISION_TIMEOUT_KEY: &str = "decision_timeout_secs";

impl PermissionsConfig {
    pub fn safe_defaults(interactive: bool) -> Self {
        let global = if interactive {
            PermissionAction::Ask
        } else {
            PermissionAction::Deny
        };
        Self {
            global,
            tool_rules: vec![
                (ReadTool::NAME.to_string(), PermissionAction::Allow),
                (GlobTool::NAME.to_string(), PermissionAction::Allow),
                (GrepTool::NAME.to_string(), PermissionAction::Allow),
                ("c5t_get*".to_string(), PermissionAction::Allow),
                ("c5t_list*".to_string(), PermissionAction::Allow),
                (NuTool::NAME.to_string(), PermissionAction::Ask),
                (AstTool::NAME.to_string(), PermissionAction::Allow),
            ],
            nested_field_rules: HashMap::new(),
            diagnostics: vec![PermissionDiagnostic {
                code: "permissions.defaults.applied",
                message: "permissions block missing; using conservative defaults".to_string(),
            }],
            decision_timeout: Some(DEFAULT_DECISION_TIMEOUT),
            tool_visibility: ToolVisibility::DenyExcluded,
        }
    }

    /// Whether `tool_name` may be offered to the model on this run's surface.
    ///
    /// The reading follows the visibility policy the run set: an `allow`-only
    /// surface hides everything it could not authorise on the spot, and every
    /// other surface hides `deny` alone so an `ask` tool can still be approved.
    pub fn is_tool_visible(&self, tool_name: &str) -> bool {
        let decision = self.evaluate(tool_name, &JsonMap::new());
        match self.tool_visibility {
            ToolVisibility::AllowOnly => decision.action == PermissionAction::Allow,
            ToolVisibility::DenyExcluded => decision.action != PermissionAction::Deny,
        }
    }

    /// The base config for the run this surface serves: the configured rules,
    /// with the visibility the run's surface derives from its mode.
    pub fn from_plugin_config(
        config: &crate::config::PluginConfig,
        interactive: bool,
        visibility: ToolVisibility,
    ) -> Self {
        let mut permissions = match &config.permissions {
            Some(value) => Self::from_toml(value, interactive),
            None => Self::safe_defaults(interactive),
        };
        permissions.tool_visibility = visibility;
        permissions
    }

    /// The base and effective configs for a run: the plugin config, then the agent
    /// and CLI overlays, and the startup summary the caller prints.
    pub fn resolve_effective(
        plugin_config: &crate::config::PluginConfig,
        agent_overlay: Option<&PermissionsOverlay>,
        cli_overlay: Option<&PermissionsOverlay>,
        interactive: bool,
        visibility: ToolVisibility,
    ) -> (PermissionsConfig, PermissionsConfig, String) {
        let base = Self::from_plugin_config(plugin_config, interactive, visibility);
        let mut effective = base.clone();
        if let Some(overlay) = agent_overlay {
            effective = effective.with_overlay(overlay);
        }
        if let Some(overlay) = cli_overlay {
            effective = effective.with_overlay(overlay);
        }
        let summary = effective.summary();
        let overlay_active = agent_overlay.is_some() || cli_overlay.is_some();
        let startup_message = format!(
            "permissions policy: overlay_active={} global={} tool_rules={} nested_command_rules={}",
            overlay_active,
            summary.global.as_str(),
            summary.tool_rule_count,
            summary.nested_field_rule_count,
        );
        (base, effective, startup_message)
    }

    pub fn from_toml(value: &toml::Value, interactive: bool) -> Self {
        let Some(table) = value.as_table() else {
            return Self::safe_defaults(interactive);
        };
        let mut diagnostics = Vec::new();
        let mut global = PermissionAction::Ask;
        let mut tool_rules_map = BTreeMap::<String, PermissionAction>::new();
        let mut nested_field_rules_map: HashMap<
            String,
            HashMap<String, Vec<(String, PermissionAction)>>,
        > = HashMap::new();
        let mut decision_timeout = Some(DEFAULT_DECISION_TIMEOUT);
        for (tool_key, tool_value) in table.iter() {
            if tool_key == DECISION_TIMEOUT_KEY {
                match tool_value.as_integer() {
                    Some(0) => decision_timeout = None,
                    Some(secs) if secs > 0 => decision_timeout = Some(Duration::from_secs(secs as u64)),
                    _ => diagnostics.push(PermissionDiagnostic {
                        code: "permissions.invalid.decision_timeout",
                        message: format!(
                            "permissions.{DECISION_TIMEOUT_KEY} must be a non-negative integer number of seconds"
                        ),
                    }),
                }
                continue;
            }
            if tool_key == "*" {
                match toml_value_to_action(tool_value) {
                    Ok(action) => global = action,
                    Err(message) => diagnostics.push(PermissionDiagnostic {
                        code: "permissions.invalid.global_action",
                        message,
                    }),
                }
                continue;
            }
            let resolved_key = tool_key.as_str();
            if let Some(field_table) = tool_value.as_table() {
                for (field_name, field_value) in field_table.iter() {
                    let Some(pattern_table) = field_value.as_table() else {
                        diagnostics.push(PermissionDiagnostic { code: "permissions.invalid.nested_field_map", message: format!("permissions.{resolved_key}.{field_name} must be a map of pattern -> action") });
                        continue;
                    };
                    for (pattern, action_value) in pattern_table.iter() {
                        match toml_value_to_action(action_value) {
                            Ok(action) => {
                                nested_field_rules_map
                                    .entry(resolved_key.to_string())
                                    .or_default()
                                    .entry(field_name.to_string())
                                    .or_default()
                                    .push((pattern.to_string(), action));
                            }
                            Err(message) => diagnostics.push(PermissionDiagnostic {
                                code: "permissions.invalid.nested_field_action",
                                message: format!("{message} for pattern '{pattern}'"),
                            }),
                        }
                    }
                }
                continue;
            }
            match toml_value_to_action(tool_value) {
                Ok(action) => {
                    tool_rules_map.insert(resolved_key.to_string(), action);
                }
                Err(message) => diagnostics.push(PermissionDiagnostic {
                    code: "permissions.invalid.tool_action",
                    message: format!("{message} for key '{resolved_key}'"),
                }),
            }
        }
        Self {
            global,
            tool_rules: tool_rules_map.into_iter().collect(),
            nested_field_rules: nested_field_rules_map,
            diagnostics,
            decision_timeout,
            tool_visibility: ToolVisibility::DenyExcluded,
        }
    }

    pub fn evaluate(
        &self,
        tool_name: &str,
        args: &JsonMap<String, JsonValue>,
    ) -> PermissionDecision {
        let mut diagnostics = self.diagnostics.clone();
        let mut matched_rule = PermissionRuleMatch {
            identity: "global:*".to_string(),
            scope: "global",
            target_field: None,
            pattern: "*".to_string(),
            action: self.global,
        };

        if let Some((pattern, action)) = match_pattern(tool_name, &self.tool_rules) {
            matched_rule = PermissionRuleMatch {
                identity: format!("tool:{pattern}"),
                scope: "tool",
                target_field: None,
                pattern: pattern.to_string(),
                action,
            };
        }

        if let Some(field_rules) = self.nested_field_rules.get(tool_name) {
            let inherited = matched_rule.action;
            for (field_name, rules) in field_rules {
                let Some(raw_value) = args.get(field_name.as_str()).and_then(|v| v.as_str()) else {
                    diagnostics.push(PermissionDiagnostic {
                        code: "permissions.nested_field.missing",
                        message: format!(
                            "nested field '{field_name}' for tool '{tool_name}' missing or unreadable; \
                             using inherited decision"
                        ),
                    });
                    continue;
                };
                let normalized = raw_value.split_whitespace().collect::<Vec<_>>().join(" ");
                if let Some((pattern, action)) = match_pattern(normalized.as_str(), rules) {
                    if pattern == "*" && action == inherited {
                        diagnostics.push(PermissionDiagnostic {
                            code: "permissions.noop.nested_field.star",
                            message: format!(
                                "{tool_name}.{field_name} '*' matched but inherited decision is unchanged"
                            ),
                        });
                    }
                    matched_rule = PermissionRuleMatch {
                        identity: format!("nested:{tool_name}.{field_name}:{pattern}"),
                        scope: "nested",
                        target_field: Some(field_name.clone()),
                        pattern: pattern.to_string(),
                        action,
                    };
                }
            }
        }

        PermissionDecision {
            action: matched_rule.action,
            matched_rule,
            diagnostics,
        }
    }
    pub fn with_overlay(&self, overlay: &PermissionsOverlay) -> Self {
        let mut merged_tool_rules: BTreeMap<String, PermissionAction> =
            self.tool_rules.iter().cloned().collect();

        for (pattern, action) in &overlay.tool_rules {
            merged_tool_rules.insert(pattern.clone(), *action);
        }

        // Two-level merge: overlay wins on pattern overlap per (tool, field)
        let mut merged_nested = self.nested_field_rules.clone();
        for (tool_name, field_rules) in &overlay.nested_field_rules {
            let tool_entry = merged_nested.entry(tool_name.clone()).or_default();
            for (field_name, overlay_rules) in field_rules {
                let mut merged_rules: BTreeMap<String, PermissionAction> = tool_entry
                    .get(field_name)
                    .map(|base| base.iter().cloned().collect())
                    .unwrap_or_default();
                for (pattern, action) in overlay_rules {
                    merged_rules.insert(pattern.clone(), *action);
                }
                tool_entry.insert(field_name.clone(), merged_rules.into_iter().collect());
            }
        }

        Self {
            global: overlay.global.unwrap_or(self.global),
            tool_rules: merged_tool_rules.into_iter().collect(),
            nested_field_rules: merged_nested,
            diagnostics: self.diagnostics.clone(),
            decision_timeout: self.decision_timeout,
            tool_visibility: self.tool_visibility,
        }
    }

    /// How long an interactive permission card waits for a decision before it
    /// auto-denies. `None` waits forever.
    pub fn decision_timeout(&self) -> Option<Duration> {
        self.decision_timeout
    }

    /// Override the decision timeout. `None` waits forever.
    pub fn with_decision_timeout(mut self, timeout: Option<Duration>) -> Self {
        self.decision_timeout = timeout;
        self
    }

    pub fn summary(&self) -> PermissionsSummary {
        PermissionsSummary {
            global: self.global,
            tool_rule_count: self.tool_rules.len(),
            nested_field_rule_count: self
                .nested_field_rules
                .values()
                .flat_map(|f| f.values())
                .map(|r| r.len())
                .sum(),
        }
    }
}
