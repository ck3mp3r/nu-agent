use std::path::PathBuf;
use std::time::{Duration, Instant};

use agnt_runtime::bus::{CommandFacts, CompactionAvailability, FactRecord, McpServerUsability};
use agnt_runtime::llm::SessionCost;
use agnt_runtime::protocol::slash::SlashCommand;

use crate::runtime::compact_token_count;

use super::*;

#[derive(Debug, Clone, Default)]
pub struct StatusState {
    pub(crate) message: StatusMessage,
    pub(crate) tokens: TokenUsage,
    pub(crate) identity: IdentityState,
    pub(crate) mcp: McpSkillsState,
    /// The plugins the host reported, loaded or skipped.
    pub(crate) plugin: PluginState,
    /// Whether each gated command can run now: the runtime's answer, published as
    /// one fact, and the one input every gated command's availability derives from
    /// — so the row a surface offers and the refusal it prints cannot disagree
    /// with the runtime it asks.
    pub(crate) command_availability: CommandFacts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatusMessageKind {
    #[default]
    Neutral,
    Warning,
    /// A marker that survives turn finalize and does not expire on a timer.
    /// `TurnState::finalize` clears only `Neutral` messages, so a marker set
    /// just before `TurnRecord::Completed` is not wiped before it renders. It
    /// stays until the next turn start clears it (`LlmState::handle_start`):
    /// a stop marker that self-expires is invisible.
    Notice,
}

/// The lifetime of a neutral status message. An armed abort lives exactly as
/// long as its affordance message, so [`AbortState`](crate::state::AbortState)
/// defaults its window to this TTL.
pub(crate) const NEUTRAL_MESSAGE_TTL: Duration = Duration::from_secs(5);
const WARNING_MESSAGE_TTL: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Default)]
pub struct StatusMessage {
    status_line: String,
    kind: StatusMessageKind,
    written_at: Option<Instant>,
}

impl StatusMessage {
    pub(crate) fn status_line(&self) -> &str {
        &self.status_line
    }

    pub(crate) fn kind(&self) -> StatusMessageKind {
        self.kind
    }

    pub(crate) fn is_pending(&self) -> bool {
        self.written_at.is_some()
    }

    pub(crate) fn expired(&self, now: Instant) -> bool {
        let Some(written_at) = self.written_at else {
            return false;
        };
        let ttl = match self.kind {
            StatusMessageKind::Neutral => NEUTRAL_MESSAGE_TTL,
            StatusMessageKind::Warning => WARNING_MESSAGE_TTL,
            // A Notice has no TTL: it is cleared by the next turn start, not
            // by the clock.
            StatusMessageKind::Notice => return false,
        };
        now.duration_since(written_at) >= ttl
    }

    pub(crate) fn set_message(&mut self, message: impl Into<String>) {
        self.status_line = message.into();
        self.kind = StatusMessageKind::Neutral;
        self.written_at = Some(Instant::now());
    }

    pub(crate) fn set_warning(&mut self, message: impl Into<String>) {
        self.status_line = message.into();
        self.kind = StatusMessageKind::Warning;
        self.written_at = Some(Instant::now());
    }

    /// Set a Notice marker. It has no TTL: it stays until the next turn start
    /// clears it.
    pub(crate) fn set_notice(&mut self, message: impl Into<String>) {
        self.status_line = message.into();
        self.kind = StatusMessageKind::Notice;
        self.written_at = Some(Instant::now());
    }

    pub(crate) fn clear(&mut self) {
        self.status_line.clear();
        self.kind = StatusMessageKind::Neutral;
        self.written_at = None;
    }
}

#[derive(Debug, Clone, Default)]
pub struct IdentityState {
    pub(crate) active_agent_identity: Option<String>,
    /// The model the session runs: the bare identity plus the reasoning level
    /// its spec selected, as data. The status line derives its text from it.
    pub(crate) active_model: agnt_kernel::ActiveModel,
    pub(crate) active_persona_icon: Option<String>,
    pub(crate) agent_cycle_names: Vec<String>,
    pub(crate) instance_log_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct TokenUsage {
    pub(crate) latest_input_tokens: Option<u64>,
    pub(crate) latest_output_tokens: Option<u64>,
    pub(crate) latest_total_tokens: Option<u64>,
    /// What the newest call reported as its reasoning tokens, when it reported
    /// any. Absent stays absent: the footer invents no zero.
    pub(crate) latest_reasoning_tokens: Option<u64>,
    pub(crate) session_cost: SessionCost,
    pub(crate) context_window_max_tokens: Option<u64>,
}

impl TokenUsage {
    pub fn record_token_usage(
        &mut self,
        input_tokens: u64,
        output_tokens: u64,
        total_tokens: Option<u64>,
        reasoning_tokens: Option<u64>,
    ) {
        self.latest_input_tokens = Some(input_tokens);
        self.latest_output_tokens = Some(output_tokens);
        // An absent total is not a zero: a wire that omits it must leave the
        // displayed count alone rather than collapse it.
        if let Some(total_tokens) = total_tokens {
            self.latest_total_tokens = Some(total_tokens);
        }
        self.latest_reasoning_tokens = reasoning_tokens;
    }

    pub fn set_context_window_max_tokens(&mut self, max_tokens: Option<u64>) {
        self.context_window_max_tokens = max_tokens;
    }

    pub fn context_window_max_tokens(&self) -> Option<u64> {
        self.context_window_max_tokens
    }

    /// The token segment the status footer paints: the latest total, the share of
    /// the context window it fills when the window is known, the reasoning count
    /// when the call reported one, and the session cost when one was priced.
    pub(crate) fn status_string(&self) -> Option<String> {
        let current = self.latest_total_tokens.unwrap_or(0);
        let tokens = match self.context_window_max_tokens() {
            Some(max) if max > 0 => {
                let pct = ((current as u128).saturating_mul(100) / (max as u128)).min(100) as u64;
                format!("{} ({pct}%)", compact_token_count(current))
            }
            _ => compact_token_count(current),
        };
        let mut segments = vec![tokens];
        // An absent reasoning count joins no segment: the footer shows what the
        // wire reported and nothing else.
        if let Some(reasoning) = self.latest_reasoning_tokens {
            segments.push(format!("{reasoning} thinking"));
        }
        if let Some(cost) = self.session_cost.label() {
            segments.push(cost);
        }
        Some(segments.join(" · "))
    }
}

impl IdentityState {
    pub(crate) fn active_agent_identity(&self) -> Option<&str> {
        self.active_agent_identity.as_deref()
    }

    fn set_active_model(&mut self, model: agnt_kernel::ActiveModel) {
        self.active_model = model;
    }

    fn set_active_persona_icon(&mut self, icon: Option<String>) {
        self.active_persona_icon = icon;
    }

    pub(crate) fn set_instance_log_path(&mut self, path: Option<PathBuf>) {
        self.instance_log_path = path;
    }
}

impl StatusState {
    /// Fold one kernel-state snapshot. Returns whether it changed the display.
    pub fn reduce_fact_record(&mut self, fact: FactRecord) -> bool {
        match fact {
            FactRecord::ActiveModelIdentity(model) => {
                self.identity.set_active_model(model);
                true
            }
            FactRecord::ActiveAgentIdentity(identity) => {
                self.identity.active_agent_identity = Some(identity);
                true
            }
            FactRecord::ActivePersonaIcon(icon) => {
                self.identity.set_active_persona_icon(icon);
                true
            }
            FactRecord::ContextWindowMaxTokens(tokens) => {
                self.tokens.set_context_window_max_tokens(tokens);
                true
            }
            FactRecord::McpServerState {
                server,
                state,
                error,
            } => {
                let mapped = match state {
                    McpServerUsability::Enabled => McpServerUsabilityState::Enabled,
                    McpServerUsability::Disabled => McpServerUsabilityState::Disabled,
                    McpServerUsability::Failed => McpServerUsabilityState::Failed,
                };
                self.mcp
                    .set_mcp_server_state_by_name_with_reason(&server, mapped, error);
                true
            }
            FactRecord::McpVisibleToolTotal(total) => {
                self.mcp.set_llm_visible_mcp_tool_count(total);
                true
            }
            FactRecord::McpVisibleToolCount { server, count } => {
                self.mcp
                    .set_mcp_visible_tool_count_by_server_name(&server, count);
                true
            }
            FactRecord::McpVisibleToolNames { server, names } => {
                self.mcp
                    .set_mcp_visible_tool_names_by_server_name(&server, names);
                true
            }
            FactRecord::CommandAvailability(facts) => {
                let changed = self.command_availability != facts;
                self.command_availability = facts;
                changed
            }
            FactRecord::PluginLoaded {
                name,
                version,
                capabilities,
                tools,
                commands,
            } => {
                self.plugin
                    .set_plugin_loaded(name, version, capabilities, tools, commands);
                true
            }
            FactRecord::PluginSkipped { name, error } => {
                self.plugin.set_plugin_skipped(name, error);
                true
            }
            FactRecord::WorkerPhase(_)
            | FactRecord::PermissionGate(_)
            | FactRecord::SessionUsage(_) => false,
        }
    }
}

// region:    --- Availability

/// Whether a command can run now, and why not when it cannot.
///
/// The runtime ships the disposition; the reason is the runtime's own text,
/// borrowed so the row a surface offers and the line a refusal prints are one
/// sentence, not two copies of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Availability<'a> {
    Available,
    Unavailable(&'a str),
}

impl<'a> From<&'a CompactionAvailability> for Availability<'a> {
    fn from(availability: &'a CompactionAvailability) -> Self {
        match availability {
            CompactionAvailability::Available => Self::Available,
            CompactionAvailability::Unavailable(reason) => Self::Unavailable(reason),
        }
    }
}

/// Whether a command can run now, derived from the facts the surface holds.
///
/// A surface asks this before it offers a command's row and before it submits the
/// command. A command that gains a gate adds one arm to the impl below; the row
/// builders and every submit lane stay as they are.
pub(crate) trait CommandAvailability {
    fn availability<'a>(&self, status: &'a StatusState) -> Availability<'a>;
}

impl CommandAvailability for SlashCommand {
    fn availability<'a>(&self, status: &'a StatusState) -> Availability<'a> {
        match self {
            // Each gated command reads its own field of the one pair the runtime
            // publishes, so no row can disagree with the read it came from.
            Self::Compact => Availability::from(&status.command_availability.compact),
            Self::Uncompact => Availability::from(&status.command_availability.uncompact),
            Self::Mcp
            | Self::Help
            | Self::Stats
            | Self::Status
            | Self::Models
            | Self::Agent
            | Self::New
            | Self::Session
            | Self::Theme
            | Self::Skills
            | Self::Plugins => Availability::Available,
        }
    }
}

// endregion: --- Availability
