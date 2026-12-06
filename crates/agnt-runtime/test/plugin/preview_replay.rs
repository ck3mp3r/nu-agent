//! The replay boundary's card content: the render re-run over the arguments the
//! store kept.
//!
//! The store persists the permission facts and no content, so a replay derives
//! the card again at one boundary. `PluginPreviews::replay_content` is that
//! step: a `nu` command is pure data, a resident plugin tool re-runs its own
//! `preview` command, and a tool this session cannot render answers nothing.

use std::path::{Path, PathBuf};

use super::Result;
use crate::agent_context::AgentContext;
use crate::bus::Bus;
use crate::config::{PluginConfig, PluginsConfig};
use crate::plugin::PluginHost;
use crate::plugin::PluginPreviews;
use crate::types::ToolServer;

// -- Test Support

/// The mermaid fixture's plugin directory: the resident tool the replay renders.
fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("test/plugin/fixtures/plugins/mermaid")
}

/// A host that has loaded the mermaid fixture, over `workdir`.
async fn loaded_host(workdir: &Path) -> Result<PluginHost> {
    let mut host = PluginHost::new(
        workdir.to_path_buf(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    );
    host.load(&fixture(), AgentContext::default()).await;
    Ok(host)
}

/// The arguments the mermaid tool takes, as the store keeps them.
const DIAGRAM_ARGUMENTS: &str = r#"{"content":"graph TD; a-->b","path":"diagram.md"}"#;

/// A plugin whose `explode` tool declares a preview command that always fails.
const FAILING_PREVIEW: &str = r#"
def plugin_manifest [] {
    {
        name: "boom"
        version: "0.1.0"
        capabilities: []
        tools: [
            {
                name: "explode"
                description: "Explode a diagram."
                preview: "explode_preview"
                parameters: { type: "object" }
            }
        ]
    }
}

def explode [] { 'boom' }

def explode_preview [] { error make { msg: "the preview broke" } }
"#;

/// A plugin whose `explode` tool declares a preview command that outlives the
/// handler deadline.
const SLOW_PREVIEW: &str = r#"
def plugin_manifest [] {
    {
        name: "boom"
        version: "0.1.0"
        capabilities: []
        tools: [
            {
                name: "explode"
                description: "Explode a diagram."
                preview: "explode_preview"
                parameters: { type: "object" }
            }
        ]
    }
}

def explode [] { 'boom' }

def explode_preview [] { sleep 300ms; 'late' }
"#;

/// A plugin directory under `workdir` holding `script`, and the directory the
/// host scans.
fn written_plugin(workdir: &Path, script: &str) -> Result<PathBuf> {
    let plugins = workdir.join("plugins");
    let plugin = plugins.join("boom");
    std::fs::create_dir_all(&plugin)?;
    std::fs::write(plugin.join("mod.nu"), script)?;
    Ok(plugins)
}

/// A host over `workdir` that has loaded `plugins`, bounded by a 30 ms handler
/// deadline: a preview that outlives it answers no card, and the replay never
/// waits the built-in default.
async fn loaded_host_with_a_deadline(workdir: &Path, plugins: &Path) -> Result<PluginHost> {
    let mut host = PluginHost::new(
        workdir.to_path_buf(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig {
            plugins: PluginsConfig {
                exec_timeout: Some(30),
                ..PluginsConfig::default()
            },
            ..PluginConfig::default()
        },
    );
    host.load(plugins, AgentContext::default()).await;
    Ok(host)
}

/// WHEN a replayed call's tool is resident, THE replay content SHALL be the
/// render re-run over the stored arguments, the same on every run.
#[tokio::test]
async fn test_plugin_preview_replay_renders_a_resident_tools_card() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let host = loaded_host(temp.path()).await?;
    let previews = host.previews();

    // -- Exec
    let first = previews
        .replay_content("write_diagram", DIAGRAM_ARGUMENTS)
        .await;
    let second = previews
        .replay_content("write_diagram", DIAGRAM_ARGUMENTS)
        .await;

    // -- Check: the render ran over the stored arguments, and a second run
    // answers the same text.
    let first = first.ok_or("the resident tool must answer its card")?;
    assert!(
        first.contains("a --> b"),
        "the card is the render of the stored arguments: {first:?}"
    );
    assert_eq!(
        second.as_deref(),
        Some(first.as_str()),
        "a replay is stable: the same text twice"
    );
    Ok(())
}

/// WHEN a replayed call is `nu`, THE replay content SHALL be the command
/// extracted from the stored arguments — pure data, with no engine and none of
/// the plugin budget.
#[tokio::test]
async fn test_plugin_preview_replay_extracts_the_nu_command() -> Result<()> {
    // -- Setup & Fixtures: a map with no plugin at all, so no engine exists.
    let previews = PluginPreviews::default();

    // -- Exec
    let command = previews
        .replay_content("nu", r#"{"command":"ls | sort"}"#)
        .await;
    let missing = previews.replay_content("nu", "{}").await;
    let empty = previews.replay_content("nu", r#"{"command":""}"#).await;

    // -- Check
    assert_eq!(command.as_deref(), Some("ls | sort"));
    assert_eq!(missing, None, "a nu call with no command has no card");
    assert_eq!(empty, None, "an empty command is no card");
    Ok(())
}

/// WHEN the session cannot render the call's tool — an `edit`, a builtin, an MCP
/// tool, a closure, or a plugin it did not load — THE replay content SHALL be
/// absent: the record keeps its facts and no card.
#[tokio::test]
async fn test_plugin_preview_replay_answers_nothing_for_an_unrenderable_tool() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let host = loaded_host(temp.path()).await?;
    let previews = host.previews();

    // -- Exec
    let edit = previews.replay_content("edit", r#"{"path":"a.rs"}"#).await;
    let other = previews
        .replay_content("k8s__list_pods", r#"{"namespace":"prod"}"#)
        .await;

    // -- Check
    assert_eq!(edit, None, "an edit plans no diff for a replay");
    assert_eq!(
        other, None,
        "a tool the session did not declare has no render"
    );
    Ok(())
}

/// WHEN a replayed call's resident plugin preview fails, THE replay content SHALL
/// be absent: the reloaded record keeps its facts and no card.
#[tokio::test]
async fn test_plugin_preview_replay_answers_nothing_when_the_preview_fails() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let plugins = written_plugin(temp.path(), FAILING_PREVIEW)?;
    let host = loaded_host_with_a_deadline(temp.path(), &plugins).await?;
    let previews = host.previews();

    // -- Exec
    let content = previews.replay_content("explode", "{}").await;

    // -- Check
    assert_eq!(
        content, None,
        "a preview that fails leaves the record its facts and no card"
    );
    Ok(())
}

/// WHEN a replayed call's resident plugin preview outlives the handler deadline,
/// THE replay content SHALL be absent, and the replay SHALL resolve: no wait past
/// the deadline.
#[tokio::test]
async fn test_plugin_preview_replay_answers_nothing_when_the_preview_deadline_elapses() -> Result<()>
{
    // -- Setup & Fixtures: a preview that sleeps far past a 30 ms deadline.
    let temp = tempfile::tempdir()?;
    let plugins = written_plugin(temp.path(), SLOW_PREVIEW)?;
    let host = loaded_host_with_a_deadline(temp.path(), &plugins).await?;
    let previews = host.previews();

    // -- Exec
    let content = previews.replay_content("explode", "{}").await;

    // -- Check: the deadline dropped the card, and the call answered.
    assert_eq!(
        content, None,
        "a preview past its deadline leaves the record its facts and no card"
    );
    Ok(())
}
