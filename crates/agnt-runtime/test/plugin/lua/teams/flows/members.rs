//! The member flows: remove takes one member back out, and dismiss clears the team
//! record. The add flow's own tests live in `add.rs`.

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{
    EnvGuard, Herdr, PaneState, Rex, assert_argvs, cache_file, calls_in, config_a2a, layout,
    raised_sentence, read_state, teams_engine_with, write_state,
};
use super::support::{
    SESSION, agents_tree, default_agents, herdr_markers, member_url, seed_team, write_member_url,
};

// region:    --- Tests

/// WHEN the remove flow names a member of a two-member team, THEN THE flow SHALL
/// close its pane, prune its URL file and commit the record without the member.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_remove_writes_the_record_without_the_member() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let pane = PaneState::under(&cache, SESSION, "pane-r1");
    let _markers = herdr_markers();
    seed_team(
        &pane,
        &json!({
            "name": "alpha",
            "label": "Alpha",
            "tab_id": "tab-1",
            "workspace_id": "ws-1",
            "panes": [
                { "pane_id": "pane-root", "member": "alpha-developer" },
                { "pane_id": "pane-1", "member": "alpha-researcher" },
            ],
            "members": [
                { "persona": "developer", "name": "alpha-developer" },
                { "persona": "researcher", "name": "alpha-researcher" },
            ],
            "started_at": "2026-12-26T00:00:00+00:00",
        }),
    )?;
    let herdr = Herdr::new(&temp)?;
    herdr.answer_layout(&layout(&[("pane-root", 120)]))?;
    let agents = default_agents(&temp)?;
    write_member_url(
        &agents_tree(&cache),
        "alpha-researcher",
        "http://127.0.0.1:1",
    )?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "team_remove_member",
            json!({ "member": "alpha-researcher" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        answer["members"],
        json!([{ "persona": "developer", "name": "alpha-developer" }]),
        "the answer names the surviving member only"
    );
    let state = read_state(&cache_file(&cache, SESSION, "pane-r1"))?;
    assert_eq!(
        state["team"]["panes"],
        json!([{ "pane_id": "pane-root", "member": "alpha-developer" }]),
        "the record carries the surviving pane only"
    );
    assert!(
        !member_url(&agents_tree(&cache), "alpha-researcher").exists(),
        "the removed member's URL file is gone"
    );
    assert_argvs(
        herdr.log(),
        &[
            &["pane", "close", "pane-1"],
            &["pane", "layout", "--pane", "pane-root"],
        ],
    )?;
    Ok(())
}

/// WHEN the member's pane is already gone from the record, THEN THE remove flow SHALL
/// skip the close and still commit the record.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_remove_skips_a_pane_already_gone() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let pane = PaneState::under(&cache, SESSION, "pane-r2");
    let _markers = herdr_markers();
    seed_team(
        &pane,
        &json!({
            "name": "alpha",
            "label": "Alpha",
            "tab_id": "tab-1",
            "workspace_id": "ws-1",
            "panes": [{ "pane_id": "pane-root", "member": "alpha-developer" }],
            "members": [
                { "persona": "developer", "name": "alpha-developer" },
                { "persona": "researcher", "name": "alpha-researcher" },
            ],
            "started_at": "2026-12-26T00:00:00+00:00",
        }),
    )?;
    let herdr = Herdr::new(&temp)?;
    herdr.answer_layout(&layout(&[("pane-root", 120)]))?;
    let agents = default_agents(&temp)?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "team_remove_member",
            json!({ "member": "alpha-researcher" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        answer["members"],
        json!([{ "persona": "developer", "name": "alpha-developer" }])
    );
    assert_argvs(herdr.log(), &[&["pane", "layout", "--pane", "pane-root"]])?;
    Ok(())
}

/// WHEN the remove flow is given an unknown member or the last member, THEN THE
/// refusal SHALL carry the nu sentence and touch no multiplexer.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_remove_refusals_touch_no_multiplexer() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let pane = PaneState::under(&cache, SESSION, "pane-r3");
    let _markers = herdr_markers();
    let herdr = Herdr::new(&temp)?;
    let agents = default_agents(&temp)?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec & Check
    seed_team(
        &pane,
        &json!({
            "name": "alpha",
            "label": "Alpha",
            "tab_id": "tab-1",
            "workspace_id": "ws-1",
            "panes": [{ "pane_id": "pane-root", "member": "alpha-developer" }],
            "members": [{ "persona": "developer", "name": "alpha-developer" }],
        }),
    )?;
    let unknown = engine
        .eval_command(
            "team_remove_member",
            json!({ "member": "ghost" }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("an unknown member must be refused")?;
    assert_eq!(
        raised_sentence(&unknown)?,
        "unknown member: ghost; members: alpha-developer"
    );
    let last = engine
        .eval_command(
            "team_remove_member",
            json!({ "member": "alpha-developer" }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("the last member cannot be removed")?;
    assert_eq!(
        raised_sentence(&last)?,
        "the last member cannot be removed; use /team dismiss"
    );
    assert!(
        calls_in(herdr.log())?.is_empty(),
        "a refused remove touches no multiplexer"
    );
    Ok(())
}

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
