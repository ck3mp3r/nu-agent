//! The state value's own vocabulary: phases, statuses, queued rows, the abort
//! arm, and the palette/panel enumerations the surface derives from.

use std::time::{Duration, Instant};

use agnt_kernel::{PluginCapability, PluginCommandSummary};
use agnt_render::catalog::panel::{
    MCP_ICON_CONNECTING, MCP_ICON_DISABLED, MCP_ICON_ENABLED, MCP_ICON_FAILED,
    MCP_STATE_CONNECTING, MCP_STATE_DISABLED, MCP_STATE_ENABLED, MCP_STATE_FAILED,
};

use crate::state::status::NEUTRAL_MESSAGE_TTL;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiPhase {
    Idle,
    Busy,
    AbortPending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscriptRole {
    User,
    Assistant,
    System,
    Compaction,
    Tool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptStatus {
    Queued,
    InProgress,
    Done,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolCallStatus {
    InProgress,
    Done,
    Failed,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompactionStatus {
    InProgress,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactionLine {
    pub source: String,
    pub status: CompactionStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandPaletteAction {
    Compact,
    Help,
    Status,
    Mcps,
    Skills,
    Plugins,
    Models,
    Agents,
    Sessions,
    Theme,
    Tools,
}

impl CommandPaletteAction {
    pub const PALETTE_ACTIONS: &[CommandPaletteAction] = &[
        Self::Help,
        Self::Status,
        Self::Mcps,
        Self::Skills,
        Self::Plugins,
        Self::Models,
        Self::Agents,
        Self::Sessions,
        Self::Theme,
        Self::Tools,
    ];

    /// The launcher row this action draws, as the words the palette's table prints. The
    /// words are the render layer's, so `LAUNCHER_ROWS` carries them for both surfaces, and
    /// the row's own position in the palette's order is the key this action reads.
    ///
    /// `Compact` is the one action the launcher does not list — a user types
    /// `/compact` — so it names no row and keeps its own words.
    fn row(&self) -> Option<&'static agnt_render::catalog::picker::LauncherRow> {
        let position = match self {
            Self::Compact => return None,
            Self::Help => 0,
            Self::Status => 1,
            Self::Mcps => 2,
            Self::Skills => 3,
            Self::Plugins => 4,
            Self::Models => 5,
            Self::Agents => 6,
            Self::Sessions => 7,
            Self::Theme => 8,
            Self::Tools => 9,
        };
        agnt_render::catalog::picker::LAUNCHER_ROWS.get(position)
    }

    pub(crate) fn label(&self) -> &'static str {
        self.row().map_or("/compact", |row| row.label)
    }

    pub(crate) fn summary(&self) -> &'static str {
        self.row().map_or("Run /compact now", |row| row.summary)
    }

    pub fn info_panel(&self) -> Option<InfoPanel> {
        match self {
            Self::Compact => None,
            Self::Help => Some(InfoPanel::Help),
            Self::Status => Some(InfoPanel::Status),
            Self::Mcps => Some(InfoPanel::Mcps),
            Self::Skills => Some(InfoPanel::Skills),
            Self::Plugins => Some(InfoPanel::Plugins),
            Self::Models => None,
            Self::Agents => None,
            Self::Sessions => None,
            Self::Theme => None,
            Self::Tools => Some(InfoPanel::Tools),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoPanel {
    Help,
    Status,
    Mcps,
    Skills,
    Plugins,
    Tools,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoverableSkill {
    pub source_priority: u8,
    pub source: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerState {
    pub name: String,
    pub state: McpServerUsabilityState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpToggleRequest {
    pub server_name: String,
    pub enable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpServerUsabilityState {
    Enabled,
    Disabled,
    Failed,
    /// The server's connect is still in flight: no outcome yet.
    Connecting,
}

impl McpServerUsabilityState {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Enabled => MCP_STATE_ENABLED,
            Self::Disabled => MCP_STATE_DISABLED,
            Self::Failed => MCP_STATE_FAILED,
            Self::Connecting => MCP_STATE_CONNECTING,
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            Self::Enabled => MCP_ICON_ENABLED,
            Self::Disabled => MCP_ICON_DISABLED,
            Self::Failed => MCP_ICON_FAILED,
            Self::Connecting => MCP_ICON_CONNECTING,
        }
    }
}

/// Where one plugin row stands: the load has not resolved it yet, the host
/// loaded it, or the host skipped it.
///
/// A plugin has no toggle, so the state carries the whole disposition: `Skipped`
/// is the plugin the host refused, and the entry's `error` is the reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PluginRowState {
    /// The session's plugin load has not resolved this plugin yet.
    Loading,
    /// The host loaded the plugin.
    Loaded,
    /// The host skipped the plugin.
    Skipped,
}

/// One plugin the host reported, or the session's directory declared: what it
/// declares about itself, and where it stands.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PluginEntry {
    pub name: String,
    pub version: String,
    pub capabilities: Vec<PluginCapability>,
    pub tools: Vec<String>,
    /// The commands the session registered for this plugin, in declaration order.
    pub commands: Vec<PluginCommandSummary>,
    pub state: PluginRowState,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedPrompt {
    pub id: u64,
    pub prompt_text: String,
    pub status: PromptStatus,
    /// The footer facts the submit boundary stamped: carried from the enqueue
    /// to the transcript row, verbatim.
    pub facts: PromptFacts,
}

/// The footer facts one submission carries from its boundary to its row.
///
/// The submit instant and the identities active when the prompt was accepted.
/// Every field is what the boundary knew: an unknown fact stays absent, and the
/// row it reaches carries exactly this.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PromptFacts {
    pub millis: Option<i64>,
    pub model: Option<String>,
    pub agent: Option<String>,
}

impl PromptFacts {
    /// Fold `later` into `self`: the first `Some` per field wins, in queue order.
    pub fn merge_first_some(&mut self, later: &PromptFacts) {
        if self.millis.is_none() {
            self.millis = later.millis;
        }
        if self.model.is_none() {
            self.model.clone_from(&later.model);
        }
        if self.agent.is_none() {
            self.agent.clone_from(&later.agent);
        }
    }
}

/// One prompt taken for immediate execution: its text and the facts its submit
/// boundary stamped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImmediateSubmission {
    pub text: String,
    pub facts: PromptFacts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCallLine {
    pub id: u64,
    pub status: ToolCallStatus,
    key: agnt_runtime::protocol::events::ToolCallId,
    pub block_index: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbortState {
    pub pending: bool,
    pub confirmation_marker: u64,
    /// An armed abort lost its turn to the settle before the confirming press
    /// arrived. The notice the user is owed is spent by the first press that
    /// lands on an idle surface.
    pub settle_notice: bool,
    /// When the arm was stamped, if it is armed.
    pub armed_at: Option<Instant>,
    /// How long an armed abort stays executable. The arm lives exactly as long
    /// as its affordance message, so this is the Neutral message TTL; tests set
    /// a shorter window on the field.
    pub arm_window: Duration,
}

impl Default for AbortState {
    fn default() -> Self {
        Self {
            pending: false,
            confirmation_marker: 0,
            settle_notice: false,
            armed_at: None,
            arm_window: NEUTRAL_MESSAGE_TTL,
        }
    }
}

impl AbortState {
    /// True only if the arm is stamped AND its message lifetime is not over.
    /// The press that finds an expired arm disarms it and re-arms instead of
    /// executing.
    pub fn arm_live(&self) -> bool {
        match self.armed_at {
            Some(armed_at) => armed_at.elapsed() < self.arm_window,
            None => false,
        }
    }
}

impl ToolCallLine {
    /// Build a row from the call it represents: the key is the live call's own
    /// id, adopted at construction and never replaced.
    pub(crate) fn new(
        id: u64,
        status: ToolCallStatus,
        key: agnt_runtime::protocol::events::ToolCallId,
        block_index: Option<usize>,
    ) -> Self {
        Self {
            id,
            status,
            key,
            block_index,
        }
    }

    /// The call this row represents.
    pub(crate) fn key(&self) -> &agnt_runtime::protocol::events::ToolCallId {
        &self.key
    }
}
