//! The Lua twin of `plugins/teams`: the manifest the Nushell plugin declares, the
//! exec-shaped pane state its handlers keep, and the plugin directory discovery
//! finds.

use serde_json::json;

use crate::plugin::declaration::{DeclarationSource, PluginDeclaration};
use crate::plugin::discovery::discover_plugins;
use crate::plugin::engine::EvalClass;

use super::support::{Result, engine};

#[cfg(unix)]
use fixtures::EnvGuard;
use fixtures::{
    cache_file, context_record, lua_script, nushell_manifest, plugins_dir, read_state, teams_engine,
};

// region:    --- Modules

#[path = "teams/fixtures.rs"]
mod fixtures;

#[path = "teams/flows.rs"]
mod flows;

#[path = "teams/herdr.rs"]
mod herdr;

#[path = "teams/naming.rs"]
mod naming;

#[path = "teams/parity.rs"]
mod parity;

#[path = "teams/readiness.rs"]
mod readiness;

#[path = "teams/rex.rs"]
mod rex;

#[path = "teams/status.rs"]
mod status;

#[path = "teams/wiring.rs"]
mod wiring;

// endregion: --- Modules

// region:    --- Constants

/// Every function the skeleton binds beyond the host's `plugin_manifest`, in
/// name order: the five tools and the two handlers the manifest declares.
const COMMANDS: [&str; 8] = [
    "on_agent_started",
    "on_agent_switched",
    "plugin_manifest",
    "team_add_member",
    "team_dismiss",
    "team_remove_member",
    "team_spawn",
    "team_status",
];

/// The five tools the manifest declares, in manifest order.
const TOOLS: [&str; 5] = [
    "team_spawn",
    "team_add_member",
    "team_remove_member",
    "team_dismiss",
    "team_status",
];

// endregion: --- Constants

// region:    --- Tests

/// WHEN the Lua backend declares the plugin's `init.lua`, THEN THE declared
/// manifest SHALL equal the one the Nushell twin declares, field by field, and
/// the script SHALL bind only `plugin_manifest`, the five tools and the two
/// handlers.
#[cfg(unix)]
#[test]
#[serial_test::serial]
fn test_plugin_lua_teams_manifest_matches_the_nushell_plugin() -> Result<()> {
    // -- Setup & Fixtures
    let _socket = EnvGuard::set("HERDR_SOCKET_PATH", "/tmp/herdr-state.sock");
    let _session = EnvGuard::set("HERDR_SESSION", "session-0");
    let _pane = EnvGuard::set("HERDR_PANE_ID", "pane-0");
    let _workspace = EnvGuard::set("HERDR_WORKSPACE_ID", "ws-1");
    let engine = engine(std::env::temp_dir().as_path())?;
    let expected = nushell_manifest()?;

    // -- Exec
    let declarations = engine.declare(&lua_script())?;
    let declaration = PluginDeclaration::load(&engine, &lua_script())?;

    // -- Check
    assert_eq!(
        declarations.manifest, expected,
        "the declared manifest must equal the one the Nushell twin declares, field by field"
    );
    let mut commands = declarations.commands.clone();
    commands.sort();
    assert_eq!(
        commands, COMMANDS,
        "the script must bind only plugin_manifest, the five tools and the two handlers"
    );
    let checked = declaration.manifest();
    assert_eq!(checked.name, "teams");
    assert_eq!(checked.version, "0.1.0");
    assert_eq!(
        checked
            .tools
            .iter()
            .map(|tool| tool.name.as_str())
            .collect::<Vec<_>>(),
        TOOLS,
        "the checked manifest must carry the five declared tools in order"
    );
    let command = checked
        .commands
        .first()
        .ok_or("the manifest must declare the `/team` command")?;
    assert_eq!(command.name, "team");
    assert_eq!(
        command.tools, TOOLS,
        "the command must name its five tools in order"
    );
    Ok(())
}

/// WHEN the host discovers the shipped plugin directory on a plugin-lua build,
/// THEN the teams directory SHALL be one of the plugins it finds: discovery
/// reads the backend's own entry script, `init.lua` at the plugin's root.
#[test]
fn test_plugin_lua_teams_is_one_of_the_discovered_plugins() -> Result<()> {
    // -- Setup & Fixtures
    let shipped = plugins_dir();

    // -- Exec
    let discovered = discover_plugins(&shipped);

    // -- Check
    assert!(
        discovered
            .iter()
            .filter_map(|path| path.file_name())
            .any(|name| name == "teams"),
        "the teams directory must be one of the discovered plugins, got {discovered:?}"
    );
    Ok(())
}

/// WHEN a handler runs on a pane that has written no state file, THEN THE state
/// read SHALL answer the empty record with agent, model and team as JSON null,
/// and the write SHALL create the pane's state file with that record and leave
/// no temporary file behind.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_state_read_answers_the_empty_record() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _root = EnvGuard::set("NU_AGENT_CACHE_HOME", &cache);
    let _socket = EnvGuard::set("HERDR_SOCKET_PATH", "/tmp/herdr-state.sock");
    let _session = EnvGuard::set("HERDR_SESSION", "session-1");
    let _pane = EnvGuard::set("HERDR_PANE_ID", "pane-7");
    let _workspace = EnvGuard::set("HERDR_WORKSPACE_ID", "ws-1");
    let engine = teams_engine(temp.path())?;

    // -- Exec
    engine
        .eval_command(
            "on_agent_started",
            json!({ "context": context_record(None, None) }),
            EvalClass::Lifecycle,
        )
        .await?;

    // -- Check
    let file = cache_file(&cache, "session-1", "pane-7");
    assert_eq!(
        read_state(&file)?,
        json!({ "agent": null, "model": null, "team": null }),
        "a pane with no state must read the empty record, all three keys null"
    );
    let dir = cache.join("nu-agent").join("teams");
    let mut names: Vec<String> = std::fs::read_dir(&dir)?
        .filter_map(core::result::Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["session-1:pane-7.json"],
        "the write must leave the pane's file and no `.tmp` behind"
    );
    Ok(())
}

/// WHEN a handler records a persona whose model is the null sentinel, THEN THE
/// state SHALL carry the agent the context carried and a null model; and WHEN
/// `agent_switched` fires, THEN it SHALL overwrite agent and model and keep the
/// team.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_record_persona_keeps_the_team_and_switched_overwrites() -> Result<()>
{
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _root = EnvGuard::set("NU_AGENT_CACHE_HOME", &cache);
    let _socket = EnvGuard::set("HERDR_SOCKET_PATH", "/tmp/herdr-state.sock");
    let _session = EnvGuard::set("HERDR_SESSION", "session-2");
    let _pane = EnvGuard::set("HERDR_PANE_ID", "pane-3");
    let _workspace = EnvGuard::set("HERDR_WORKSPACE_ID", "ws-1");
    let file = cache_file(&cache, "session-2", "pane-3");
    std::fs::create_dir_all(file.parent().ok_or("the state file has a directory")?)?;
    let team = json!({
        "name": "alpha",
        "index": 2,
        "members": [{ "key": "dev-1", "persona": "developer" }],
    });
    std::fs::write(
        &file,
        json!({ "agent": "planner", "model": "old-model", "team": team }).to_string(),
    )?;
    let engine = teams_engine(temp.path())?;

    // -- Exec
    engine
        .eval_command(
            "on_agent_started",
            json!({ "context": context_record(Some("maker"), None) }),
            EvalClass::Lifecycle,
        )
        .await?;
    let started = read_state(&file)?;
    engine
        .eval_command(
            "on_agent_switched",
            json!({ "context": context_record(Some("coder"), Some("gpt-5")) }),
            EvalClass::Lifecycle,
        )
        .await?;
    let switched = read_state(&file)?;

    // -- Check
    assert_eq!(
        started["agent"],
        json!("maker"),
        "the agent the context carried must be written"
    );
    assert_eq!(
        started["model"],
        json!(null),
        "a null-sentinel model must write model null"
    );
    assert_eq!(
        started["team"], team,
        "recording the persona must keep the team"
    );
    assert_eq!(switched["agent"], json!("coder"));
    assert_eq!(switched["model"], json!("gpt-5"));
    assert_eq!(
        switched["team"], team,
        "agent_switched must overwrite the persona and keep the team"
    );
    Ok(())
}

/// WHEN the cache root changes after the first state use, THEN THE engine SHALL
/// keep the state path it resolved first: the answer is cached for the session.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_state_path_is_cached_after_the_first_use() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let first = temp.path().join("first-cache");
    let second = temp.path().join("second-cache");
    let root = EnvGuard::set("NU_AGENT_CACHE_HOME", &first);
    let _socket = EnvGuard::set("HERDR_SOCKET_PATH", "/tmp/herdr-state.sock");
    let _session = EnvGuard::set("HERDR_SESSION", "session-4");
    let _pane = EnvGuard::set("HERDR_PANE_ID", "pane-5");
    let _workspace = EnvGuard::set("HERDR_WORKSPACE_ID", "ws-1");
    let engine = teams_engine(temp.path())?;

    // -- Exec
    engine
        .eval_command(
            "on_agent_started",
            json!({ "context": context_record(Some("maker"), Some("gpt-5")) }),
            EvalClass::Lifecycle,
        )
        .await?;
    drop(root);
    let _second = EnvGuard::set("NU_AGENT_CACHE_HOME", &second);
    engine
        .eval_command(
            "on_agent_switched",
            json!({ "context": context_record(Some("coder"), Some("gpt-5")) }),
            EvalClass::Lifecycle,
        )
        .await?;

    // -- Check
    let first_file = cache_file(&first, "session-4", "pane-5");
    assert_eq!(
        read_state(&first_file)?["agent"],
        json!("coder"),
        "the second call must land in the path resolved at the first use"
    );
    assert!(
        !second.exists(),
        "the cached path must ignore a later cache root: {}",
        second.display()
    );
    Ok(())
}

/// WHEN the plugin's scripts are read, THEN none SHALL call a face the sandbox
/// refuses: no `io` face, no file loader and no refused `os` call.
#[test]
fn test_plugin_lua_teams_scripts_call_no_refused_face() -> Result<()> {
    // -- Setup & Fixtures
    let scripts = [
        lua_script(),
        lua_script().with_file_name("flows.lua"),
        lua_script().with_file_name("herdr.lua"),
        lua_script().with_file_name("json.lua"),
        lua_script().with_file_name("muxer.lua"),
        lua_script().with_file_name("readiness.lua"),
        lua_script().with_file_name("rex.lua"),
        lua_script().with_file_name("state.lua"),
        lua_script().with_file_name("team.lua"),
    ];
    let refused = [
        "io.",
        "dofile",
        "loadfile",
        "getenv",
        "os.chdir",
        "os.execute",
        "os.remove",
        "os.rename",
        "os.setlocale",
        "os.tmpname",
    ];

    // -- Exec & Check
    for path in scripts {
        let text = std::fs::read_to_string(&path)?;
        for line in text.lines() {
            let line = line.trim_start();
            if line.starts_with("--") {
                continue;
            }
            for face in refused {
                assert!(
                    !line.contains(face),
                    "{} must not call the refused `{face}`: {line:?}",
                    path.display()
                );
            }
        }
    }
    Ok(())
}

// endregion: --- Tests
