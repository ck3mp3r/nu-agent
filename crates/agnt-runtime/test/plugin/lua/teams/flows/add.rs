//! The add flow: one more member joins a live team, or the pane the flow made goes
//! back out with the URL file the member may have left.

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{
    CardServer, Herdr, PaneState, assert_argvs, cache_file, calls_in, config_a2a, layout,
    raised_sentence, read_state, teams_engine_with,
};
use super::support::{
    agents_tree, default_agents, herdr_markers, member_url, seed_team, session_cwd,
    write_member_url,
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
    let pane = PaneState::under(&cache, "session-a1", "pane-a1");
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
    let state = read_state(&cache_file(&cache, "session-a1", "pane-a1"))?;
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
    let pane = PaneState::under(&cache, "session-a2", "pane-a2");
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
    let state = read_state(&cache_file(&cache, "session-a2", "pane-a2"))?;
    assert_eq!(
        state["team"]["members"],
        json!([{ "persona": "developer", "name": "alpha-developer" }]),
        "the record still holds the old members only"
    );
    Ok(())
}

// endregion: --- Tests
