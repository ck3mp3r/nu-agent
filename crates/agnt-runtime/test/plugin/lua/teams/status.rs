//! The team guard and the status tool: the two faces of the plugin that read the
//! session's own state and settings without touching a multiplexer.

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::support::Result;
use super::fixtures::{
    PERSONAS, PaneState, agents_dir, config_a2a, raised_sentence, teams_engine_with,
};

// region:    --- Constants

/// The guard's refusal of a session whose agent is not the orchestrator.
const GUARD_SESSION: &str = "teams runs only in an orchestrator session";

/// The guard's refusal of a session with no A2A transport.
const GUARD_TRANSPORT: &str =
    "this session has no A2A transport; start the orchestrator with the a2a subcommand";

/// The persona list a bare spawn launches, in pane order.
const DEFAULT_PERSONAS: [&str; 3] = ["developer", "researcher", "reviewer"];

// endregion: --- Constants

// region:    --- Tests

/// WHEN a mutation tool is called from a session whose agent is not the
/// orchestrator, THEN THE call SHALL raise the guard's session sentence.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_guard_refuses_a_session_that_is_not_the_orchestrator() -> Result<()>
{
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let pane = PaneState::under(&temp.path().join("cache"), "session-g1", "pane-1");
    pane.seed(&json!({ "agent": "developer", "model": null, "team": null }))?;
    let agents = agents_dir(&temp)?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let failure = engine
        .eval_command(
            "team_add_member",
            json!({ "persona": "developer" }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("a session whose agent is not the orchestrator must be refused")?;

    // -- Check
    assert_eq!(raised_sentence(&failure)?, GUARD_SESSION);
    Ok(())
}

/// WHEN a mutation tool is called from an orchestrator session with no A2A
/// transport, THEN THE call SHALL raise the guard's transport sentence.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_guard_refuses_a_session_without_a2a() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let pane = PaneState::under(&temp.path().join("cache"), "session-g2", "pane-2");
    pane.seed(&json!({ "agent": "orchestrator", "model": null, "team": null }))?;
    let agents = agents_dir(&temp)?;
    let engine = teams_engine_with(temp.path(), config_a2a(false), &agents)?;

    // -- Exec
    let failure = engine
        .eval_command(
            "team_add_member",
            json!({ "persona": "developer" }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("a session with no A2A transport must be refused")?;

    // -- Check
    assert_eq!(raised_sentence(&failure)?, GUARD_TRANSPORT);
    Ok(())
}

/// WHEN the status tool is called by a session that is not the orchestrator and
/// has no A2A transport, THEN THE call SHALL still answer: the report takes no
/// guard.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_status_answers_without_a_guard() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let pane = PaneState::under(&temp.path().join("cache"), "session-s1", "pane-3");
    pane.seed(&json!({ "agent": "developer", "model": null, "team": null }))?;
    let agents = agents_dir(&temp)?;
    let engine = teams_engine_with(temp.path(), config_a2a(false), &agents)?;

    // -- Exec
    let answer = engine
        .eval_command("team_status", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        answer["default-personas"],
        json!(DEFAULT_PERSONAS),
        "the answer must carry the default personas in pane order"
    );
    assert_eq!(
        answer["available-personas"],
        json!(PERSONAS),
        "the answer must carry the slugs the session's persona directory holds, sorted"
    );
    assert!(
        answer.get("active").is_none(),
        "a pane with no team must report no active team: the answer face has no \
         script-side null, so the key is absent; got {answer}"
    );
    Ok(())
}

/// WHEN a team is active, THEN THE status answer SHALL carry its record.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_status_reports_the_active_team() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let pane = PaneState::under(&temp.path().join("cache"), "session-s2", "pane-4");
    let team = json!({
        "name": "alpha",
        "label": "Alpha",
        "members": [{ "persona": "developer", "name": "alpha-developer" }],
    });
    pane.seed(&json!({ "agent": "orchestrator", "model": "gpt-5", "team": team }))?;
    let agents = agents_dir(&temp)?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let answer = engine
        .eval_command("team_status", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        answer["active"], team,
        "the answer must carry the active team's record"
    );
    Ok(())
}

// endregion: --- Tests
