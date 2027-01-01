//! The spawn flow: the record it commits, the refusals that leave no tab behind,
//! and the take-back that abandons a workspace whose team never came up.

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{
    CardServer, Herdr, PaneState, assert_argvs, cache_file, calls_in, config_a2a, layout,
    raised_sentence, read_state, teams_engine_with,
};
use super::support::{
    SESSION, WORKSPACE, agents_tree, default_agents, herdr_markers, seed_orchestrator, seed_team,
    session_cwd, write_member_url,
};

// region:    --- Tests

/// WHEN a spawn is given a label and no persona list in a clean pane, THEN THE flow
/// SHALL mount the default personas, commit the team record beside the persona and
/// answer the record without its timestamp.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_spawn_commits_the_team_record() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let pane = PaneState::under(&cache, SESSION, "pane-f1");
    let _markers = herdr_markers();
    seed_orchestrator(&pane)?;
    let herdr = Herdr::new(&temp)?;
    herdr.answer_create("tab-1", "ws-1", "pane-root")?;
    herdr.answer_layout(&layout(&[
        ("pane-root", 40),
        ("pane-1", 40),
        ("pane-2", 40),
    ]))?;
    let cards = CardServer::start()?;
    let agents = default_agents(&temp)?;
    for name in [
        "team-alpha-developer",
        "team-alpha-researcher",
        "team-alpha-reviewer",
    ] {
        write_member_url(&agents_tree(&cache), name, cards.url())?;
    }
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;
    let cwd = session_cwd(&temp)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "team_spawn",
            json!({ "label": "team alpha" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    let panes = json!([
        { "pane_id": "pane-root", "member": "team-alpha-developer" },
        { "pane_id": "pane-1", "member": "team-alpha-researcher" },
        { "pane_id": "pane-2", "member": "team-alpha-reviewer" },
    ]);
    let members = json!([
        { "persona": "developer", "name": "team-alpha-developer" },
        { "persona": "researcher", "name": "team-alpha-researcher" },
        { "persona": "reviewer", "name": "team-alpha-reviewer" },
    ]);
    assert_eq!(
        answer,
        json!({
            "name": "team-alpha",
            "label": "team alpha",
            "tab_id": "tab-1",
            "workspace_id": "ws-1",
            "panes": panes,
            "members": members,
        }),
        "the answer is the record without its timestamp"
    );
    let state = read_state(&cache_file(&cache, SESSION, "pane-f1"))?;
    assert_eq!(state["agent"], json!("orchestrator"), "the persona stays");
    assert_eq!(state["team"]["name"], json!("team-alpha"));
    assert_eq!(state["team"]["panes"], panes);
    assert_eq!(state["team"]["members"], members);
    let started = state["team"]["started_at"]
        .as_str()
        .ok_or("the record must carry its timestamp")?;
    super::support::assert_timestamp(started);
    assert_argvs(
        herdr.log(),
        &[
            &[
                "tab",
                "create",
                "--workspace",
                WORKSPACE,
                "--label",
                "team alpha",
                "--cwd",
                cwd.as_str(),
                "--no-focus",
            ],
            &[
                "pane",
                "split",
                "pane-root",
                "--direction",
                "right",
                "--ratio",
                "0.3333333333333333",
                "--cwd",
                cwd.as_str(),
            ],
            &[
                "pane",
                "split",
                "pane-1",
                "--direction",
                "right",
                "--ratio",
                "0.5",
                "--cwd",
                cwd.as_str(),
            ],
            &[
                "pane",
                "run",
                "pane-root",
                "^agent",
                "a2a",
                "--agent",
                "developer",
                "--name",
                "team-alpha-developer",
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
                "team-alpha-researcher",
            ],
            &[
                "pane",
                "run",
                "pane-2",
                "^agent",
                "a2a",
                "--agent",
                "reviewer",
                "--name",
                "team-alpha-reviewer",
            ],
            &["pane", "layout", "--pane", "pane-root"],
        ],
    )?;
    Ok(())
}

/// WHEN a spawn is refused before any muxer call, THEN THE refusal SHALL carry the
/// nu sentence, the stub SHALL have recorded nothing, and the state file SHALL be
/// as it was.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_spawn_refusals_leave_no_tab_behind() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let pane = PaneState::under(&cache, SESSION, "pane-f2");
    let _markers = herdr_markers();
    let herdr = Herdr::new(&temp)?;
    let cards = CardServer::start()?;
    let agents = default_agents(&temp)?;
    write_member_url(&agents_tree(&cache), "team-alpha-developer", cards.url())?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;
    let team = json!({ "name": "busy", "label": "Busy", "members": [] });

    // -- Exec & Check
    seed_team(&pane, &team)?;
    let active = engine
        .eval_command("team_spawn", json!({ "label": "alpha" }), EvalClass::Tool)
        .await
        .err()
        .ok_or("a spawn while a team is active must be refused")?;
    assert_eq!(
        raised_sentence(&active)?,
        "a team is active; run /team dismiss first"
    );
    seed_orchestrator(&pane)?;
    let empty = engine
        .eval_command(
            "team_spawn",
            json!({ "label": "alpha", "personas": [] }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("a spawn with no members requested must be refused")?;
    assert_eq!(raised_sentence(&empty)?, "no members requested");
    let unknown = engine
        .eval_command(
            "team_spawn",
            json!({ "label": "alpha", "personas": ["developer", "ghost"] }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("a spawn naming an unknown persona must be refused")?;
    assert_eq!(
        raised_sentence(&unknown)?,
        "unknown persona: ghost; available personas: developer, researcher, reviewer"
    );
    assert!(
        calls_in(herdr.log())?.is_empty(),
        "a refused spawn touches no multiplexer"
    );
    assert_eq!(
        read_state(&cache_file(&cache, SESSION, "pane-f2"))?["team"],
        json!(null),
        "a refused spawn writes no team"
    );
    Ok(())
}

/// WHEN the layout verify fails, THEN THE flow SHALL abandon the workspace it made
/// and re-raise the verify sentence, leaving no team in the state.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_spawn_abandons_a_workspace_its_verify_refuses() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let pane = PaneState::under(&cache, SESSION, "pane-f3");
    let _markers = herdr_markers();
    seed_orchestrator(&pane)?;
    let herdr = Herdr::new(&temp)?;
    herdr.answer_create("tab-1", "ws-1", "pane-root")?;
    herdr.answer_layout(&layout(&[
        ("pane-root", 100),
        ("pane-1", 10),
        ("pane-2", 10),
    ]))?;
    let cards = CardServer::start()?;
    let agents = default_agents(&temp)?;
    for name in [
        "team-alpha-developer",
        "team-alpha-researcher",
        "team-alpha-reviewer",
    ] {
        write_member_url(&agents_tree(&cache), name, cards.url())?;
    }
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let failure = engine
        .eval_command("team_spawn", json!({ "label": "alpha" }), EvalClass::Tool)
        .await
        .err()
        .ok_or("a layout whose widths do not match must be refused")?;

    // -- Check
    let sentence = raised_sentence(&failure)?;
    assert!(
        sentence.starts_with("pane widths are unequal: "),
        "the verify sentence is what the tool reports: {sentence}"
    );
    let calls = calls_in(herdr.log())?;
    assert_eq!(
        calls.last().map(Vec::as_slice),
        Some(["tab", "close", "tab-1"].map(String::from).as_slice()),
        "the flow abandons the workspace it made"
    );
    assert_eq!(
        read_state(&cache_file(&cache, SESSION, "pane-f3"))?["team"],
        json!(null),
        "an abandoned spawn writes no team"
    );
    Ok(())
}

/// WHEN the session is not the orchestrator, THEN THE guard SHALL refuse before the
/// state's active team is read, and no muxer call SHALL be made.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_spawn_guards_before_it_reads_the_state_team() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let pane = PaneState::under(&cache, SESSION, "pane-f5");
    let _markers = herdr_markers();
    let herdr = Herdr::new(&temp)?;
    let agents = default_agents(&temp)?;
    pane.seed(&json!({
        "agent": "developer",
        "model": "gpt-5",
        "team": { "name": "busy", "label": "Busy", "members": [] },
    }))?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let failure = engine
        .eval_command("team_spawn", json!({ "label": "alpha" }), EvalClass::Tool)
        .await
        .err()
        .ok_or("a spawn outside a team session must be refused")?;

    // -- Check
    assert_eq!(
        raised_sentence(&failure)?,
        "teams runs only in an orchestrator session",
        "the guard speaks before the active-team check"
    );
    assert!(
        calls_in(herdr.log())?.is_empty(),
        "a refused spawn touches no multiplexer"
    );
    Ok(())
}

/// WHEN the workspace the pane runs in is not the one `tab create` put the tab in,
/// THEN THE flow SHALL abandon the tab it made, name both workspaces in one
/// sentence, and write no team record.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_spawn_refuses_a_tab_in_another_workspace() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let pane = PaneState::under(&cache, SESSION, "pane-f6");
    let _markers = herdr_markers();
    seed_orchestrator(&pane)?;
    let herdr = Herdr::new(&temp)?;
    herdr.answer_create("tab-1", "ws-7", "pane-root")?;
    let cards = CardServer::start()?;
    let agents = default_agents(&temp)?;
    for name in [
        "team-alpha-developer",
        "team-alpha-researcher",
        "team-alpha-reviewer",
    ] {
        write_member_url(&agents_tree(&cache), name, cards.url())?;
    }
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let failure = engine
        .eval_command("team_spawn", json!({ "label": "alpha" }), EvalClass::Tool)
        .await
        .err()
        .ok_or("a tab in another workspace must be refused")?;

    // -- Check
    assert_eq!(
        raised_sentence(&failure)?,
        format!("the tab landed in workspace ws-7, not the pane's workspace {WORKSPACE}"),
        "the refusal names both workspaces"
    );
    let calls = calls_in(herdr.log())?;
    assert_eq!(
        calls.last().map(Vec::as_slice),
        Some(["tab", "close", "tab-1"].map(String::from).as_slice()),
        "the flow abandons the tab it made"
    );
    assert_eq!(
        calls.len(),
        2,
        "the flow creates no pane in the workspace the tab landed in"
    );
    assert_eq!(
        read_state(&cache_file(&cache, SESSION, "pane-f6"))?["team"],
        json!(null),
        "a refused spawn writes no team"
    );
    Ok(())
}

// endregion: --- Tests
