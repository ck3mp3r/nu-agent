//! The `[plugins]` surface of `run_agent`: a plugin's declared tool reaches the
//! catalog the turn dispatches on, and the plugin's `on_agent_stopped` handler has
//! run when the session ends.

use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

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
        capabilities: ["tool" "on_agent_stopped"]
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
    env.write_config(&format!(
        "[models.default]\nmodel = \"ollama/llama3\"\n\n[providers.ollama]\nbase_url = \"{}\"\n\n[permissions]\n\"*\" = \"allow\"\n",
        env.llm().uri()
    ))?;
    agnt_testkit::mount_text_response(env.llm(), "plugin ok", None).await;
    let cli = support::parse_cli(&["hello"])?;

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

// endregion: --- Tests
