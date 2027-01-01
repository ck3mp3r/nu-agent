//! The parity sweep: one walk over every command the manifest declares — both
//! lifecycle handlers and the five tools — with the herdr stub, the card server and
//! the state file read back at every step.

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::support::Result;
use super::fixtures::{
    CardServer, Herdr, PaneState, assert_argvs, cache_file, config_a2a, context_record, layout,
    nushell_manifest, raised_sentence, read_state, teams_engine_with,
};
use super::flows::support::{
    SESSION, WORKSPACE, agents_tree, assert_timestamp, default_agents, herdr_markers,
    seed_orchestrator, session_cwd, write_member_url,
};

// region:    --- Constants

/// Every command the twin's manifest declares: the two handlers and the five tools.
const DECLARED: [&str; 7] = [
    "on_agent_started",
    "on_agent_switched",
    "team_spawn",
    "team_add_member",
    "team_remove_member",
    "team_dismiss",
    "team_status",
];

// endregion: --- Constants

// region:    --- Tests

/// WHEN every declared command runs in one session, THEN each walk step SHALL
/// answer or refuse with the twin's sentence, the state file SHALL hold the step's
/// record, and the herdr stub SHALL have recorded the whole argv sequence.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_parity_sweep_walks_every_declared_command() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let pane = PaneState::under(&cache, SESSION, "pane-sweep");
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
    let urls = agents_tree(&cache);
    for name in [
        "sweep-developer",
        "sweep-researcher",
        "sweep-reviewer",
        "sweep-developer-2",
    ] {
        write_member_url(&urls, name, cards.url())?;
    }
    let engine = teams_engine_with(temp.path(), config_a2a(true), &agents)?;
    let state_file = cache_file(&cache, SESSION, "pane-sweep");
    let cwd = session_cwd(&temp)?;

    // -- 1. the first handler records the persona
    engine
        .eval_command(
            "on_agent_started",
            json!({ "context": context_record(Some("orchestrator"), Some("gpt-5")) }),
            EvalClass::Lifecycle,
        )
        .await?;
    let state = read_state(&state_file)?;
    assert_eq!(state["agent"], json!("orchestrator"));
    assert_eq!(state["model"], json!("gpt-5"));
    assert_eq!(state["team"], json!(null));

    // -- 2. the status reports the personas and no team
    let idle = engine
        .eval_command("team_status", json!({}), EvalClass::Tool)
        .await?;
    assert_eq!(
        idle,
        json!({
            "default-personas": ["developer", "researcher", "reviewer"],
            "available-personas": ["developer", "researcher", "reviewer"],
        })
    );

    // -- 3. the spawn commits the team record
    let spawned = engine
        .eval_command("team_spawn", json!({ "label": "sweep" }), EvalClass::Tool)
        .await?;
    let members = json!([
        { "persona": "developer", "name": "sweep-developer" },
        { "persona": "researcher", "name": "sweep-researcher" },
        { "persona": "reviewer", "name": "sweep-reviewer" },
    ]);
    let panes = json!([
        { "pane_id": "pane-root", "member": "sweep-developer" },
        { "pane_id": "pane-1", "member": "sweep-researcher" },
        { "pane_id": "pane-2", "member": "sweep-reviewer" },
    ]);
    let team = json!({
        "name": "sweep",
        "label": "sweep",
        "tab_id": "tab-1",
        "workspace_id": "ws-1",
        "panes": panes,
        "members": members,
    });
    assert_eq!(
        spawned, team,
        "the spawn answers the record without its timestamp"
    );
    let state = read_state(&state_file)?;
    let started = state["team"]["started_at"]
        .as_str()
        .ok_or("the committed record carries its timestamp")?;
    assert_timestamp(started);
    assert_eq!(state["team"]["members"], members);

    // -- 4. a second spawn refuses while the team is active
    let busy = engine
        .eval_command("team_spawn", json!({ "label": "again" }), EvalClass::Tool)
        .await
        .err()
        .ok_or("a second spawn must be refused")?;
    assert_eq!(
        raised_sentence(&busy)?,
        "a team is active; run /team dismiss first"
    );

    // -- 5. the status reports the active team
    let active = engine
        .eval_command("team_status", json!({}), EvalClass::Tool)
        .await?;
    assert_eq!(active["active"]["name"], json!("sweep"));

    // -- 6. the add appends one member whose persona is already held
    herdr.answer_layout(&layout(&[
        ("pane-root", 30),
        ("pane-1", 30),
        ("pane-2", 30),
        ("pane-3", 30),
    ]))?;
    let added = engine
        .eval_command(
            "team_add_member",
            json!({ "persona": "developer" }),
            EvalClass::Tool,
        )
        .await?;
    assert_eq!(
        added["members"],
        json!([
            { "persona": "developer", "name": "sweep-developer" },
            { "persona": "researcher", "name": "sweep-researcher" },
            { "persona": "reviewer", "name": "sweep-reviewer" },
            { "persona": "developer", "name": "sweep-developer-2" },
        ]),
        "the second developer takes the first free ordinal key"
    );

    // -- 7. the remove drops that member again
    let removed = engine
        .eval_command(
            "team_remove_member",
            json!({ "member": "sweep-developer-2" }),
            EvalClass::Tool,
        )
        .await?;
    assert_eq!(
        removed["members"], members,
        "the record is back to three members"
    );
    assert!(
        !urls.join("sweep-developer-2.url").exists(),
        "the removed member's URL file is pruned"
    );

    // -- 8. a remove of a name the record does not hold refuses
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
        "unknown member: ghost; members: sweep-developer, sweep-researcher, sweep-reviewer"
    );

    // -- 9. the dismiss clears the team and answers the record it removed
    let dismissed = engine
        .eval_command("team_dismiss", json!({}), EvalClass::Tool)
        .await?;
    assert_eq!(dismissed["name"], json!("sweep"));
    assert_eq!(read_state(&state_file)?["team"], json!(null));

    // -- 10. the second handler records the switched persona
    engine
        .eval_command(
            "on_agent_switched",
            json!({ "context": context_record(Some("coder"), Some("opus")) }),
            EvalClass::Lifecycle,
        )
        .await?;
    let state = read_state(&state_file)?;
    assert_eq!(state["agent"], json!("coder"));
    assert_eq!(state["model"], json!("opus"));
    assert_eq!(state["team"], json!(null), "the team stays cleared");

    // -- the walk covered every command the twin declares
    let manifest = nushell_manifest()?;
    let mut declared: Vec<String> = Vec::new();
    for capability in manifest["capabilities"]
        .as_array()
        .ok_or("the twin must declare its capabilities")?
    {
        declared.push(capability.as_str().unwrap_or_default().to_string());
    }
    for tool in manifest["tools"]
        .as_array()
        .ok_or("the twin must declare its tools")?
    {
        declared.push(tool["name"].as_str().unwrap_or_default().to_string());
    }
    declared.sort();
    let mut swept: Vec<String> = DECLARED.iter().map(|name| (*name).to_string()).collect();
    swept.sort();
    assert_eq!(
        swept, declared,
        "the sweep walks the two handlers and the five tools the twin declares"
    );
    assert_argvs(
        herdr.log(),
        &[
            &[
                "tab",
                "create",
                "--workspace",
                WORKSPACE,
                "--label",
                "sweep",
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
                "sweep-developer",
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
                "sweep-researcher",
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
                "sweep-reviewer",
            ],
            &["pane", "layout", "--pane", "pane-root"],
            &[
                "pane",
                "split",
                "pane-2",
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
                "pane-3",
                "^agent",
                "a2a",
                "--agent",
                "developer",
                "--name",
                "sweep-developer-2",
            ],
            &["pane", "layout", "--pane", "pane-root"],
            &["pane", "layout", "--pane", "pane-root"],
            &["pane", "close", "pane-3"],
            &["pane", "layout", "--pane", "pane-root"],
            &["tab", "close", "tab-1"],
        ],
    )?;
    Ok(())
}

// endregion: --- Tests
