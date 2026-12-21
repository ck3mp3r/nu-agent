//! The fact panels: the block `/status` paints, the help rows `/help` paints, and
//! the turn a plugin command becomes.
//!
//! Every block here is drawn from cells — the numbers the mode read — so these are
//! the tests that hold the line between what the runtime ships and what the
//! surface prints.

use agnt_render::catalog::panel::SKILLS_EMPTY_STATE;
use agnt_runtime::tools::mcp::runtime::McpServerLifecycle;

use crate::tty_loop::LoopPaint;
use crate::tty_loop::effect::{Effect, LoopFlow};
use crate::tty_loop::facts::{PluginCell, SessionFacts};
use crate::tty_loop::host::{FALLBACK_COLUMNS, FALLBACK_ROWS, LoopHost};
use crate::tty_loop::model::LoopModel;
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::picker::PickerPools;
use crate::tty_loop::selector::SelectorOption;
use crate::tty_loop::status::LoopStatus;
use crate::tty_loop::view::{view_help, view_status_block};

use super::support::{RecordingWriter, quit, regions, run_turn};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The paint width the goldens use: wide enough to keep one row per line.
const WIDE: u16 = 80;

/// The width the harness tty reported, pinned as a surface: at 32 columns the pane gives
/// the panel 28, and the skills panel's body does not fit there, so this is the geometry
/// the probed host painted cut, and the narrow fixture keeps the failure that caused on
/// record.
const NARROW_COLUMNS: u16 = 32;

/// The skills panel's body on the narrow surface: the panel paints at the columns the
/// pane gives it and never widens for its content, so the sentence loses its tail to the
/// panel's own ellipsis.
const NARROW_SKILLS_BODY: &str = "No discoverable skills avai\u{2026}";

/// The facts a session that read one census reports.
fn facts() -> SessionFacts {
    SessionFacts {
        status: LoopStatus::new("anthropic/x", Some("reviewer".to_string())),
        mcp_configured: 2,
        mcp_enabled: 1,
        mcp_failed: 1,
        llm_visible_tools: 7,
    }
}

/// The two palette rows a help block lists.
fn commands() -> Vec<SelectorOption> {
    vec![
        SelectorOption::row("/compact", "Force compaction now"),
        SelectorOption::row("/help", "View key help"),
    ]
}

/// The host's effect arm for a test that only paints: quit stops, all else runs.
fn quiet_quit(effect: Effect) -> LoopFlow {
    if effect == Effect::Quit {
        LoopFlow::Stop
    } else {
        LoopFlow::Continue
    }
}

/// A host over a recording writer painting on a surface of exactly `columns` by `rows`
/// cells, with the sender its messages arrive on.
///
/// The probe is the one input a paint test does not script, so a fixture whose premise
/// must hold on every machine states the size here instead of reading the pane it was
/// started in.
fn host_sized(
    columns: u16,
    rows: u16,
) -> (
    LoopHost<RecordingWriter>,
    RecordingWriter,
    std::sync::mpsc::Sender<LoopMsg>,
) {
    let writer = RecordingWriter::default();
    let (tx, rx) = std::sync::mpsc::channel();
    (
        LoopHost::from_size(
            writer.clone(),
            rx,
            super::support::surface_at(LoopPaint::default(), usize::from(columns)),
            columns,
            rows,
        ),
        writer,
        tx,
    )
}

/// The served-panel sequence: a read command's panel, closed, three times over.
///
/// Every fixture runs this script unchanged, so whatever a fixture asserts is asserted
/// over the same rows — only the surface the host paints them on differs.
fn served_panels_script(tx: &std::sync::mpsc::Sender<LoopMsg>) -> Result<()> {
    tx.send(LoopMsg::McpBlock(vec![McpServerLifecycle {
        name: "playwright".to_string(),
        configured: true,
        enabled: true,
        connected: true,
        connecting: false,
        visible_tool_names: Vec::new(),
        failure_reason: None,
    }]))?;
    tx.send(LoopMsg::Key(LoopKey::Esc))?;
    tx.send(LoopMsg::SkillsBlock(Vec::new()))?;
    tx.send(LoopMsg::Key(LoopKey::Esc))?;
    tx.send(LoopMsg::PluginsBlock(vec![PluginCell::Skipped {
        name: "broken".to_string(),
        error: "manifest declares no name".to_string(),
    }]))?;
    tx.send(LoopMsg::Key(LoopKey::Esc))?;
    quit(tx)?;
    Ok(())
}

// endregion:    --- Fixtures

// region:    --- Tests

/// WHEN `/status` paints, THEN the block names the identity pair, the MCP census,
/// and the tool count — one fact per row, drawn from the cells.
#[test]
fn test_view_status_block_draws_the_identity_and_the_census() -> Result<()> {
    // -- Exec
    let rows = view_status_block(&facts(), false, &LoopPaint::default());

    // -- Check
    assert_eq!(
        rows,
        vec![
            "[status] agent: reviewer | Model: anthropic/x (idle)",
            "  MCP: configured=2 enabled=1 failed=1",
            "  LLM-visible MCP tools: 7",
        ]
    );
    Ok(())
}

/// WHEN a turn runs, THEN the status block's phase says so: the block reads the
/// same phase the status line does.
#[test]
fn test_view_status_block_says_the_busy_phase() -> Result<()> {
    // -- Exec
    let rows = view_status_block(&facts(), true, &LoopPaint::default());

    // -- Check
    assert_eq!(
        rows[0],
        "[status] agent: reviewer | Model: anthropic/x (busy)"
    );
    Ok(())
}

/// WHEN `/help` paints, THEN every command the surface offers is listed, then the
/// keys it answers.
#[test]
fn test_view_help_lists_the_commands_then_the_keys() -> Result<()> {
    // -- Exec
    let rows = view_help(&commands(), &LoopPaint::default());

    // -- Check
    assert_eq!(rows[0], "[help] commands");
    assert_eq!(rows[1], "  /compact  Force compaction now");
    assert_eq!(rows[2], "  /help  View key help");
    assert_eq!(rows[3], "[help] keys");
    assert!(
        rows.iter()
            .any(|row| row == "  Enter  run the draft, or queue it while a turn runs"),
        "the loop's own submit key is named: {rows:?}"
    );
    Ok(())
}

/// WHEN the mode resolves a submission into a prompt, THEN the loop runs it as a
/// turn and takes the line while it runs: a plugin command is never a command.
#[test]
fn test_model_run_turn_locks_the_line_and_runs_the_prompt() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = LoopModel::new(WIDE, PickerPools::default());

    // -- Exec
    let effect = model.update(LoopMsg::RunTurn("the plugin's instruction".to_string()));

    // -- Check
    assert_eq!(effect, run_turn("the plugin's instruction"));
    assert!(
        model.composer().locked(),
        "a turn owns the line until it settles"
    );
    Ok(())
}

/// WHEN a fact block arrives, THEN the host paints it in the composer's place, not above the
/// frame: the panel takes the keys until `Esc` gives the frame back.
///
/// The surface is the pinned fallback: the block's rows are the view's and the region
/// boundaries are the paint's, so naming the width keeps the recorded bytes off the pane the
/// run started in — the frame's rules are as wide as the surface, not as the terminal.
#[test]
fn test_host_paints_the_fact_blocks_in_the_composers_place() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host_sized(FALLBACK_COLUMNS, FALLBACK_ROWS);
    tx.send(LoopMsg::StatusBlock(facts()))?;
    tx.send(LoopMsg::Key(crate::tty_loop::msg::LoopKey::Esc))?;
    quit(&tx)?;

    // -- Exec
    host.run(quiet_quit)?;

    // -- Check
    let painted = writer.painted();
    let opened = regions(&painted);
    let block = opened
        .iter()
        .find(|region| {
            region
                .rows
                .iter()
                .any(|row| row.contains("[status] agent: reviewer"))
        })
        .ok_or("the region that draws the status block")?;
    assert_eq!(
        block.rows[0],
        " [status] agent: reviewer | Model: anthropic/x (idle)"
    );
    assert_eq!(block.rows[1], "   MCP: configured=2 enabled=1 failed=1");
    assert_eq!(block.rows[2], "   LLM-visible MCP tools: 7");
    assert!(
        !block.rows.iter().any(|row| row.contains('\u{256d}')),
        "no composer frame is painted under the block: {:?}",
        block.rows
    );
    assert!(
        opened
            .last()
            .is_some_and(|region| region.rows.iter().any(|row| row.contains('\u{256d}'))),
        "the frame returns when the block closes: {painted:?}"
    );
    Ok(())
}

/// WHEN a read command's block arrives on the pane the harness reports, THEN the host
/// paints its table in the composer's place: the panel is the surface, and its own rows
/// are what the next paint draws.
///
/// The width is the one the probed host read — 32 columns, the pane this test's failure
/// was reported on — so the geometry that cut the skills body stays pinned: the panel
/// paints at the surface's width and is never widened for its content.
#[test]
fn test_host_paints_the_served_panels_in_the_composers_place() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host_sized(NARROW_COLUMNS, FALLBACK_ROWS);
    served_panels_script(&tx)?;

    // -- Exec
    host.run(quiet_quit)?;

    // -- Check
    assert_served_panels(&writer.painted(), NARROW_SKILLS_BODY)
}

/// WHEN the same blocks arrive on the production fallback surface, THEN the same rule
/// holds at that width: every panel paints in the composer's place and the skills body
/// the wider surface holds reads whole.
#[test]
fn test_host_paints_the_served_panels_on_the_fallback_surface() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host_sized(FALLBACK_COLUMNS, FALLBACK_ROWS);
    served_panels_script(&tx)?;

    // -- Exec
    host.run(quiet_quit)?;

    // -- Check
    assert_served_panels(&writer.painted(), SKILLS_EMPTY_STATE)
}

/// WHEN `/help` arrives, THEN the host paints the rows the loop holds — its own commands and
/// its own keys — in the composer's place.
///
/// The surface is the pinned fallback, so the rows the panel paints and the frame under them
/// read the same in a 32-column pane as in none.
#[test]
fn test_host_paints_the_help_rows() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host_sized(FALLBACK_COLUMNS, FALLBACK_ROWS);
    tx.send(LoopMsg::Help)?;
    tx.send(LoopMsg::Key(crate::tty_loop::msg::LoopKey::Esc))?;
    quit(&tx)?;

    // -- Exec
    host.run(quiet_quit)?;

    // -- Check
    let painted = writer.painted();
    assert!(
        painted.contains("[help] commands\n\r"),
        "the help panel's command section is painted: {painted:?}"
    );
    assert!(
        painted.contains("\n\r [help] keys\n\r"),
        "the key section follows: {painted:?}"
    );
    Ok(())
}

/// The served-panel rule, over the stream a fixture painted on its own pinned surface.
///
/// `skills_body` is the skills panel's body at that fixture's width: the panel paints
/// its rows at the surface it stands on, so the sentence a narrow surface cannot hold is
/// cut by the panel's own ellipsis and the surface is never sized to the sentence.
fn assert_served_panels(painted: &str, skills_body: &str) -> Result<()> {
    assert!(
        painted.contains("MCPs (↑/↓ select"),
        "the mcp panel paints its table: {painted:?}"
    );
    assert!(
        painted.contains("Server: playwright (enabled)\n\r Error: None\n\r Tools: None"),
        "the mcp details follow the highlight: {painted:?}"
    );
    assert!(
        painted.contains(&format!("Skills\n\r {skills_body}")),
        "the skills panel paints its body at its own width: {painted:?}"
    );
    assert!(
        painted.contains("Plugin: broken (skipped)\n\r Error: manifest declares no"),
        "the plugins panel paints the details: {painted:?}"
    );
    assert!(
        painted.contains("\u{276f} \u{258f}"),
        "the prompt line is back after the last close: {painted:?}"
    );
    Ok(())
}

// endregion:    --- Tests
