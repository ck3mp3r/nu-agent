//! The loop's channel: the messages `update` folds, in the loop's own words.
//!
//! The vocabulary is the TUI's, deliberately reduced: a key is the surface key
//! the reducer interprets, decided here so no terminal library type travels with
//! it, and a paste is the text the terminal bracketed for us. The names are the
//! loop's because the two surfaces decode independently: a key the TUI learns
//! tomorrow is a key the loop learns tomorrow, in its own enum.

use agnt_kernel::{PermissionRecord, PromptStamps, ToolPermissionRow, Usage};
use agnt_runtime::protocol::picker::{AgentPickerOption, ModelPickerOption};
use agnt_runtime::protocol::skills::DiscoverableSkill;
use agnt_runtime::session::SessionInfo;
use agnt_runtime::tools::mcp::runtime::McpServerLifecycle;

use crate::transcript_view::StreamedRows;

use super::facts::{PluginCell, SessionFacts};
use super::report::SwitchReport;
use super::selector::SelectorKind;
use super::status::LoopStatus;

// region:    --- Types

/// What one turn leaves for the loop: the rows its frame holds, and what each of
/// its calls reported.
///
/// A turn can hold more than one call — a retried attempt, a tool round trip — so
/// the usage is one entry per call, in stream order: the loop folds each entry
/// through the runtime's own accumulator, which is the accounting rule the TUI
/// keeps too.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnReport {
    /// The rows the loop paints, or the reason it settled none.
    pub rows: core::result::Result<Vec<String>, String>,
    /// One entry per call the turn's stream completed.
    pub usage: Vec<Usage>,
}

/// One turn the loop asks the mode to run: the prompt a submission became, and
/// the footer facts its accept knew.
///
/// The facts ride here because the turn starts later than the submission was
/// accepted: the session's identity pair can move between the two, and a prompt
/// states the pair that accepted it, never the pair that reads it. The stamp stays
/// absent for a surface submit — a prompt's instant is the record's fact, published
/// by the boundary that accepted it, and a reading taken here would be a surface-side
/// clock.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TurnRequest {
    /// The prompt text, as the surface accepted it.
    pub prompt: String,
    /// The identity pair and stamp the accept knew.
    pub stamps: PromptStamps,
}

/// A key the loop interprets.
///
/// One variant per key the TUI's `Key` carries, so the two surfaces answer the
/// same terminal the same way. The terminal decides which one it is; what a key
/// means belongs to `update`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoopKey {
    Char(char),
    Enter,
    AltEnter,
    ShiftEnter,
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Up,
    Down,
    PageUp,
    PageDown,
    CtrlU,
    CtrlD,
    CtrlP,
    CtrlN,
    CtrlJ,
    CtrlK,
    CtrlT,
    Tab,
    BackTab,
    Esc,
    CtrlC,
}

/// One message on the loop's channel.
///
/// Everything the loop reacts to is one of these: the reader's terminal events
/// and the effects the executor resolves. A producer ships the data it owns and
/// the loop derives the display, so no rendered row rides here — the transcript
/// frame carries the rows the drawer planned for it, which is the payload a
/// paint needs and nothing more.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LoopMsg {
    /// A key the terminal delivered, already decoded.
    Key(LoopKey),
    /// Text the terminal bracketed as one paste.
    Paste(String),
    /// The terminal's cell grid changed: the composer line repaints at the new
    /// width.
    ///
    /// The width rides the message because `update` and the views are pure: a
    /// view that called the terminal for its own size would be the IO the
    /// architecture forbids.
    Resize { columns: u16, rows: u16 },
    /// The animation's own beat, while a turn runs: the loop holds one spinner frame
    /// in its footer, and this is the message that steps it.
    ///
    /// The loop repaints on messages alone, so nothing would move a busy indicator
    /// between the records a turn publishes. The host produces this beat itself, on the
    /// shared footer model's cadence, and nothing else in the loop sends one.
    Tick,
    /// A turn settled: these are the rows the drawer planned for its frame, and
    /// the usage each of its calls reported.
    Transcript {
        rows: Vec<String>,
        usage: Vec<Usage>,
    },
    /// The running turn's fold grew these rows.
    ///
    /// The finished half is the transcript region's — each row lands here once —
    /// and the open tail is the rows of the entries the turn still owns, which
    /// the live block draws in place of the tail it drew before.
    Frame(StreamedRows),
    /// A turn ended without a settle worth painting, and this is why.
    ///
    /// The usage rides here too: a call that finished before the turn failed spent
    /// tokens and money the footer reports.
    TurnFailed { reason: String, usage: Vec<Usage> },
    /// A command the mode served answered with these rows, and what its own calls
    /// spent.
    ///
    /// A command is no turn: its rows are the host's to paint and its spend is the
    /// footer's, but the line, the queue, and the cancel gesture keep the state they
    /// hold — a command a turn held back is served after that turn, while the turn the
    /// settle drained owns the line.
    Command {
        rows: Vec<String>,
        usage: Vec<Usage>,
    },
    /// The mode minted a fresh session, so this surface now shows a new one.
    ///
    /// The display the session that left was showing is settled, and the host starts
    /// the new session's pane on the banner the first one opened with.
    SessionStarted,
    /// The runtime narrated a warning.
    ///
    /// A warning is transient footer state and never a transcript row, so nothing here
    /// is painted as content: the status line carries the sentence while it shows.
    Warning(String),
    /// The runtime published a permission record: an ask opens the gate the
    /// user answers, and the record that ends an ask collapses the gate it
    /// names.
    ///
    /// The record is the kernel's own, so the decision the loop returns is the
    /// record's settle and no second translation sits between the two.
    Gate(Box<PermissionRecord>),
    /// Open a picker: the loop builds the kind's pool from the catalogs the mode
    /// handed it, and the selector takes the keyboard.
    ///
    /// The kind rides the message rather than the rows, because the rows are the
    /// loop's own: a pool is data it already holds, and which pool a key opened is
    /// the only fact the decision needs.
    Open(SelectorKind),
    /// The model catalog the runtime read again: the loop's model pool becomes the
    /// rows these options build, and every other pool keeps the rows it holds.
    ModelPool(Vec<ModelPickerOption>),
    /// The persona catalog the runtime read again: the loop's agent pool becomes the
    /// rows these options build, and every other pool keeps the rows it holds.
    AgentPool(Vec<AgentPickerOption>),
    /// The session listing the runtime read again: the loop's session pool becomes
    /// the rows these entries build, and every other pool keeps the rows it holds.
    SessionPool(Vec<SessionInfo>),
    /// The palette confirmed a command this surface does not run, and the label
    /// names which. A typed line the mode refuses arrives the same way.
    ///
    /// The label rides here rather than a composed sentence: what the row says is
    /// the view's, and the loop only knows which command was refused.
    CommandUnrun(String),
    /// The mode answered a confirmed picker row: what the switch it applied did.
    ///
    /// The report is the mode's, not the loop's — the mode holds the runtime the
    /// switch moves — and it carries the facts the switch moved, or the reason
    /// nothing became active. The status line reads the facts; a session switch
    /// also carries the transcript the surface moved to, and the host paints that.
    SwitchApplied(SwitchReport),
    /// The mode named the identity pair the session runs as: the status line's
    /// facts, filled once at loop start and moved by every switch report.
    Status(LoopStatus),
    /// The mode read the session's facts for `/status`: the panel takes the composer's place
    /// and paints the cells, so a fact never costs a turn.
    StatusBlock(SessionFacts),
    /// `/stats` was confirmed: the band under the status line toggles.
    ///
    /// The band is a reading of the counters the loop holds, so the press carries
    /// no data and no fact block is painted for it.
    ToggleStats,
    /// The mode read the MCP servers the session configures: the panel takes the composer's
    /// place and paints one row per server, so a server that is off or failed is a fact the
    /// user sees. A toggle's answer is the same message carrying the refreshed read.
    McpBlock(Vec<McpServerLifecycle>),
    /// The mode read the skill catalog the session's working directory declares.
    SkillsBlock(Vec<DiscoverableSkill>),
    /// The mode read the plugins the session's host loaded or skipped.
    PluginsBlock(Vec<PluginCell>),
    /// The mode read the active persona's tool catalog, one row per actionable tool: the
    /// panel takes the composer's place and paints the kernel rows as they are.
    ToolsBlock(Vec<ToolPermissionRow>),
    /// The mode answered `/help`: the panel paints the rows the loop holds — its own
    /// commands and its own keys.
    Help,
    /// The mode resolved a submission into a prompt: a plugin command is a turn,
    /// never a command, so the loop runs it exactly as a typed draft.
    RunTurn(String),
}

/// What the mode posts to the loop besides keys.
///
/// The loop reads one channel, so everything a mode hands it arrives the same
/// way: a turn the mode ran beside the loop and the identity pair the session runs
/// as. The vocabulary is the loop's, so the mapping onto a `LoopMsg` lives here
/// too.
#[derive(Debug, Clone, PartialEq)]
pub enum LoopPosting {
    /// A turn the mode ran settled with this report — the rows its frame holds and
    /// what its calls spent — or with the reason it settled none.
    Turn(TurnReport),
    /// The rows the running turn's fold has not handed over yet.
    ///
    /// A turn's records fold on the mode's side, where the bus is; the rows they
    /// planned reach the loop here, as they land, so the loop paints a turn while
    /// it runs instead of at its settle.
    Frame(StreamedRows),
    /// The identity pair the session runs as, read from the runtime the mode
    /// holds before the loop takes a key.
    Status(LoopStatus),
    /// The session's facts, read for `/status` after the command was confirmed.
    StatusBlock(SessionFacts),
    /// `/stats` was confirmed: the band under the status line toggles.
    ToggleStats,
    /// The MCP servers the session configures, read for `/mcp`.
    McpBlock(Vec<McpServerLifecycle>),
    /// The skill catalog, read for `/skills`.
    SkillsBlock(Vec<DiscoverableSkill>),
    /// The plugins the host loaded or skipped, read for `/plugins`.
    PluginsBlock(Vec<PluginCell>),
    /// The active persona's tool catalog, read for `/tools`.
    ToolsBlock(Vec<ToolPermissionRow>),
    /// `/help` was confirmed: the panel paints the rows the loop holds itself.
    Help,
    /// The command this surface does not run, named so the loop states it rather
    /// than clearing the line in silence.
    CommandUnrun(String),
    /// A command the mode served answered with these rows, and what its own calls
    /// spent. It is no turn settle: nothing the line owns moves for it.
    Command {
        rows: Vec<String>,
        usage: Vec<Usage>,
    },
    /// The mode minted a fresh session with `/new`.
    SessionStarted,
    /// The runtime narrated a warning: footer state, never a transcript row.
    Warning(String),
    /// The prompt the mode resolved a submission into: a plugin command is a turn.
    RunTurn(String),
    /// A command the mode serves by opening the picker its pool names.
    Open(SelectorKind),
    /// The model catalog, read again so the loop's model pool is the fresh one.
    ModelPool(Vec<ModelPickerOption>),
    /// The persona catalog, read again so the loop's agent pool is the fresh one.
    AgentPool(Vec<AgentPickerOption>),
    /// The session listing, read again so the loop's session pool is the fresh one.
    SessionPool(Vec<SessionInfo>),
}

// endregion: --- Types

// region:    --- Constructors

impl TurnReport {
    /// A report over `rows`, with the usage each of the turn's calls reported.
    pub fn new(rows: core::result::Result<Vec<String>, String>, usage: Vec<Usage>) -> Self {
        Self { rows, usage }
    }
}

// endregion: --- Constructors

// region:    --- Impls

impl TurnReport {
    /// The message this report becomes on the loop's channel.
    ///
    /// A turn that settled nothing still hands over its usage: a call that finished
    /// before the turn failed was charged, and the footer reports what was spent.
    pub(crate) fn into_msg(self) -> LoopMsg {
        match self.rows {
            Ok(rows) => LoopMsg::Transcript {
                rows,
                usage: self.usage,
            },
            Err(reason) => LoopMsg::TurnFailed {
                reason,
                usage: self.usage,
            },
        }
    }
}

impl LoopPosting {
    /// The message this posting becomes on the loop's channel.
    pub(crate) fn into_msg(self) -> LoopMsg {
        match self {
            Self::Turn(report) => report.into_msg(),
            Self::Frame(rows) => LoopMsg::Frame(rows),
            Self::Status(status) => LoopMsg::Status(status),
            Self::StatusBlock(facts) => LoopMsg::StatusBlock(facts),
            Self::ToggleStats => LoopMsg::ToggleStats,
            Self::McpBlock(servers) => LoopMsg::McpBlock(servers),
            Self::SkillsBlock(skills) => LoopMsg::SkillsBlock(skills),
            Self::PluginsBlock(plugins) => LoopMsg::PluginsBlock(plugins),
            Self::ToolsBlock(rows) => LoopMsg::ToolsBlock(rows),
            Self::Help => LoopMsg::Help,
            Self::CommandUnrun(label) => LoopMsg::CommandUnrun(label),
            Self::Command { rows, usage } => LoopMsg::Command { rows, usage },
            Self::SessionStarted => LoopMsg::SessionStarted,
            Self::Warning(text) => LoopMsg::Warning(text),
            Self::RunTurn(prompt) => LoopMsg::RunTurn(prompt),
            Self::Open(kind) => LoopMsg::Open(kind),
            Self::ModelPool(models) => LoopMsg::ModelPool(models),
            Self::AgentPool(agents) => LoopMsg::AgentPool(agents),
            Self::SessionPool(sessions) => LoopMsg::SessionPool(sessions),
        }
    }
}

// endregion: --- Impls

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/tty_loop/msg/tools.rs"]
mod tools_test;

// endregion: --- Tests
