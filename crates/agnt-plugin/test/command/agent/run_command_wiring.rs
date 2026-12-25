//! Wiring tests for the doubled `agent run_command` call path.
//!
//! `Agent::run_inner` is driven through [`MockRunEngine`]: no `EngineInterface`
//! value exists anywhere in this file, so the load → turn → shutdown sequence is
//! pinned by the seam alone.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use super::Agent;
use super::run_command::RunEngine;
use agnt_runtime::config::StoreType;
use agnt_runtime::tools::closure::{ClosureEvaluator, ClosureParameter, NoopEvaluator};
use agnt_runtime::utils::paths::APP_DIR_NAME;
use agnt_testkit::MockServer;
use nu_plugin::EvaluatedCall;
use nu_protocol::{LabeledError, Span, Spanned, Value, engine::Closure};
use tempfile::TempDir;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- MockRunEngine

/// The seam's test engine: the fixture directory as the cwd, no tool closures,
/// and an evaluator that evaluates nothing.
struct MockRunEngine {
    dir: PathBuf,
}

impl RunEngine for MockRunEngine {
    fn get_current_dir(&self) -> std::result::Result<String, LabeledError> {
        Ok(self.dir.to_string_lossy().into_owned())
    }

    fn resolve_closure_params(&self, _closure: &Spanned<Closure>) -> Vec<ClosureParameter> {
        Vec::new()
    }

    fn closure_evaluator(
        &self,
        _tools: Vec<(
            String,
            crate::command::agent::closure_support::ResolvedClosure,
        )>,
    ) -> Arc<dyn ClosureEvaluator> {
        Arc::new(NoopEvaluator)
    }
}

// endregion: --- MockRunEngine

// region:    --- Tests

/// WHEN the doubled call path completes a turn under a discovered plugin with
/// an `on_agent_stopped` handler, THEN the handler's journal SHALL exist on disk
/// when the call returns.
#[tokio::test(flavor = "multi_thread")]
#[serial_test::serial]
async fn test_run_inner_stop_handler_journal_lands_when_the_turn_succeeds() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new().await?;
    let journal = fixture.config_dir.join("plugin-agent-stop.txt");
    let module = fixture.config_dir.join("plugins/journaler");
    std::fs::create_dir_all(&module)?;
    std::fs::write(module.join("mod.nu"), journaler_script(&journal))?;
    std::fs::write(module.join("init.lua"), journaler_script_lua(&journal))?;
    fixture.write_config(fixture.llm.uri().as_str())?;
    agnt_testkit::mount_text_response(&fixture.llm, "plugin ok", None).await;
    let engine = MockRunEngine {
        dir: fixture.temp_path(),
    };
    let call = make_call();
    let input = Value::string("hello", Span::test_data());

    // -- Exec
    let result = Agent
        .run_inner(
            StoreType::Memory,
            tokio::runtime::Handle::current(),
            &engine,
            &call,
            &input,
        )
        .await;

    // -- Check
    result.map_err(|e| format!("the turn must complete: {e}"))?;
    let body = std::fs::read_to_string(&journal).map_err(|e| {
        format!("the stop handler's write must be on disk when run_inner returns: {e}")
    })?;
    assert_eq!(
        body.trim(),
        "stopped",
        "the stop handler must have run before the call returned"
    );
    Ok(())
}

/// WHEN the provider request fails against a closed port, THEN the doubled call
/// path SHALL return an error and the stop handler's journal SHALL still exist on
/// disk when the call returns.
#[tokio::test(flavor = "multi_thread")]
#[serial_test::serial]
async fn test_run_inner_stop_handler_journal_lands_when_the_turn_fails() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new().await?;
    let journal = fixture.config_dir.join("plugin-agent-stop.txt");
    let module = fixture.config_dir.join("plugins/journaler");
    std::fs::create_dir_all(&module)?;
    std::fs::write(module.join("mod.nu"), journaler_script(&journal))?;
    std::fs::write(module.join("init.lua"), journaler_script_lua(&journal))?;
    // A closed port: no listener answers, so the provider request fails.
    fixture.write_config("http://127.0.0.1:1")?;
    let engine = MockRunEngine {
        dir: fixture.temp_path(),
    };
    let call = make_call();
    let input = Value::string("hello", Span::test_data());

    // -- Exec
    let result = Agent
        .run_inner(
            StoreType::Memory,
            tokio::runtime::Handle::current(),
            &engine,
            &call,
            &input,
        )
        .await;

    // -- Check
    assert!(
        result.is_err(),
        "a request to a closed port must fail the turn"
    );
    let body = std::fs::read_to_string(&journal).map_err(|e| {
        format!("the stop handler's write must be on disk when run_inner returns: {e}")
    })?;
    assert_eq!(
        body.trim(),
        "stopped",
        "a failed turn must not skip the stop handler"
    );
    Ok(())
}

/// WHEN the input cannot be extracted, THEN the doubled call path SHALL return
/// the input error and both agent journals SHALL exist on disk when the call
/// returns: an invocation that announced its start must announce its end.
#[tokio::test(flavor = "multi_thread")]
#[serial_test::serial]
async fn test_run_inner_agent_journals_land_when_the_input_extraction_fails() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new().await?;
    let started = fixture.config_dir.join("plugin-agent-start.txt");
    let stopped = fixture.config_dir.join("plugin-agent-stop.txt");
    let module = fixture.config_dir.join("plugins/journaler");
    std::fs::create_dir_all(&module)?;
    std::fs::write(module.join("mod.nu"), agent_pair_script(&started, &stopped))?;
    std::fs::write(
        module.join("init.lua"),
        agent_pair_script_lua(&started, &stopped),
    )?;
    fixture.write_config(fixture.llm.uri().as_str())?;
    let engine = MockRunEngine {
        dir: fixture.temp_path(),
    };
    let call = make_call();
    // An int is neither a prompt string nor a record, so extraction fails.
    let input = Value::int(42, Span::test_data());

    // -- Exec
    let result = Agent
        .run_inner(
            StoreType::Memory,
            tokio::runtime::Handle::current(),
            &engine,
            &call,
            &input,
        )
        .await;

    // -- Check
    let error = result
        .err()
        .ok_or("a non-string, non-record input must fail extraction")?;
    assert!(
        error.to_string().contains("Invalid input type"),
        "the call must return the extraction error, got: {error}"
    );
    let started_body = std::fs::read_to_string(&started).map_err(|e| {
        format!("the start handler's write must be on disk when run_inner returns: {e}")
    })?;
    assert_eq!(
        started_body.trim(),
        "started",
        "the malformed invocation must announce its start"
    );
    let stopped_body = std::fs::read_to_string(&stopped).map_err(|e| {
        format!("the stop handler's write must be on disk when run_inner returns: {e}")
    })?;
    assert_eq!(
        stopped_body.trim(),
        "stopped",
        "an extraction failure must not skip the stop handler"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// A throwaway `NU_AGENT_*` tree plus a mock LLM server.
struct Fixture {
    /// Restores the process environment when the value drops.
    _restore: EnvRestore,
    /// Removes the temp directory when the value drops.
    _temp: TempDir,
    config_dir: PathBuf,
    llm: MockServer,
}

impl Fixture {
    /// Create the tree, point the process environment at it, and start the mock
    /// LLM server.
    async fn new() -> Result<Self> {
        // The plugin binary installs the aws-lc-rs provider before any client is
        // built. The test harness must do the same. A second install is a no-op.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

        let temp = tempfile::tempdir()?;
        let config_home = temp.path().join("config");
        let cache_home = temp.path().join("cache");
        let data_home = temp.path().join("data");
        let state_home = temp.path().join("state");
        let config_dir = config_home.join(APP_DIR_NAME);
        for dir in [&config_dir, &cache_home, &data_home, &state_home] {
            std::fs::create_dir_all(dir)?;
        }
        let restore = EnvRestore::apply(&[
            ("NU_AGENT_CONFIG_HOME", config_home),
            ("NU_AGENT_CACHE_HOME", cache_home),
            ("NU_AGENT_DATA_HOME", data_home),
            ("NU_AGENT_STATE_HOME", state_home),
        ]);

        let llm = agnt_testkit::start_server().await;

        Ok(Self {
            _restore: restore,
            _temp: temp,
            config_dir,
            llm,
        })
    }

    /// The fixture directory, which is also the run's cwd.
    fn temp_path(&self) -> PathBuf {
        self._temp.path().to_path_buf()
    }

    /// Write a `config.toml` whose `default` role reaches the provider at
    /// `base_url`, with every tool auto-approved. The journaler plugin sits in the
    /// default plugin directory, so no `[plugins]` key is needed.
    fn write_config(&self, base_url: &str) -> Result<()> {
        std::fs::write(
            self.config_dir.join("config.toml"),
            format!(
                "[models.default]\nmodel = \"ollama/llama3\"\n\n[providers.ollama]\nbase_url = \"{base_url}\"\n\n[permissions]\n\"*\" = \"allow\"\n"
            ),
        )?;
        Ok(())
    }
}

/// The plugin script: a stop handler that records that it ran. The journal path
/// is absolute, so the handler writes it whatever the session's cwd is.
fn journaler_script(journal: &std::path::Path) -> String {
    format!(
        r#"
def plugin_manifest [] {{
    {{
        name: "journaler"
        version: "0.1.0"
        capabilities: ["on_agent_stopped"]
        tools: []
    }}
}}

def on_agent_stopped [context] {{
    "stopped" | save --force '{}'
}}
"#,
        journal.display()
    )
}

/// The journaler script's Lua twin: the same manifest and the same stop
/// handler, journalling through `io` into the absolute path the handler was
/// written with. The Nushell twin above is the script a `plugin-nu` build
/// loads; this one is the script a `plugin-lua` build loads, and the other is
/// inert.
fn journaler_script_lua(journal: &std::path::Path) -> String {
    format!(
        r#"
plugin_manifest({{
    name = "journaler",
    version = "0.1.0",
    capabilities = {{ "on_agent_stopped" }},
    tools = {{}},
}})

function on_agent_stopped(context)
    local file = assert(io.open('{}', "w"), "the stop journal must open")
    file:write("stopped")
    file:close()
end
"#,
        journal.display()
    )
}

/// The plugin script for the extract-failure test: both agent handlers declared,
/// each writing its own absolute journal path.
fn agent_pair_script(started: &std::path::Path, stopped: &std::path::Path) -> String {
    format!(
        r#"
def plugin_manifest [] {{
    {{
        name: "journaler"
        version: "0.1.0"
        capabilities: ["on_agent_started" "on_agent_stopped"]
        tools: []
    }}
}}

def on_agent_started [context] {{
    "started" | save --force '{}'
}}

def on_agent_stopped [context] {{
    "stopped" | save --force '{}'
}}
"#,
        started.display(),
        stopped.display()
    )
}

/// The agent-pair script's Lua twin: the same manifest and the same two agent
/// handlers, each writing its own absolute journal path through `io`.
fn agent_pair_script_lua(started: &std::path::Path, stopped: &std::path::Path) -> String {
    format!(
        r#"
plugin_manifest({{
    name = "journaler",
    version = "0.1.0",
    capabilities = {{ "on_agent_started", "on_agent_stopped" }},
    tools = {{}},
}})

function on_agent_started(context)
    local file = assert(io.open('{}', "w"), "the start journal must open")
    file:write("started")
    file:close()
end

function on_agent_stopped(context)
    local file = assert(io.open('{}', "w"), "the stop journal must open")
    file:write("stopped")
    file:close()
end
"#,
        started.display(),
        stopped.display()
    )
}

/// Build a call with no flags and no positional arguments.
fn make_call() -> EvaluatedCall {
    EvaluatedCall {
        head: Span::test_data(),
        positional: vec![],
        named: vec![],
    }
}

/// Restores the process environment when dropped.
struct EnvRestore {
    saved: Vec<(&'static str, Option<OsString>)>,
}

impl EnvRestore {
    /// Save the current value of every key, then set each to its new value.
    fn apply(vars: &[(&'static str, PathBuf)]) -> Self {
        let mut saved = Vec::with_capacity(vars.len());
        for (key, value) in vars {
            saved.push((*key, std::env::var_os(key)));
            // SAFETY: every test that mutates the environment is `#[serial]`,
            // so no other test reads it while these are set.
            unsafe { std::env::set_var(key, value) };
        }
        Self { saved }
    }
}

impl Drop for EnvRestore {
    fn drop(&mut self) {
        for (key, value) in self.saved.drain(..) {
            match value {
                // SAFETY: see `EnvRestore::apply`.
                Some(value) => unsafe { std::env::set_var(key, value) },
                // SAFETY: see `EnvRestore::apply`.
                None => unsafe { std::env::remove_var(key) },
            }
        }
    }
}

// endregion: --- Test Support
