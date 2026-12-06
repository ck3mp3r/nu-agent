//! The plugin manifest: what a plugin declares about itself, as data.
//!
//! A plugin is a script the host loads once per session. Its declaration is one
//! record — a name, a version, the capabilities it brings, the tools it exposes
//! and the slash commands it declares — and this module is that record as the
//! kernel sees it: identity, an exhaustive capability enum, and the tool and
//! command payloads the model and the surface read. No engine type and no
//! rendered line lives here: a host converts its own engine types into this
//! vocabulary at the boundary, and every seam matches the enum instead of
//! reading text.
//!
//! The wire name becomes the variant in one place — the capability's own name
//! table — which the parser and the serializer both read, so one capability
//! cannot mean two things.

use std::str::FromStr;

// region:    --- Types

/// Every capability a plugin can declare.
///
/// The enum is exhaustive on purpose: each seam classifies a declared capability
/// by matching it, so adding a variant fails to compile at every seam that has
/// not handled it yet.
///
/// Every lifecycle variant's wire name is `on_` plus the event's past-tense verb,
/// so the name says when the plugin is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PluginCapability {
    /// The plugin augments the prompt before every model call.
    OnPrompt,
    /// The plugin is told when a turn starts.
    OnTurnStarted,
    /// The plugin is told when a turn completes. Its failure fails the turn, so
    /// a handler that must land a write is never fire-and-forget.
    OnTurnCompleted,
    /// The plugin is told when a tool call starts.
    OnToolStarted,
    /// The plugin is told when a tool call completes.
    OnToolCompleted,
    /// The plugin is told when a session starts.
    OnSessionStarted,
    /// The plugin is told when a session ends.
    OnSessionEnded,
    /// The plugin is told when the agent asks permission for a tool call.
    OnPermissionRequested,
    /// The plugin is told when a permission request is not answered in time.
    OnPermissionDecisionTimedOut,
    /// The plugin is told when a permission request is answered.
    OnPermissionDecisionSubmitted,
    /// The plugin is told when a permission request is dropped without an answer.
    OnPermissionDecisionIgnored,
    /// The plugin is told when a permission request is cancelled.
    OnPermissionRequestCancelled,
    /// The plugin is told when a permission request is resolved without asking.
    OnPermissionAutoResolved,
    /// The plugin is told when compaction starts.
    OnCompactionStarted,
    /// The plugin is told when compaction completes.
    OnCompactionCompleted,
    /// The plugin is told when compaction fails.
    OnCompactionFailed,
    /// The plugin is told when the session switches to another agent.
    OnAgentSwitched,
    /// The plugin is told when the session switches to another model.
    OnModelSwitched,
    /// The plugin is told when the host has loaded the session's plugins.
    OnAgentStarted,
    /// The plugin is told when the surface ends the session.
    OnAgentStopped,
}

/// One tool a plugin exposes.
///
/// `parameters` is the tool's JSON Schema as a JSON value — the shape every
/// model-facing tool catalog speaks. This is kernel data, not a rig
/// `ToolDefinition`: the host adapts it to the catalog at its registration
/// boundary, the same way a resolved closure becomes a tool definition.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PluginTool {
    /// The tool's name: its identity in the catalog and the name the model calls.
    pub name: String,
    /// What the tool does, as the model reads it.
    pub description: String,
    /// The tool's parameters, as a JSON Schema object.
    pub parameters: serde_json::Value,
    /// The command that renders this tool's pre-gate card, when the tool draws
    /// one. A tool that declares no preview draws no card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
    /// Whether the tool's preview depends on the viewport width, so the host draws
    /// it again when the width changes. A tool that declares no `redraw` keeps its
    /// preview still: declaring a preview says a card is drawn, never that the
    /// card changes with the width.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub redraw: bool,
}

/// One slash command a plugin declares.
///
/// A command is a named instruction the user invokes with a `/` label. It names
/// no handler: the model drives the command's tools through the existing tool
/// seam, so a command is kernel data and nothing else.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PluginCommand {
    /// The command's label, without the leading `/` the surface renders.
    pub name: String,
    /// What the command does, as the surface lists it.
    pub description: String,
    /// The text the model is told when the command runs.
    pub instruction: String,
    /// The tool names the command advertises: display and validation only. The
    /// model drives those tools through the tool seam, so a name here never
    /// activates one.
    pub tools: Vec<String>,
}

/// One registered slash command, as a surface lists it.
///
/// A command's instruction and tool names are the host's registration payload:
/// a surface that offers the command needs the label the user types and the
/// sentence that says what it does, so the record carries those two and nothing
/// else.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PluginCommandSummary {
    /// The command's label, without the leading `/` the surface renders.
    pub name: String,
    /// What the command does, as the surface lists it.
    pub description: String,
}

/// What a plugin declares about itself: identity, the capabilities it brings,
/// the tools it exposes, and the slash commands it declares.
///
/// The manifest is the whole contract between a plugin script and the host.
/// Registration, prompt filtering and lifecycle dispatch all read it; none of
/// them writes to it, and none of them learns anything the script did not
/// declare.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PluginManifest {
    /// The plugin's name, as the script declares it.
    pub name: String,
    /// The plugin's own version string. The host carries it; it does not
    /// interpret it.
    pub version: String,
    /// The capabilities the plugin declares, in declaration order.
    pub capabilities: Vec<PluginCapability>,
    /// The tools the plugin declares, in declaration order. This list is the
    /// only tool declaration: it is the authority for what the host registers,
    /// and a plugin that declares no tool leaves it empty.
    pub tools: Vec<PluginTool>,
    /// The slash commands the plugin declares, in declaration order. Empty for a
    /// plugin that declares none.
    #[serde(default)]
    pub commands: Vec<PluginCommand>,
}

/// A declared capability name that matches no variant.
///
/// The parse fails instead of defaulting, so a manifest that misspells a
/// capability is a load failure rather than a plugin with a capability nobody
/// knew it asked for.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{declared}` names no plugin capability")]
pub struct UnknownCapability {
    /// The text the manifest declared.
    declared: String,
}

// endregion: --- Types

// region:    --- Impls

impl PluginCapability {
    /// Every capability, in declaration order.
    const ALL: [Self; 20] = [
        Self::OnPrompt,
        Self::OnTurnStarted,
        Self::OnTurnCompleted,
        Self::OnToolStarted,
        Self::OnToolCompleted,
        Self::OnSessionStarted,
        Self::OnSessionEnded,
        Self::OnPermissionRequested,
        Self::OnPermissionDecisionTimedOut,
        Self::OnPermissionDecisionSubmitted,
        Self::OnPermissionDecisionIgnored,
        Self::OnPermissionRequestCancelled,
        Self::OnPermissionAutoResolved,
        Self::OnCompactionStarted,
        Self::OnCompactionCompleted,
        Self::OnCompactionFailed,
        Self::OnAgentSwitched,
        Self::OnModelSwitched,
        Self::OnAgentStarted,
        Self::OnAgentStopped,
    ];

    /// The capability's wire name: the text a manifest declares and the text
    /// JSON carries.
    ///
    /// The one place the text lives. The parser and the serializer both read it,
    /// and a host that names the capability in a diagnostic reads it here instead
    /// of formatting the variant.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OnPrompt => "on_prompt",
            Self::OnTurnStarted => "on_turn_started",
            Self::OnTurnCompleted => "on_turn_completed",
            Self::OnToolStarted => "on_tool_started",
            Self::OnToolCompleted => "on_tool_completed",
            Self::OnSessionStarted => "on_session_started",
            Self::OnSessionEnded => "on_session_ended",
            Self::OnPermissionRequested => "on_permission_requested",
            Self::OnPermissionDecisionTimedOut => "on_permission_decision_timed_out",
            Self::OnPermissionDecisionSubmitted => "on_permission_decision_submitted",
            Self::OnPermissionDecisionIgnored => "on_permission_decision_ignored",
            Self::OnPermissionRequestCancelled => "on_permission_request_cancelled",
            Self::OnPermissionAutoResolved => "on_permission_auto_resolved",
            Self::OnCompactionStarted => "on_compaction_started",
            Self::OnCompactionCompleted => "on_compaction_completed",
            Self::OnCompactionFailed => "on_compaction_failed",
            Self::OnAgentSwitched => "on_agent_switched",
            Self::OnModelSwitched => "on_model_switched",
            Self::OnAgentStarted => "on_agent_started",
            Self::OnAgentStopped => "on_agent_stopped",
        }
    }
}

// endregion: --- Impls

// region:    --- Froms

impl FromStr for PluginCapability {
    type Err = UnknownCapability;

    fn from_str(declared: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|capability| capability.as_str() == declared)
            .ok_or_else(|| UnknownCapability {
                declared: declared.to_string(),
            })
    }
}

// endregion: --- Froms

// region:    --- Serde

impl serde::Serialize for PluginCapability {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> serde::Deserialize<'de> for PluginCapability {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let declared = String::deserialize(deserializer)?;
        Self::from_str(&declared).map_err(serde::de::Error::custom)
    }
}

// endregion: --- Serde
