//! The dismiss flow and the refusals every member flow shares: a pane with no
//! active team answers one sentence and touches no multiplexer.

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::super::support::Result;
use super::super::super::fixtures::{
    EnvGuard, Herdr, PaneState, Rex, assert_argvs, cache_file, calls_in, config_a2a,
    raised_sentence, read_state, teams_engine_with, write_state,
};
use super::super::support::{SESSION, default_agents, herdr_markers, seed_team};

// region:    --- Tests

/// WHEN the dismiss flow runs in a live team, THEN THE flow SHALL close the workspace,
/// clear the team from the state file, keep the persona, and answer the record it
/// removed.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_dismiss_clears_the_team_and_keeps_the_persona() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let pane = PaneState::under(&cache, SESSION, "pane-d1");
    let _markers = herdr_markers();
    let team = json!({
        "name": "alpha",
        "label": "Alpha",
        "tab_id": "tab-1",
        "workspace_id": "ws-1",
        "panes": [{ "pane_id": "pane-root", "member": "alpha-developer" }],
        "members": [{ "persona": "developer", "name": "alpha-developer" }],
        "started_at": "2026-12-26T00:00:00+00:00",
    });
    seed_team(&pane, &team)?;
    let herdr = Herdr::new(&temp)?;
    let agents = default_agents(&temp)?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let answer = engine
        .eval_command("team_dismiss", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(answer, team, "the answer is the record the flow removed");
    let state = read_state(&cache_file(&cache, SESSION, "pane-d1"))?;
    assert_eq!(state["team"], json!(null), "the team is cleared");
    assert_eq!(
        state["agent"],
        json!("orchestrator"),
        "clearing the team keeps the persona"
    );
    assert_argvs(herdr.log(), &[&["tab", "close", "tab-1"]])?;
    Ok(())
}

/// WHEN the add, remove and dismiss flows run in a pane with no active team, THEN
/// each SHALL raise the no-active-team sentence and touch no multiplexer.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_member_flows_refuse_a_pane_with_no_team() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let pane = PaneState::under(&cache, SESSION, "pane-m1");
    let _markers = herdr_markers();
    let herdr = Herdr::new(&temp)?;
    let agents = default_agents(&temp)?;
    pane.seed(&json!({
        "agent": "orchestrator",
        "model": "gpt-5",
        "team": null,
    }))?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec & Check
    for (tool, arguments) in [
        ("team_add_member", json!({ "persona": "researcher" })),
        ("team_remove_member", json!({ "member": "alpha-developer" })),
        ("team_dismiss", json!({})),
    ] {
        let failure = engine
            .eval_command(tool, arguments, EvalClass::Tool)
            .await
            .err()
            .ok_or_else(|| format!("`{tool}` with no active team must be refused"))?;
        assert_eq!(
            raised_sentence(&failure)?,
            "no active team for this pane",
            "`{tool}` refuses a pane that leads no team"
        );
    }
    assert!(
        calls_in(herdr.log())?.is_empty(),
        "no member flow touches a multiplexer with no team to drive"
    );
    Ok(())
}

/// WHEN the dismiss flow runs on the rex multiplexer and the window close fails,
/// THEN THE flow SHALL still clear the team and answer the record: the rex close is
/// best-effort, as it is in the nu twin.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_dismiss_rides_a_failing_rex_close() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _pane = PaneState::under(&cache, SESSION, "pane-d2");
    let _socket = EnvGuard::remove("HERDR_SOCKET_PATH");
    let _block = EnvGuard::set("REX_BLOCK", "blk-1");
    let rex = Rex::new(&temp)?;
    rex.answer("block inspect session", "session: sess-1\n")?;
    rex.fail("window close", 7, Some("no such window"))?;
    let team = json!({
        "name": "alpha",
        "label": "Alpha",
        "tab_id": "tab-1",
        "workspace_id": "sess-1",
        "panes": [],
        "members": [],
        "started_at": "2026-12-26T00:00:00+00:00",
    });
    let file = cache_file(&cache, "rex", "blk-1");
    write_state(
        &file,
        &json!({ "agent": "orchestrator", "model": "gpt-5", "team": team }),
    )?;
    let agents = default_agents(&temp)?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let answer = engine
        .eval_command("team_dismiss", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        answer, team,
        "a failed rex close does not stop the dismissal"
    );
    let state = read_state(&file)?;
    assert_eq!(state["team"], json!(null), "the team is cleared anyway");
    assert_argvs(
        rex.log(),
        &[
            &["block", "inspect", "blk-1"],
            &["window", "close", "-s", "sess-1", "tab-1"],
        ],
    )?;
    Ok(())
}

// endregion: --- Tests
