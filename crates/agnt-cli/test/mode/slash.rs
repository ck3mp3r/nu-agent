//! The TTY loop's command arm: what a confirmed palette row does.
//!
//! A confirmed command is a submission the mode serves, so each test drives the
//! real path: the one boundary parse, the class it names, and the posting that
//! class answers with. The dispatch tests read the double's own record of the
//! rewrites the router performed, so the bucket is proved by what the runtime did,
//! not by what the mode claimed.

use std::sync::mpsc::Receiver;

use agnt_kernel::plugin::PluginCommand;
use agnt_runtime::protocol::picker::AgentPickerOption;
use agnt_tty::policy::{ContentTier, UiPolicy, Verbosity};
use agnt_tty::{LoopPosting, LoopStatus, PluginCell, SelectorKind};

use super::*;

use crate::mode::tty::TtyModeOptions;
use crate::mode::tty_loop::command::serve_command;

use super::support::*;

// region:    --- Fixtures

/// The surface a mode paints at, without a terminal: no escape, full content.
fn options() -> TtyModeOptions {
    TtyModeOptions {
        ui_policy: UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        is_terminal: false,
        theme_name: agnt_render::ThemeName::default(),
    }
}

/// The postings one submission answered with.
async fn served(runtime: &mut TranscriptRuntime, text: &str) -> Result<Vec<LoopPosting>> {
    let (tx, rx) = std::sync::mpsc::channel::<LoopPosting>();
    serve_command(runtime, &options(), text, &tx).await;
    drop(tx);
    Ok(drain(&rx))
}

/// Every posting a channel already holds.
fn drain(rx: &Receiver<LoopPosting>) -> Vec<LoopPosting> {
    let mut postings = Vec::new();
    while let Ok(posting) = rx.try_recv() {
        postings.push(posting);
    }
    postings
}

/// The rows one posting carries, when it is the row-shaped answer.
fn rows(postings: &[LoopPosting]) -> Result<Vec<String>> {
    match postings.first() {
        Some(LoopPosting::Command { rows, .. }) => Ok(rows.clone()),
        other => Err(format!("the answer should be rows, not {other:?}").into()),
    }
}

/// The warnings a command answered with, in the order it narrated them.
fn warnings(postings: &[LoopPosting]) -> Vec<String> {
    postings
        .iter()
        .filter_map(|posting| match posting {
            LoopPosting::Warning(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

// endregion:    --- Fixtures

// region:    --- Tests

/// WHEN `/compact` is confirmed, THEN the sweep reaches the worker through the
/// router, and the row the runtime published is the row the mode hands back.
#[tokio::test]
async fn test_mode_slash_compact_dispatches_the_sweep() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new());

    // -- Exec
    let postings = served(&mut runtime, "/compact").await?;

    // -- Check
    assert_eq!(
        runtime.rewrites,
        vec![Rewrite::Compaction],
        "the router dispatched exactly one sweep"
    );
    let rows = rows(&postings)?;
    assert!(
        rows.iter().any(|row| row.contains("the sweep")),
        "the sweep's own row is folded back: {rows:?}"
    );
    Ok(())
}

/// WHEN `/uncompact` is confirmed, THEN the undo reaches the worker through the
/// router.
#[tokio::test]
async fn test_mode_slash_uncompact_dispatches_the_undo() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new());

    // -- Exec
    let postings = served(&mut runtime, "/uncompact").await?;

    // -- Check
    assert_eq!(
        runtime.rewrites,
        vec![Rewrite::Uncompaction],
        "the router dispatched exactly one undo"
    );
    assert_eq!(postings.len(), 1, "the dispatch answers with one frame");
    Ok(())
}

/// WHEN `/new` is confirmed, THEN the mint reaches the worker through the router, and
/// the surface is told the session moved before the mint's rows are handed over.
#[tokio::test]
async fn test_mode_slash_new_mints_a_session() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new());

    // -- Exec
    let postings = served(&mut runtime, "/new").await?;

    // -- Check
    assert_eq!(
        runtime.rewrites,
        vec![Rewrite::NewSession],
        "the router minted exactly one session"
    );
    assert_eq!(
        postings,
        vec![
            LoopPosting::SessionStarted,
            LoopPosting::Command {
                rows: Vec::new(),
                usage: Vec::new(),
            },
        ],
        "the session move lands first, so the mint's rows paint under its banner"
    );
    Ok(())
}

/// WHEN `/status` is confirmed, THEN the mode ships the runtime's cells, so the
/// surface draws the block and no turn runs for a fact.
#[tokio::test]
async fn test_mode_slash_status_ships_the_runtime_facts() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new());

    // -- Exec
    let postings = served(&mut runtime, "/status").await?;

    // -- Check
    let Some(LoopPosting::StatusBlock(facts)) = postings.first() else {
        return Err(format!("the answer should be the status block: {postings:?}").into());
    };
    assert_eq!(
        facts.status,
        LoopStatus::new("test/model", None),
        "the block names the identity the runtime runs as"
    );
    assert_eq!(
        (facts.mcp_configured, facts.mcp_enabled, facts.mcp_failed),
        (0, 0, 0),
        "a session with no server reports an empty census"
    );
    assert!(
        runtime.rewrites.is_empty(),
        "a fact costs no turn and no rewrite"
    );
    Ok(())
}

/// WHEN `/stats` is confirmed, THEN the mode posts the toggle alone: the band is a
/// reading of the counters the loop already holds, so no fact is read for it.
#[tokio::test]
async fn test_mode_slash_stats_toggles_the_band() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new());

    // -- Exec
    let postings = served(&mut runtime, "/stats").await?;

    // -- Check
    assert_eq!(postings, vec![LoopPosting::ToggleStats]);
    assert!(
        runtime.rewrites.is_empty(),
        "a toggle costs no turn and no rewrite"
    );
    Ok(())
}

/// WHEN `/help` is confirmed, THEN the mode names the answer and the loop paints
/// the rows it holds itself.
#[tokio::test]
async fn test_mode_slash_help_names_the_loop_rows() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new());

    // -- Exec
    let postings = served(&mut runtime, "/help").await?;

    // -- Check
    assert_eq!(postings, vec![LoopPosting::Help]);
    Ok(())
}

/// WHEN a picker-backed command is confirmed with text the palette's rows no
/// longer cover, THEN the mode posts the fresh pool the command reads and then
/// opens the picker it names; `/theme` keeps its open-only answer.
#[tokio::test]
async fn test_mode_slash_picker_commands_open_their_pool() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new());
    let agents = fresh_agents().iter().map(AgentPickerOption::from).collect();

    // -- Exec & Check
    for (text, expected) in [
        (
            "/models",
            vec![
                LoopPosting::ModelPool(fresh_models()),
                LoopPosting::Open(SelectorKind::Model),
            ],
        ),
        (
            "/agent",
            vec![
                LoopPosting::AgentPool(agents),
                LoopPosting::Open(SelectorKind::Agent),
            ],
        ),
        (
            "/session",
            vec![
                LoopPosting::SessionPool(Vec::new()),
                LoopPosting::Open(SelectorKind::Session),
            ],
        ),
        ("/theme", vec![LoopPosting::Open(SelectorKind::Theme)]),
    ] {
        let postings = served(&mut runtime, text).await?;
        assert_eq!(
            postings, expected,
            "{text} answers with the postings it names"
        );
    }
    Ok(())
}

/// WHEN `/mcp` is confirmed, THEN the mode ships the server cells and the surface
/// draws the block: the fact costs no turn and no rewrite.
#[tokio::test]
async fn test_mode_slash_mcp_ships_the_server_cells() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new()).with_mcp_servers(vec![
        agnt_runtime::tools::mcp::runtime::McpServerLifecycle {
            name: "playwright".to_string(),
            configured: true,
            enabled: true,
            connected: true,
            connecting: false,
            visible_tool_names: Vec::new(),
            failure_reason: None,
        },
    ]);

    // -- Exec
    let postings = served(&mut runtime, "/mcp").await?;

    // -- Check
    let Some(LoopPosting::McpBlock(servers)) = postings.first() else {
        return Err(format!("the answer should be the mcp block: {postings:?}").into());
    };
    assert_eq!(servers.len(), 1, "one cell per server: {servers:?}");
    assert_eq!(servers[0].name, "playwright");
    assert!(runtime.rewrites.is_empty(), "a fact runs no rewrite");
    Ok(())
}

/// WHEN `/skills` is confirmed, THEN the mode ships the catalog discovery found
/// for the session's working directory.
#[tokio::test]
async fn test_mode_slash_skills_ships_the_catalog() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new()).with_caller_cwd("/tmp/agnt-cli-tty-test");

    // -- Exec
    let postings = served(&mut runtime, "/skills").await?;

    // -- Check
    assert!(
        matches!(postings.first(), Some(LoopPosting::SkillsBlock(_))),
        "the answer is the skill catalog: {postings:?}"
    );
    assert!(runtime.rewrites.is_empty(), "a fact runs no rewrite");
    Ok(())
}

/// WHEN discovery has no working directory to read, THEN the row states the
/// reason instead of drawing an empty catalog as if nothing were declared.
#[tokio::test]
async fn test_mode_slash_skills_refusal_names_the_missing_directory() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new());

    // -- Exec
    let postings = served(&mut runtime, "/skills").await?;

    // -- Check
    let rows = rows(&postings)?;
    assert_eq!(rows.len(), 1, "a refusal is one row: {rows:?}");
    assert!(
        rows[0].contains("working directory"),
        "the row names what the read needed: {rows:?}"
    );
    Ok(())
}

/// WHEN `/plugins` is confirmed, THEN the mode ships one cell per plugin the host
/// loaded or skipped, and a fact that reports no plugin makes none.
#[tokio::test]
async fn test_mode_slash_plugins_ships_the_plugin_cells() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new()).with_plugin_facts(vec![
        agnt_runtime::bus::FactRecord::PluginLoaded {
            name: "planner".to_string(),
            version: "1.2.0".to_string(),
            capabilities: Vec::new(),
            tools: Vec::new(),
            commands: Vec::new(),
        },
        agnt_runtime::bus::FactRecord::PluginSkipped {
            name: "broken".to_string(),
            error: "manifest declares no name".to_string(),
        },
        agnt_runtime::bus::FactRecord::ActiveAgentIdentity("reviewer".to_string()),
    ]);

    // -- Exec
    let postings = served(&mut runtime, "/plugins").await?;

    // -- Check
    let Some(LoopPosting::PluginsBlock(plugins)) = postings.first() else {
        return Err(format!("the answer should be the plugins block: {postings:?}").into());
    };
    assert_eq!(
        plugins,
        &vec![
            PluginCell::Loaded {
                name: "planner".to_string(),
                version: "1.2.0".to_string(),
                capabilities: Vec::new(),
                tools: Vec::new(),
                commands: Vec::new(),
            },
            PluginCell::Skipped {
                name: "broken".to_string(),
                error: "manifest declares no name".to_string(),
            },
        ],
        "one cell per plugin, in load order, and none for another fact"
    );
    assert!(runtime.rewrites.is_empty(), "a fact runs no rewrite");
    Ok(())
}

/// WHEN a line no grammar reads is confirmed, THEN the refusal names it in the
/// words the orchestrator stage uses.
#[tokio::test]
async fn test_mode_slash_unknown_command_is_refused() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new());

    // -- Exec
    let postings = served(&mut runtime, "/nosuchthing").await?;

    // -- Check
    assert_eq!(
        rows(&postings)?,
        vec!["Unknown slash command: /nosuchthing".to_string()]
    );
    assert!(runtime.rewrites.is_empty(), "a refusal rewrites nothing");
    Ok(())
}

/// WHEN the availability gate refuses the sweep, THEN the reason the runtime narrated
/// marks the status line instead of painting a transcript row: a warning is footer
/// state, and a resumed session replays none.
#[tokio::test]
async fn test_mode_slash_compact_refusal_marks_the_status_line() -> Result<()> {
    // -- Setup & Fixtures
    let reason = "Nothing to compact: the conversation holds nothing a sweep would summarize.";
    let mut runtime = TranscriptRuntime::new(Vec::new()).with_compaction_refusal(reason);

    // -- Exec
    let postings = served(&mut runtime, "/compact").await?;

    // -- Check
    assert!(
        runtime.rewrites.is_empty(),
        "a refused sweep ran no rewrite"
    );
    assert_eq!(
        warnings(&postings),
        vec![reason.to_string()],
        "the narration's warning reaches the status line: the refusal is not silent"
    );
    assert_eq!(
        rows(&postings)?,
        Vec::<String>::new(),
        "a warning paints no transcript row"
    );
    Ok(())
}

/// WHEN the runtime narrates a turn error, THEN its row is still painted: a turn error
/// is content, and only the warning moved to the status line (:954).
#[tokio::test]
async fn test_mode_slash_compact_error_keeps_its_row() -> Result<()> {
    // -- Setup & Fixtures
    let text = "the sweep failed deterministically";
    let mut runtime = TranscriptRuntime::new(Vec::new()).with_compaction_error(text);

    // -- Exec
    let postings = served(&mut runtime, "/compact").await?;

    // -- Check
    assert_eq!(
        rows(&postings)?,
        vec![format!("Error: {text}")],
        "the turn error keeps the row it always had"
    );
    assert!(
        warnings(&postings).is_empty(),
        "and it is no status-line warning: {postings:?}"
    );
    Ok(())
}

/// WHEN a plugin command is confirmed, THEN the composed prompt leaves as the
/// turn it is: a prompt, not a host command, and no rewrite.
#[tokio::test]
async fn test_mode_slash_plugin_command_becomes_a_turn() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new()).with_plugin_command(PluginCommand {
        name: "plan".to_string(),
        description: "Draft a plan".to_string(),
        instruction: "Draft a plan for the request.".to_string(),
        tools: Vec::new(),
    });

    // -- Exec
    let postings = served(&mut runtime, "/plan the release").await?;

    // -- Check
    assert_eq!(
        postings,
        vec![LoopPosting::RunTurn(
            "Draft a plan for the request.\n\nthe release".to_string()
        )],
        "the registry's instruction and the typed arguments compose the prompt"
    );
    assert!(
        runtime.rewrites.is_empty(),
        "a plugin command is a turn, so nothing is dispatched"
    );
    Ok(())
}

// endregion:    --- Tests
