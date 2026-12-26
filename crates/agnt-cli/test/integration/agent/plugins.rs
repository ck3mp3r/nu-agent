//! The `[plugins]` surface of `run_agent`: a plugin's declared tool reaches the
//! catalog the turn dispatches on, and the plugin's `on_agent_stopped` handler has
//! run when the session ends.

use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

/// Wait until `journal` carries a line equal to `marker`.
///
/// The beats append one line each to one file, so a line's arrival is the beat's
/// own signal: the wait has no deadline and cannot lose a race, it only reads
/// the file until the beat that writes it has run.
async fn wait_for_journal_line(journal: &std::path::Path, marker: &str) {
    loop {
        let seen = std::fs::read_to_string(journal)
            .map(|text| text.lines().any(|line| line.trim() == marker))
            .unwrap_or(false);
        if seen {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

/// The plugin script: one declared tool, and a stop handler that records that it
/// ran. The journal path is absolute, so the handler writes it whatever the
/// session's working directory is.
fn plugin_script(journal: &std::path::Path) -> String {
    format!(
        r#"
def plugin_manifest [] {{
    {{
        name: "journaler"
        version: "0.1.0"
        capabilities: ["on_agent_stopped"]
        tools: [
            {{
                name: "plugin-scribble"
                description: "Write the plugin's own line."
                parameters: {{ type: "object" properties: {{}} }}
            }}
        ]
    }}
}}

def plugin-scribble [] {{
    "scribbled"
}}

def on_agent_stopped [context] {{
    "stopped" | save --force '{}'
}}
"#,
        journal.display()
    )
}

/// The plugin script's Lua twin: the same manifest and the same stop handler,
/// journalling through the host's `exec` bridge into the absolute path the
/// handler was written with. The Nushell script above is the one a `plugin-nu`
/// build loads; this one is the script a `plugin-lua` build loads, and the other
/// is inert.
fn plugin_script_lua(journal: &std::path::Path) -> String {
    format!(
        r#"
plugin_manifest({{
    name = "journaler",
    version = "0.1.0",
    capabilities = {{ "on_agent_stopped" }},
    tools = {{
        {{
            name = "plugin-scribble",
            description = "Write the plugin's own line.",
            parameters = {{ type = "object", properties = {{}} }},
        }},
    }},
}})

_G["plugin-scribble"] = function()
    return "scribbled"
end

function on_agent_stopped(context)
    exec("sh", {{ "-c", "echo stopped > \"{}\"" }})
end
"#,
        journal.display()
    )
}

/// The plugin script that records the exit order: each exit beat appends one
/// line to one journal, so the file's line order is the order the beats landed.
/// The turn-class beat and the agent-class release are the two handlers this
/// pins.
///
/// The turn-start beat holds the session observer on `gate` — a file the test
/// writes once the turn has reached the model — so the observer is busy while
/// the turn is in flight without a clock deciding when it may return.
fn ordering_script(journal: &std::path::Path, gate: &std::path::Path) -> String {
    format!(
        r#"
def plugin_manifest [] {{
    {{
        name: "ordering"
        version: "0.1.0"
        capabilities: ["on_turn_started" "on_turn_completed" "on_agent_stopped"]
        tools: [
            {{
                name: "plugin-mark"
                description: "Write the plugin's own line."
                parameters: {{ type: "object" properties: {{}} }}
            }}
        ]
    }}
}}

def plugin-mark [] {{
    "marked"
}}

def on_turn_started [context] {{
    $"started(char nl)" | save --append --force '{}'
    while not ('{}' | path exists) {{ sleep 20ms }}
}}

def on_turn_completed [context] {{
    $"completed(char nl)" | save --append --force '{}'
}}

def on_agent_stopped [context] {{
    $"stopped(char nl)" | save --append --force '{}'
}}
"#,
        journal.display(),
        gate.display(),
        journal.display(),
        journal.display()
    )
}

/// The ordering script's Lua twin: the same manifest, the same three handlers
/// and the same one-line-per-beat journal through the host's `exec` bridge.
///
/// The turn-start beat's `gate` wait of the Nushell script is a shell loop here:
/// the Lua state reaches the host only through the bridges, so the file test the
/// twin does with `path exists` is the `test -e` of the `sh` it runs.
fn ordering_script_lua(journal: &std::path::Path, gate: &std::path::Path) -> String {
    format!(
        r#"
plugin_manifest({{
    name = "ordering",
    version = "0.1.0",
    capabilities = {{ "on_turn_started", "on_turn_completed", "on_agent_stopped" }},
    tools = {{
        {{
            name = "plugin-mark",
            description = "Write the plugin's own line.",
            parameters = {{ type = "object", properties = {{}} }},
        }},
    }},
}})

_G["plugin-mark"] = function()
    return "marked"
end

function on_turn_started(context)
    exec("sh", {{ "-c", "echo started >> \"{}\"" }})
    exec("sh", {{ "-c", "while [ ! -e '{}' ]; do sleep 0.02; done" }})
end

function on_turn_completed(context)
    exec("sh", {{ "-c", "echo completed >> \"{}\"" }})
end

function on_agent_stopped(context)
    exec("sh", {{ "-c", "echo stopped >> \"{}\"" }})
end
"#,
        journal.display(),
        gate.display(),
        journal.display(),
        journal.display()
    )
}

// endregion: --- Test Support

// region:    --- Tests

/// WHEN a config.toml declares a `[plugins]` directory, THE turn SHALL dispatch on
/// a catalog that carries that directory's tool, and WHEN the session ends, THE
/// plugin's `on_agent_stopped` handler SHALL have written its journal.
#[tokio::test]
#[serial_test::serial]
async fn test_integration_agent_plugin_tool_reaches_the_catalog_and_stops_at_end() -> Result<()> {
    // -- Setup & Fixtures
    let env = support::TestEnv::new().await?;
    let config_path = env.config_path();
    let config_dir = config_path
        .parent()
        .ok_or("the resolved config path must name a directory")?;
    let journal = config_dir.join("plugin-agent-stop.txt");
    let module = config_dir.join("plugins/journaler");
    std::fs::create_dir_all(&module)?;
    std::fs::write(module.join("mod.nu"), plugin_script(&journal))?;
    std::fs::write(module.join("init.lua"), plugin_script_lua(&journal))?;
    env.write_config(&format!(
        "[models.default]\nmodel = \"ollama/llama3\"\n\n[providers.ollama]\nbase_url = \"{}\"\n\n[permissions]\n\"*\" = \"allow\"\n",
        env.llm().uri()
    ))?;
    agnt_testkit::mount_text_response(env.llm(), "plugin ok", None).await;
    let cli = support::parse_cli(&["--mode", "tty", "hello"])?;

    // -- Exec
    dispatch::run_agent(&cli.args, cli.prompt.clone(), &cli.ui)
        .await
        .map_err(|e| format!("the plugin session must complete: {e}"))?;

    // -- Check
    let bodies = agnt_testkit::received_request_bodies(env.llm()).await;
    let body = bodies
        .first()
        .ok_or("the turn must issue one completion request")?;
    assert!(
        body.contains("plugin-scribble"),
        "the catalog the turn dispatched on must carry the plugin's tool; got: {body}"
    );
    let journal = std::fs::read_to_string(&journal).map_err(|e| {
        format!("the plugin's on_agent_stopped handler must have run at session end: {e}")
    })?;
    assert_eq!(
        journal.trim(),
        "stopped",
        "the stop handler's write must be on disk when run_agent returns"
    );
    Ok(())
}

/// WHEN a plugin declares a session-class beat and an agent-class release, THEN the
/// `completed` line SHALL already be on disk when THE `run_agent` call returns and
/// the `stopped` line SHALL follow it: the exit drains the session observer before
/// it publishes the agent stop.
///
/// The observer is held on the turn-start gate while the turn reaches the model
/// and released once the model has answered, so the session beats are still to
/// come when the turn runs and no wall clock bounds the handler: the beat order
/// is the exit's to keep, not the runner's to outrun.
#[tokio::test]
#[serial_test::serial]
async fn test_integration_agent_plugin_session_beat_lands_before_the_stop() -> Result<()> {
    // -- Setup & Fixtures
    let env = support::TestEnv::new().await?;
    let config_path = env.config_path();
    let config_dir = config_path
        .parent()
        .ok_or("the resolved config path must name a directory")?;
    let journal = config_dir.join("plugin-exit-order.txt");
    let gate = config_dir.join("turn-gate");
    let module = config_dir.join("plugins/ordering");
    std::fs::create_dir_all(&module)?;
    std::fs::write(module.join("mod.nu"), ordering_script(&journal, &gate))?;
    std::fs::write(
        module.join("init.lua"),
        ordering_script_lua(&journal, &gate),
    )?;
    env.write_config(&format!(
        "[models.default]\nmodel = \"ollama/llama3\"\n\n[providers.ollama]\nbase_url = \"{}\"\n\n[permissions]\n\"*\" = \"allow\"\n",
        env.llm().uri()
    ))?;
    agnt_testkit::mount_text_response(env.llm(), "ordering ok", None).await;
    let cli = support::parse_cli(&["--mode", "tty", "hello"])?;

    // -- Exec
    let release = async {
        wait_for_journal_line(&journal, "started").await;
        while agnt_testkit::received_request_count(env.llm()).await == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        std::fs::write(&gate, "go")?;
        Ok::<(), Box<dyn std::error::Error>>(())
    };
    let (ran, released) = tokio::join!(
        dispatch::run_agent(&cli.args, cli.prompt.clone(), &cli.ui),
        release
    );
    ran.map_err(|e| format!("the plugin session must complete: {e}"))?;
    released?;

    // -- Check
    let recorded = std::fs::read_to_string(&journal)
        .map_err(|e| format!("both exit handlers must have written their line: {e}"))?;
    let lines: Vec<&str> = recorded
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert_eq!(
        lines,
        vec!["started", "completed", "stopped"],
        "the session-class beat must land before the agent stop publishes; got: {recorded:?}"
    );
    Ok(())
}

// endregion: --- Tests
