//! The multiplexer resolution at load: the port the plugin resolves once when its
//! entry script runs, the pane key the state module names its file by, and the
//! refusals a session in no multiplexer — or a herdr pane with no session — reads.

use std::path::Path;

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::support::Result;
use super::fixtures::{
    CardServer, EnvGuard, Herdr, PaneState, Rex, assert_argvs, cache_file, calls_in, config_a2a,
    context_record, raised_sentence, read_state, teams_engine, teams_engine_with, write_state,
};
use super::flows::support::{agents_tree, default_agents, write_member_url};

// region:    --- Constants

/// The block Rex names the session in across the rex legs: the second half of the
/// pane key the state file is named after.
const REX_BLOCK: &str = "blk-rex-1";

/// The session the rex stub's own inspection answers.
const REX_SESSION: &str = "sess-1";

// endregion: --- Constants

// region:    --- Tests

/// WHEN the plugin loads in a herdr pane, THEN THE muxer SHALL resolve the herdr
/// port at load and the state file SHALL key
/// `<HERDR_SESSION>:<HERDR_PANE_ID>` — the herdr markers win over a REX_BLOCK set
/// beside them.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_herdr_load_keys_the_pane_state() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _pane = PaneState::under(&cache, "session-w1", "pane-w1");
    let _block = EnvGuard::set("REX_BLOCK", "blk-other");
    let herdr = Herdr::new(&temp)?;
    let rex = Rex::new(&temp)?;
    let engine = teams_engine(temp.path())?;

    // -- Exec
    engine
        .eval_command(
            "on_agent_started",
            json!({ "context": context_record(Some("maker"), Some("gpt-5")) }),
            EvalClass::Lifecycle,
        )
        .await?;

    // -- Check
    let state = read_state(&cache_file(&cache, "session-w1", "pane-w1"))?;
    assert_eq!(
        state["agent"],
        json!("maker"),
        "the state file the herdr pane key names carries the record"
    );
    assert!(
        !cache_file(&cache, "rex", "blk-other").exists(),
        "the herdr markers win over REX_BLOCK set beside them"
    );
    assert!(
        calls_in(herdr.log())?.is_empty(),
        "resolving the herdr port asks the herdr binary nothing"
    );
    assert!(
        calls_in(rex.log())?.is_empty(),
        "the rex port is not built while herdr is selected"
    );
    Ok(())
}

/// WHEN the plugin loads with only REX_BLOCK set, THEN THE rex port SHALL resolve
/// at load and a spawned team's record SHALL land in the pane file keyed
/// `rex:<REX_BLOCK>`.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_load_spawns_into_the_rex_pane_state() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _markers = rex_markers(&cache, REX_BLOCK);
    let rex = rex_stub(&temp)?;
    rex.answer(
        "window new",
        &json!({ "window_id": "win-1", "block_ids": ["blk-root", "blk-other"] }).to_string(),
    )?;
    rex.answer("block call", "written")?;
    rex.answer(
        "block inspect",
        &format!("block blk-root\nwindow: win-1\nsession: {REX_SESSION}\n"),
    )?;
    rex.answer(
        "window inspect",
        &json!({ "label": "team alpha", "layers": [{ "blocks": [0, 1, 2] }] }).to_string(),
    )?;
    let cards = CardServer::start()?;
    let agents = default_agents(&temp)?;
    for name in [
        "team-alpha-developer",
        "team-alpha-researcher",
        "team-alpha-reviewer",
    ] {
        write_member_url(&agents_tree(&cache), name, cards.url())?;
    }
    let file = cache_file(&cache, "rex", REX_BLOCK);
    write_state(
        &file,
        &json!({ "agent": "orchestrator", "model": "gpt-5", "team": null }),
    )?;
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "team_spawn",
            json!({ "label": "team alpha" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(answer["name"], json!("team-alpha"));
    let state = read_state(&file)?;
    assert_eq!(
        state["team"]["name"],
        json!("team-alpha"),
        "the record lands in the rex pane's file"
    );
    assert_eq!(
        state["agent"],
        json!("orchestrator"),
        "the persona the pane carried stays beside the team"
    );
    assert_eq!(
        calls_in(rex.log())?.first().map(Vec::as_slice),
        Some(["block", "inspect", REX_BLOCK].map(String::from).as_slice()),
        "the load-time session lookup leads the rex calls"
    );
    Ok(())
}

/// WHEN the plugin loads in a session the environment names no multiplexer for,
/// THEN THE load SHALL refuse with the muxer resolver's own sentence.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_load_refuses_without_a_multiplexer() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let _socket = EnvGuard::remove("HERDR_SOCKET_PATH");
    let _session = EnvGuard::remove("HERDR_SESSION");
    let _pane = EnvGuard::remove("HERDR_PANE_ID");
    let _block = EnvGuard::remove("REX_BLOCK");

    // -- Exec
    let failure = teams_engine(temp.path())
        .err()
        .ok_or("a session in no multiplexer must be refused at load")?;

    // -- Check
    assert_eq!(
        load_sentence(failure.as_ref())?,
        "no supported multiplexer detected",
        "the load refusal carries the muxer resolver's own sentence"
    );
    Ok(())
}

/// WHEN the herdr markers are set and HERDR_SESSION is empty, THEN THE load SHALL
/// refuse: no key names the state file, so the herdr port cannot be built.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_load_refuses_a_herdr_pane_without_a_session() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let _socket = EnvGuard::set("HERDR_SOCKET_PATH", "/tmp/herdr-wiring.sock");
    let _session = EnvGuard::remove("HERDR_SESSION");
    let _pane = EnvGuard::set("HERDR_PANE_ID", "pane-w2");
    let _block = EnvGuard::remove("REX_BLOCK");

    // -- Exec
    let failure = teams_engine(temp.path())
        .err()
        .ok_or("a herdr pane with no session must be refused at load")?;

    // -- Check
    assert_eq!(
        load_sentence(failure.as_ref())?,
        "the herdr pane state needs HERDR_SESSION",
        "the load refusal names the marker the pane key needs"
    );
    Ok(())
}

/// WHEN `team_add_member` runs under the resolved rex port, THEN THE flow SHALL
/// refuse at its first verb: the rex port carries no split for it.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_add_refuses_at_its_first_verb() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _markers = rex_markers(&cache, REX_BLOCK);
    let rex = rex_stub(&temp)?;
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
        .ok_or("an add under the rex port must be refused")?;

    // -- Check
    assert_eq!(
        raised_sentence(&failure)?,
        "adding a member needs the herdr multiplexer",
        "the add flow refuses at its first verb"
    );
    assert_argvs(rex.log(), &[&["block", "inspect", REX_BLOCK]])?;
    assert_eq!(
        read_state(&file)?["team"]["members"],
        json!([{ "persona": "developer", "name": "alpha-developer" }]),
        "a refused add leaves the record as it was"
    );
    Ok(())
}

/// WHEN `team_remove_member` runs under the resolved rex port, THEN THE flow SHALL
/// refuse at its first verb: the rex port carries no close for it.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_remove_refuses_at_its_first_verb() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _markers = rex_markers(&cache, REX_BLOCK);
    let rex = rex_stub(&temp)?;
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
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;

    // -- Exec
    let failure = engine
        .eval_command(
            "team_remove_member",
            json!({ "member": "alpha-researcher" }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("a remove under the rex port must be refused")?;

    // -- Check
    assert_eq!(
        raised_sentence(&failure)?,
        "removing a member needs the herdr multiplexer",
        "the remove flow refuses at its first verb"
    );
    assert_argvs(rex.log(), &[&["block", "inspect", REX_BLOCK]])?;
    assert_eq!(
        read_state(&file)?["team"]["members"],
        json!([
            { "persona": "developer", "name": "alpha-developer" },
            { "persona": "researcher", "name": "alpha-researcher" },
        ]),
        "a refused remove leaves the record as it was"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// The markers a rex session carries: the cache root `cache`, no herdr marker,
/// and `block` as the Rex block marker.
#[cfg(unix)]
fn rex_markers(cache: &Path, block: &str) -> [EnvGuard; 5] {
    [
        EnvGuard::set("NU_AGENT_CACHE_HOME", cache),
        EnvGuard::remove("HERDR_SOCKET_PATH"),
        EnvGuard::remove("HERDR_SESSION"),
        EnvGuard::remove("HERDR_PANE_ID"),
        EnvGuard::set("REX_BLOCK", block),
    ]
}

/// A rex stub whose session lookup answers the fixture session.
#[cfg(unix)]
fn rex_stub(temp: &tempfile::TempDir) -> Result<Rex> {
    let rex = Rex::new(temp)?;
    rex.answer(
        "block inspect session",
        &format!("session: {REX_SESSION}\n"),
    )?;
    Ok(rex)
}

/// The sentence a load refusal carried: the declaration's own lead-in, the Lua
/// runtime's `runtime error:` and then the sentence the script raised, with only
/// the runtime's traceback after it.
#[cfg(unix)]
fn load_sentence(failure: &dyn std::error::Error) -> Result<String> {
    let text = failure.to_string();
    let rest = text
        .split_once("could not be declared: ")
        .ok_or_else(|| format!("the failure must be the declaration's own, got `{text}`"))?
        .1;
    let rest = rest
        .strip_prefix("runtime error: ")
        .ok_or_else(|| format!("the failure must be the script's own, got `{rest}`"))?;
    let sentence = rest.split('\n').next().unwrap_or_default();
    if !rest[sentence.len()..].starts_with("\nstack traceback:\n") {
        return Err(format!("nothing the script wrote may follow the sentence: {rest:?}").into());
    }
    Ok(sentence.to_string())
}

// endregion: --- Test Support
