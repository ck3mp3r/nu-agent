//! The remove flow: one member leaves the live team, its pane closes best-effort,
//! its URL file is pruned, the survivors rebalance, and the record commits without
//! it.

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::super::support::Result;
use super::super::super::fixtures::{
    Herdr, PaneState, assert_argvs, cache_file, calls_in, config_a2a, layout, raised_sentence,
    read_state, teams_engine_with, write_state,
};
use super::super::support::{
    REX_BLOCK, REX_SESSION, SESSION, agents_tree, block_in_window, default_agents, herdr_markers,
    member_url, rex_markers, rex_stub, rex_window, seed_team, write_member_url,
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

/// WHEN the remove flow runs in a live team under the rex port, THEN THE flow SHALL
/// close the member's block, prune its URL file, read the layout the close left —
/// which holds one block and so nothing to resize — and commit the record without
/// the member.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_remove_closes_the_block_and_commits() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _pane = PaneState::under(&cache, SESSION, "pane-r4");
    let _markers = rex_markers(&cache, REX_BLOCK);
    let rex = rex_stub(&temp)?;
    rex.answer("block inspect", &block_in_window("blk-root"))?;
    rex.answer("window inspect", &rex_window("Alpha", &["blk-root"], 0.5))?;
    let file = cache_file(&cache, "rex", REX_BLOCK);
    write_state(
        &file,
        &json!({
            "agent": "orchestrator",
            "model": "gpt-5",
            "team": {
                "name": "alpha",
                "label": "Alpha",
                "tab_id": "win-1",
                "workspace_id": REX_SESSION,
                "panes": [
                    { "pane_id": "blk-root", "member": "alpha-developer" },
                    { "pane_id": "blk-split-1", "member": "alpha-researcher" },
                ],
                "members": [
                    { "persona": "developer", "name": "alpha-developer" },
                    { "persona": "researcher", "name": "alpha-researcher" },
                ],
                "started_at": "2026-12-26T00:00:00+00:00",
            },
        }),
    )?;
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
    assert_eq!(
        read_state(&file)?["team"]["panes"],
        json!([{ "pane_id": "blk-root", "member": "alpha-developer" }]),
        "the record carries the surviving block only"
    );
    assert!(
        !member_url(&agents_tree(&cache), "alpha-researcher").exists(),
        "the removed member's URL file is gone"
    );
    assert_argvs(
        rex.log(),
        &[
            &["block", "inspect", REX_BLOCK],
            &["block", "close", "-s", REX_SESSION, "blk-split-1"],
            &["block", "inspect", "-s", REX_SESSION, "blk-root"],
            &["window", "inspect", "-s", REX_SESSION, "win-1", "--json"],
        ],
    )?;
    Ok(())
}

/// WHEN the remove flow closes a member out of a four-member rex team, THEN THE
/// surviving split SHALL keep the share it had while it held the gone block, and
/// the flow's own rebalance SHALL resize it to the share its two sides now hold.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_remove_rebalances_the_split_the_close_left() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _pane = PaneState::under(&cache, SESSION, "pane-r5");
    let _markers = rex_markers(&cache, REX_BLOCK);
    let rex = rex_stub(&temp)?;
    rex.answer("block inspect", &block_in_window("blk-root"))?;
    rex.answer(
        "window inspect",
        &rex_window("Alpha", &["blk-root", "blk-split-1", "blk-split-2"], 0.9),
    )?;
    let file = cache_file(&cache, "rex", REX_BLOCK);
    write_state(
        &file,
        &json!({
            "agent": "orchestrator",
            "model": "gpt-5",
            "team": {
                "name": "alpha",
                "label": "Alpha",
                "tab_id": "win-1",
                "workspace_id": REX_SESSION,
                "panes": [
                    { "pane_id": "blk-root", "member": "alpha-developer" },
                    { "pane_id": "blk-split-1", "member": "alpha-researcher" },
                    { "pane_id": "blk-split-2", "member": "alpha-reviewer" },
                    { "pane_id": "blk-split-3", "member": "alpha-tester" },
                ],
                "members": [
                    { "persona": "developer", "name": "alpha-developer" },
                    { "persona": "researcher", "name": "alpha-researcher" },
                    { "persona": "reviewer", "name": "alpha-reviewer" },
                    { "persona": "tester", "name": "alpha-tester" },
                ],
                "started_at": "2026-12-26T00:00:00+00:00",
            },
        }),
    )?;
    let agents = default_agents(&temp)?;
    write_member_url(&agents_tree(&cache), "alpha-tester", "http://127.0.0.1:1")?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "team_remove_member",
            json!({ "member": "alpha-tester" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    let panes = json!([
        { "pane_id": "blk-root", "member": "alpha-developer" },
        { "pane_id": "blk-split-1", "member": "alpha-researcher" },
        { "pane_id": "blk-split-2", "member": "alpha-reviewer" },
    ]);
    assert_eq!(
        answer["panes"], panes,
        "the answer names the three surviving blocks"
    );
    assert_eq!(
        read_state(&file)?["team"]["panes"],
        panes,
        "the record carries the surviving blocks only"
    );
    assert_argvs(
        rex.log(),
        &[
            &["block", "inspect", REX_BLOCK],
            &["block", "close", "-s", REX_SESSION, "blk-split-3"],
            &["block", "inspect", "-s", REX_SESSION, "blk-root"],
            &["window", "inspect", "-s", REX_SESSION, "win-1", "--json"],
            &[
                "api",
                "call",
                "-s",
                REX_SESSION,
                "session.resize_pane",
                "{\"after_block_id\":\"blk-split-2\",\"before_block_id\":\"blk-split-1\",\"direction\":\"horizontal\",\"ratio\":0.66666666666666663}",
            ],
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

// endregion: --- Tests
