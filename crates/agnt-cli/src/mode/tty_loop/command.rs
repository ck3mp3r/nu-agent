//! The mode's half of a confirmed palette row: the command the user picked.
//!
//! A palette row is the runtime's slash protocol, so the mode is the end that
//! parses it — once, at this boundary — and serves the class the parse names.
//! Every command lands in exactly one bucket:
//!
//! - **dispatch**: `/compact`, `/uncompact`, `/new` reach the worker through
//!   [`CommandRouter`], the same vocabulary the orchestrator loop owner uses.
//! - **text**: `/status`, `/mcp`, `/skills`, `/plugins`, `/tools` read the runtime's
//!   cells and post them; the surface draws the words.
//! - **toggle**: `/stats` posts the press alone: the band under the status line is
//!   a reading of the counters the loop holds, so the mode reads nothing for it.
//! - **open**: a picker-backed command is answered by the loop's own palette rows
//!   (`SelectorStep::Catalog`), so it never reaches this module.
//! - **help**: `/help` names the rows the loop holds itself.
//!
//! A panel's toggle press is no command and reaches this module all the same: the `/mcp`
//! table asks the mode to enable or disable the server it highlights, and the runtime's own
//! management capability is what performs it.
//!
//! The match carries no wildcard arm: each command is named, so a command added to
//! the grammar lands in a bucket here instead of falling into a default. A typed
//! line the palette's rows no longer cover is the one submission this surface
//! states it does not run.
//!
//! A plugin command is none of these: it is an instruction the model is told, so
//! it becomes a turn.
//!
//! The one-rewrite-at-a-time guard is the host's select loop. A dispatch is
//! awaited inside one arm, so no turn runs while it runs and no second dispatch
//! can overlap it; a command that arrives mid-turn waits in its channel and is
//! served when the turn settles. The select loop's turn order is the queue.

use std::sync::mpsc::Sender;

use agnt_runtime::conversation::contracts::{PluginSession, RuntimeAccess};
use agnt_runtime::orchestrator::events::WorkerCommand;
use agnt_runtime::orchestrator::turn_outcome::TurnResult;
use agnt_runtime::orchestrator::{CommandRouter, DispatchSources, NoAgentSwitchHook};
use agnt_runtime::protocol::McpManagement;
use agnt_runtime::protocol::ToolPermissionSnapshot;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::protocol::events::{CompactionSource, NarrationEvent, NoticeKind, Usage};
use agnt_runtime::protocol::model_switching::ModelSwitching;
use agnt_runtime::protocol::picker::AgentPickerOption;
use agnt_runtime::protocol::skills::{DiscoverableSkill, discover_skill_catalog_for_cwd};
use agnt_runtime::protocol::slash::{
    SlashCommand, SlashParseResult, parse_slash_command, resolve_plugin_prompt,
};
use agnt_runtime::session::management::{SessionPersistence, SessionState};
use agnt_tty::{LoopPosting, LoopStatus, SelectorKind, SessionFacts};

use super::super::drain::{DRAIN_SETTLE, record_usage};
use super::super::tty::TtyModeOptions;
use super::selection::fold_rows;

// region:    --- Functions

/// Serve the command a confirmed palette row named.
///
/// The parse happens here and nowhere else: the class a command belongs to is the
/// runtime's own grammar's answer, so no consumer re-derives it from a rendered
/// label. What the command produced leaves as a posting — rows, a fact block, a
/// help answer, a refusal — and a plugin command leaves as the turn it is.
pub(crate) async fn serve_command<R>(
    runtime: &mut R,
    options: &TtyModeOptions,
    text: &str,
    post: &Sender<LoopPosting>,
) where
    R: CoreRuntime
        + RuntimeAccess
        + SessionPersistence
        + ModelSwitching
        + McpManagement
        + SessionState
        + PluginSession
        + agnt_runtime::plugin::PluginLoadTarget
        + ToolPermissionSnapshot
        + Send,
{
    // A command the session's plugins declared is resolved first: it names an
    // instruction the model is told, never a host command, and the registry is the
    // session's own.
    if let Some(prompt) = resolve_plugin_prompt(text, &runtime.plugin_commands()) {
        send_posting(post, LoopPosting::RunTurn(prompt));
        return;
    }

    match parse_slash_command(text) {
        SlashParseResult::Command(SlashCommand::Compact) => {
            let command = WorkerCommand::RunCompaction {
                source: CompactionSource::Manual,
            };
            answer(post, dispatch(runtime, options, command).await);
        }
        SlashParseResult::Command(SlashCommand::Uncompact) => {
            let command = WorkerCommand::RunUncompact {
                source: CompactionSource::Manual,
            };
            answer(post, dispatch(runtime, options, command).await);
        }
        // `/new` mints the session, and the surface is told before the mint's rows are
        // handed over: the pane is cleared and the banner painted there, so the rows
        // the new session leaves land under it.
        SlashParseResult::Command(SlashCommand::New) => {
            let answered = dispatch(runtime, options, WorkerCommand::NewSession).await;
            send_posting(post, LoopPosting::SessionStarted);
            answer(post, answered);
        }
        SlashParseResult::Command(SlashCommand::Status) => {
            send_posting(post, LoopPosting::StatusBlock(facts(runtime)));
        }
        SlashParseResult::Command(SlashCommand::Stats) => {
            send_posting(post, LoopPosting::ToggleStats);
        }
        SlashParseResult::Command(SlashCommand::Help) => send_posting(post, LoopPosting::Help),
        // A picker-backed command reads its catalog at command time and posts the
        // fresh pool before it opens, so the loop draws the rows as they are now.
        // The palette's own row answers it first, so this arm serves a typed line
        // the rows no longer cover.
        SlashParseResult::Command(SlashCommand::Models) => {
            send_posting(post, LoopPosting::ModelPool(runtime.fresh_model_catalog()));
            send_posting(post, LoopPosting::Open(SelectorKind::Model));
        }
        SlashParseResult::Command(SlashCommand::Agent) => {
            let agents = runtime
                .rescan_available_agents()
                .iter()
                .map(AgentPickerOption::from)
                .collect();
            send_posting(post, LoopPosting::AgentPool(agents));
            send_posting(post, LoopPosting::Open(SelectorKind::Agent));
        }
        SlashParseResult::Command(SlashCommand::Session) => {
            let cwd = runtime.mcp_caller_cwd().map_or_else(
                || std::path::PathBuf::from("."),
                std::path::Path::to_path_buf,
            );
            match runtime.list_sessions(&cwd).await {
                Ok(sessions) => {
                    send_posting(post, LoopPosting::SessionPool(sessions));
                    send_posting(post, LoopPosting::Open(SelectorKind::Session));
                }
                // A listing that cannot be read keeps the pool the loop already
                // holds, and the reason is logged.
                Err(reason) => {
                    log::warn!("the fresh session pool is unavailable: {reason}");
                    send_posting(post, LoopPosting::Open(SelectorKind::Session));
                }
            }
        }
        SlashParseResult::Command(SlashCommand::Theme) => {
            send_posting(post, LoopPosting::Open(SelectorKind::Theme));
        }
        SlashParseResult::Command(SlashCommand::Mcp) => {
            let servers = runtime.mcp_lifecycle_projection().to_vec();
            send_posting(post, LoopPosting::McpBlock(servers));
        }
        SlashParseResult::Command(SlashCommand::Skills) => match skills(runtime) {
            Ok(skills) => send_posting(post, LoopPosting::SkillsBlock(skills)),
            Err(reason) => send_posting(post, refusal(&reason)),
        },
        SlashParseResult::Command(SlashCommand::Plugins) => {
            let plugins = runtime
                .plugin_summary()
                .iter()
                .filter_map(agnt_tty::PluginCell::from_fact)
                .collect();
            send_posting(post, LoopPosting::PluginsBlock(plugins));
        }
        // The Tools panel is a fresh read at every open: the catalog the active persona's
        // effective permissions and the MCP state describe now, never a cached copy.
        SlashParseResult::Command(SlashCommand::Tools) => {
            let rows = runtime.tool_permission_snapshot();
            send_posting(post, LoopPosting::ToolsBlock(rows));
        }
        // A line no host grammar reads: the refusal the stage states, with the
        // line the user typed.
        SlashParseResult::Unknown(command) => {
            send_posting(post, refusal(&format!("Unknown slash command: {command}")));
        }
        // A submission that is no slash command at all: the line the palette's
        // rows no longer cover, named rather than cleared in silence.
        SlashParseResult::NotSlash => {
            send_posting(post, LoopPosting::CommandUnrun(text.to_string()))
        }
    }
}

// endregion: --- Functions

// region:    --- MCP toggle

/// Toggle one MCP server through the runtime's own management capability, and hand the
/// loop the panel's refreshed read.
///
/// The press names the server and the state it asks for, so this end performs exactly
/// what the user chose: the runtime enables or disables the server, and the projection it
/// answers with is the table the panel paints next — the icon, the visible-tool counts, and
/// the details all move together, because they are one read.
///
/// A refusal is a row, in the words the runtime refused with: a panel whose press painted
/// nothing would read as a toggle that worked. The panel itself stays open under the row,
/// so the reader keeps the table they were reading.
pub(crate) async fn toggle_mcp<R>(
    runtime: &mut R,
    name: &str,
    enable: bool,
    post: &Sender<LoopPosting>,
) where
    R: RuntimeAccess + McpManagement + Send,
{
    match runtime.set_mcp_server_enabled(name, enable).await {
        Ok(state) => {
            log::info!("the /mcp panel toggled {name}: {state:?}");
            let servers = runtime.mcp_lifecycle_projection().to_vec();
            send_posting(post, LoopPosting::McpBlock(servers));
        }
        Err(reason) => {
            log::warn!("the /mcp panel toggled nothing: {reason}");
            send_posting(post, refusal(&reason));
        }
    }
}

// endregion: --- MCP toggle

// region:    --- Support

/// What a dispatch left to hand over: the rows its records folded into, what its own
/// calls spent, and the warnings it narrated.
///
/// The three are one answer because they are one dispatch: the rows are what the user
/// asked for, the spend is what the footer moves by, and the warnings are the reasons a
/// part of it did nothing.
struct Answer {
    rows: Vec<String>,
    usage: Vec<Usage>,
    warnings: Vec<String>,
}

/// Dispatch one worker command and read what it published.
///
/// The records are subscribed before the dispatch, so the sweep's own lifecycle
/// rows and the session's `Started` land in this hand: they are folded into the
/// rows a settled turn leaves, and the loop paints them exactly as it paints a
/// turn's frame.
async fn dispatch<R>(runtime: &mut R, options: &TtyModeOptions, command: WorkerCommand) -> Answer
where
    R: CoreRuntime
        + RuntimeAccess
        + SessionPersistence
        + ModelSwitching
        + McpManagement
        + SessionState
        + agnt_runtime::plugin::PluginLoadTarget
        + ToolPermissionSnapshot
        + Send,
{
    let bus = runtime.bus_handle();
    let sources = DispatchSources {
        control: bus.control().clone(),
        lifecycle: bus.lifecycle().clone(),
        stream: bus.stream().clone(),
    };
    let mut events = bus.stream().subscribe();
    let mut text = bus.stream().subscribe_text();
    // A refused dispatch is narrated, never persisted: the availability gate
    // states why it ran nothing on the narration lane, and this surface carries it
    // as the status line's warning, so no row of it is ever replayed.
    let mut notices = bus.narration().subscribe();
    // The result hand belongs to a turn, and a dispatch runs none: the pair is
    // held for the call and dropped with it.
    let (result_tx, _result_rx) = tokio::sync::mpsc::channel::<TurnResult>(1);

    let keep_running = CommandRouter::dispatch::<R, NoAgentSwitchHook>(
        command,
        runtime,
        &result_tx,
        None::<NoAgentSwitchHook>,
        &sources,
    )
    .await;
    if !keep_running {
        log::warn!("the dispatch asked the worker to shut down");
    }

    // The publish happens before the dispatch returns, and the settle window is
    // what lets the lanes hand it over: the bus delivers in order, so this is the
    // window, not a race.
    tokio::time::sleep(DRAIN_SETTLE).await;
    let mut records = Vec::new();
    while let Ok(record) = events.try_recv() {
        records.push(record);
    }
    while let Ok(record) = text.try_recv() {
        records.push(record);
    }
    let mut rows = fold_rows(options, &records, Some(runtime.cwd()));
    let mut warnings = Vec::new();
    while let Ok(event) = notices.try_recv() {
        if let Some(text) = warning_text(&event) {
            warnings.push(text);
        }
        if let Some(row) = notice_row(&event) {
            rows.push(row);
        }
    }
    // A dispatch runs no turn, so this is the one settle it has: whatever its own
    // compaction calls reported is what the footer's tail moves by.
    Answer {
        rows,
        usage: records.iter().filter_map(record_usage).collect(),
        warnings,
    }
}

/// Hand a command's answer to the loop: the rows it printed, then the warnings it
/// narrated.
///
/// A warning is never a row: it marks the status line while it shows, so a resumed
/// session replays none. The order is the narration's own, so the line ends on the
/// last warning the command spoke.
fn answer(post: &Sender<LoopPosting>, answered: Answer) {
    send_posting(
        post,
        LoopPosting::Command {
            rows: answered.rows,
            usage: answered.usage,
        },
    );
    for warning in answered.warnings {
        send_posting(post, LoopPosting::Warning(warning));
    }
}

/// The warning a narrated system message marks the status line with.
///
/// A warning is the one narration this surface must draw itself — the gate's refusal has
/// no record and no footer here, so the line is where a declined `/compact` says why it
/// did nothing — and it is the one it must not draw as a row. A persisted system line
/// keeps its row on the record lane, and a turn error keeps its own row (:954), so
/// neither is a footer warning.
fn warning_text(event: &NarrationEvent) -> Option<String> {
    match event {
        NarrationEvent::SystemMessage {
            kind: NoticeKind::Warning,
            text,
        } => Some(text.clone()),
        _ => None,
    }
}

/// The row a narrated system message paints, when it paints one.
///
/// A turn error's row stays where it landed (:954): it reports a turn that failed rather
/// than a command that declined, and it is content — a row a user scrolls back to. A
/// persisted system line keeps its row on the record lane, and no other narration is this
/// surface's to draw.
fn notice_row(event: &NarrationEvent) -> Option<String> {
    match event {
        NarrationEvent::SystemMessage {
            kind: NoticeKind::TurnError,
            text,
        } => Some(format!("Error: {text}")),
        _ => None,
    }
}

/// The session's facts, read from the runtime this mode holds.
///
/// Every cell is already counted by the runtime: the mode reads numbers and the
/// surface draws the words, so no fact is rendered here. What the session spent is
/// not among them: the band reports the spend the loop itself recorded, so the
/// mode reads no usage for a command.
fn facts<R>(runtime: &R) -> SessionFacts
where
    R: RuntimeAccess + SessionPersistence + ModelSwitching,
{
    let status = LoopStatus::new(
        runtime.active_model_identity(),
        runtime.active_agent_identity().map(str::to_string),
    );
    let projection = runtime.mcp_lifecycle_projection();
    SessionFacts {
        status,
        mcp_configured: projection.iter().filter(|server| server.configured).count(),
        mcp_enabled: projection.iter().filter(|server| server.enabled).count(),
        mcp_failed: projection
            .iter()
            .filter(|server| server.enabled && !server.connected)
            .count(),
        llm_visible_tools: projection
            .iter()
            .map(|server| server.visible_tool_count())
            .sum(),
    }
}

/// The skill catalog this session's working directory declares, or the reason
/// there is none to read.
///
/// Discovery walks the working directory and the home skills root, so it needs a
/// directory: a session that reported none has no catalog, and the refusal names
/// that instead of drawing an empty list as if nothing were declared.
fn skills<R>(runtime: &R) -> core::result::Result<Vec<DiscoverableSkill>, String>
where
    R: RuntimeAccess,
{
    let cwd = runtime
        .mcp_caller_cwd()
        .ok_or("skill discovery needs the session's working directory, and none was reported")?;
    Ok(discover_skill_catalog_for_cwd(cwd))
}

/// The rows a refusal paints: one row, in the words the stage uses.
fn refusal(text: &str) -> LoopPosting {
    LoopPosting::Command {
        rows: vec![text.to_string()],
        usage: Vec::new(),
    }
}

/// Hand `posting` to the loop, and say so when the loop is gone.
fn send_posting(post: &Sender<LoopPosting>, posting: LoopPosting) {
    if post.send(posting).is_err() {
        log::warn!("the command's answer reached no one: the loop is gone");
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/mode/tools_posting.rs"]
mod tools_posting_test;

// endregion: --- Tests
