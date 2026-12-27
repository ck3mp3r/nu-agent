//! The add flow: one more member joins a live team, or the pane the flow made goes
//! back out with the URL file the member may have left.

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{
    CardServer, Herdr, PaneState, assert_argvs, cache_file, calls_in, config_a2a, layout,
    raised_sentence, read_state, teams_engine_with, write_state,
};
use super::support::{
    REX_BLOCK, REX_SESSION, SESSION, agents_tree, block_in_window, default_agents, herdr_markers,
    member_url, rex_markers, rex_stub, rex_window, seed_team, session_cwd, write_member_url,
};

// region:    --- Tests

/// WHEN the add flow runs in a live team, THEN THE flow SHALL split the chain's last
/// pane, run the new daemon, verify the whole roster, wait for the one new card and
/// commit the record with the member appended.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_add_appends_one_member() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let pane = PaneState::under(&cache, SESSION, "pane-a1");
    let _markers = herdr_markers();
    seed_team(
        &pane,
        &json!({
            "name": "alpha",
            "label": "Alpha",
            "tab_id": "tab-1",
            "workspace_id": "ws-1",
            "panes": [{ "pane_id": "pane-root", "member": "alpha-developer" }],
            "members": [{ "persona": "developer", "name": "alpha-developer" }],
            "started_at": "2026-12-26T00:00:00+00:00",
        }),
    )?;
    let herdr = Herdr::new(&temp)?;
    herdr.answer_layout(&layout(&[("pane-root", 60), ("pane-1", 60)]))?;
    let cards = CardServer::start()?;
    let agents = default_agents(&temp)?;
    write_member_url(&agents_tree(&cache), "alpha-researcher", cards.url())?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "team_add_member",
            json!({ "persona": "researcher" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    let members = json!([
        { "persona": "developer", "name": "alpha-developer" },
        { "persona": "researcher", "name": "alpha-researcher" },
    ]);
    let panes = json!([
        { "pane_id": "pane-root", "member": "alpha-developer" },
        { "pane_id": "pane-1", "member": "alpha-researcher" },
    ]);
    assert_eq!(
        answer["members"], members,
        "the answer carries the new member"
    );
    assert_eq!(answer["panes"], panes);
    let state = read_state(&cache_file(&cache, SESSION, "pane-a1"))?;
    assert_eq!(state["team"]["members"], members);
    assert_eq!(
        state["team"]["started_at"],
        json!("2026-12-26T00:00:00+00:00"),
        "the record keeps the fields the add did not touch"
    );
    let cwd = session_cwd(&temp)?;
    assert_argvs(
        herdr.log(),
        &[
            &[
                "pane",
                "split",
                "pane-root",
                "--direction",
                "right",
                "--ratio",
                "0.5",
                "--no-focus",
                "--cwd",
                cwd.as_str(),
            ],
            &[
                "pane",
                "run",
                "pane-1",
                "^agent",
                "a2a",
                "--agent",
                "researcher",
                "--name",
                "alpha-researcher",
            ],
            &["pane", "layout", "--pane", "pane-root"],
            &["pane", "layout", "--pane", "pane-root"],
        ],
    )?;
    Ok(())
}

/// WHEN the add flow fails after its pane exists, THEN THE flow SHALL close the new
/// pane, remove the URL file the member may have left, and leave the record as it
/// was.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_add_takes_the_pane_and_url_back_on_failure() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let pane = PaneState::under(&cache, SESSION, "pane-a2");
    let _markers = herdr_markers();
    seed_team(
        &pane,
        &json!({
            "name": "alpha",
            "label": "Alpha",
            "tab_id": "tab-1",
            "workspace_id": "ws-1",
            "panes": [{ "pane_id": "pane-root", "member": "alpha-developer" }],
            "members": [{ "persona": "developer", "name": "alpha-developer" }],
            "started_at": "2026-12-26T00:00:00+00:00",
        }),
    )?;
    let herdr = Herdr::new(&temp)?;
    herdr.answer_layout(&layout(&[("pane-root", 100), ("pane-1", 10)]))?;
    let agents = default_agents(&temp)?;
    write_member_url(
        &agents_tree(&cache),
        "alpha-researcher",
        "http://127.0.0.1:1",
    )?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let failure = engine
        .eval_command(
            "team_add_member",
            json!({ "persona": "researcher" }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("an add whose layout does not match must be taken back")?;

    // -- Check
    let sentence = raised_sentence(&failure)?;
    assert!(
        sentence.starts_with("pane widths are unequal: "),
        "the verify sentence is what the tool reports: {sentence}"
    );
    let calls = calls_in(herdr.log())?;
    assert_eq!(
        calls.last().map(Vec::as_slice),
        Some(["pane", "close", "pane-1"].map(String::from).as_slice()),
        "the flow takes the new pane back"
    );
    assert!(
        !member_url(&agents_tree(&cache), "alpha-researcher").exists(),
        "the URL file the member may have left is removed"
    );
    let state = read_state(&cache_file(&cache, SESSION, "pane-a2"))?;
    assert_eq!(
        state["team"]["members"],
        json!([{ "persona": "developer", "name": "alpha-developer" }]),
        "the record still holds the old members only"
    );
    Ok(())
}

/// WHEN the add flow runs in a live team under the rex port, THEN THE flow SHALL
/// split the chain's last block, write the new daemon into it, resize the window
/// back to even, verify the roster and commit the record with the member appended.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_add_appends_one_member() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _pane = PaneState::under(&cache, SESSION, "pane-a3");
    let _markers = rex_markers(&cache, REX_BLOCK);
    let rex = rex_stub(&temp)?;
    rex.answer("block inspect", &block_in_window("blk-root"))?;
    rex.answer(
        "window inspect",
        &rex_window("Alpha", &["blk-root", "blk-split-1"], 0.7),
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
                "panes": [{ "pane_id": "blk-root", "member": "alpha-developer" }],
                "members": [{ "persona": "developer", "name": "alpha-developer" }],
                "started_at": "2026-12-26T00:00:00+00:00",
            },
        }),
    )?;
    let cards = CardServer::start()?;
    let agents = default_agents(&temp)?;
    write_member_url(&agents_tree(&cache), "alpha-researcher", cards.url())?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;
    let cwd = session_cwd(&temp)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "team_add_member",
            json!({ "persona": "researcher" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    let members = json!([
        { "persona": "developer", "name": "alpha-developer" },
        { "persona": "researcher", "name": "alpha-researcher" },
    ]);
    let panes = json!([
        { "pane_id": "blk-root", "member": "alpha-developer" },
        { "pane_id": "blk-split-1", "member": "alpha-researcher" },
    ]);
    assert_eq!(
        answer["members"], members,
        "the answer carries the new member"
    );
    assert_eq!(answer["panes"], panes);
    assert_eq!(
        read_state(&file)?["team"]["panes"],
        panes,
        "the committed record names the new block"
    );
    assert_argvs(
        rex.log(),
        &[
            &["block", "inspect", REX_BLOCK],
            &[
                "split",
                "-s",
                REX_SESSION,
                "-b",
                "blk-root",
                "--split",
                "right",
                "--ratio",
                "50",
                "--focus=false",
                "-c",
                cwd.as_str(),
                "--json",
            ],
            &[
                "block",
                "call",
                "-s",
                REX_SESSION,
                "-b",
                "blk-split-1",
                "write",
                "{\"data\":\"^agent a2a --agent researcher --name alpha-researcher\\n\"}",
            ],
            &["block", "inspect", "-s", REX_SESSION, "blk-root"],
            &["window", "inspect", "-s", REX_SESSION, "win-1", "--json"],
            &[
                "api",
                "call",
                "-s",
                REX_SESSION,
                "session.resize_pane",
                "{\"after_block_id\":\"blk-split-1\",\"before_block_id\":\"blk-root\",\"direction\":\"horizontal\",\"ratio\":0.5}",
            ],
            &["block", "inspect", "-s", REX_SESSION, "blk-root"],
            &["window", "inspect", "-s", REX_SESSION, "win-1", "--json"],
        ],
    )?;
    Ok(())
}

/// WHEN the rex add flow fails after its block exists, THEN THE flow SHALL close the
/// new block, remove the URL file the member may have left, and leave the record as
/// it was.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_add_takes_the_block_and_url_back_on_failure() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _pane = PaneState::under(&cache, SESSION, "pane-a4");
    let _markers = rex_markers(&cache, REX_BLOCK);
    let rex = rex_stub(&temp)?;
    rex.answer("block inspect", &block_in_window("blk-root"))?;
    rex.answer(
        "window inspect",
        &rex_window("Beta", &["blk-root", "blk-split-1"], 0.5),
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
                "panes": [{ "pane_id": "blk-root", "member": "alpha-developer" }],
                "members": [{ "persona": "developer", "name": "alpha-developer" }],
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
    let failure = engine
        .eval_command(
            "team_add_member",
            json!({ "persona": "researcher" }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("an add whose window does not match the roster must be taken back")?;

    // -- Check
    assert_eq!(
        raised_sentence(&failure)?,
        "rex window win-1 shows 2 blocks labelled Beta; expected 2 under Alpha",
        "the verify sentence is what the tool reports"
    );
    let calls = calls_in(rex.log())?;
    assert_eq!(
        calls.last().map(Vec::as_slice),
        Some(
            ["block", "close", "-s", REX_SESSION, "blk-split-1"]
                .map(String::from)
                .as_slice()
        ),
        "the flow takes the new block back"
    );
    assert!(
        !member_url(&agents_tree(&cache), "alpha-researcher").exists(),
        "the URL file the member may have left is removed"
    );
    assert_eq!(
        read_state(&file)?["team"]["members"],
        json!([{ "persona": "developer", "name": "alpha-developer" }]),
        "the record still holds the old members only"
    );
    Ok(())
}

// endregion: --- Tests
