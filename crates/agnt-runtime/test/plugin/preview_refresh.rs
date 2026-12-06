//! The preview refresh entry: the surface asks the session to re-render the
//! pending cards whose plugin tool opts into `redraw`.
//!
//! The producer is a real plugin: its preview command reads the session's own
//! display width, so a case proves the re-run renders under the context the
//! surface published rather than the one the card was drawn at.

use std::path::{Path, PathBuf};

use crate::agent_context::AgentContext;
use crate::bus::Bus;
use crate::config::{PluginConfig, PluginsConfig};
use crate::plugin::{PendingPreview, PluginHost};
use crate::types::ToolServer;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The plugin the cases load: one tool whose card follows the display context
/// and one whose card does not.
const SCRIPT: &str = r#"
def plugin_manifest [] {
    {
        name: "redrawer"
        version: "0.1.0"
        capabilities: []
        tools: [
            {
                name: "redraw_diagram"
                description: "Write a diagram that follows the width."
                preview: "redraw_diagram_preview"
                redraw: true
                parameters: {
                    type: "object"
                    properties: { content: { type: "string" } }
                    required: ["content"]
                }
            }
            {
                name: "still_diagram"
                description: "Write a diagram that keeps its card."
                preview: "still_diagram_preview"
                parameters: {
                    type: "object"
                    properties: { content: { type: "string" } }
                    required: ["content"]
                }
            }
        ]
    }
}

def width_of [] { agent-config terminal-width | get terminal-width }

def redraw_diagram_preview [content: string] { $"($content) @ width (width_of)" }

def still_diagram_preview [content: string] { $"($content) still" }

def redraw_diagram [content: string] {
    { result: "wrote" display: (redraw_diagram_preview $content) }
}

def still_diagram [content: string] {
    { result: "wrote" display: (still_diagram_preview $content) }
}
"#;

/// The plugin whose preview outruns the handler deadline: its own plugin, because
/// a plugin's tools share one engine and a preview that holds that engine holds
/// every later call on it.
const SLOW_SCRIPT: &str = r#"
def plugin_manifest [] {
    {
        name: "slowpoke"
        version: "0.1.0"
        capabilities: []
        tools: [
            {
                name: "slow_diagram"
                description: "Write a diagram slower than the handler deadline."
                preview: "slow_diagram_preview"
                redraw: true
                parameters: {
                    type: "object"
                    properties: { content: { type: "string" } }
                    required: ["content"]
                }
            }
        ]
    }
}

def slow_diagram_preview [content: string] { sleep 500ms; $"($content) late" }

def slow_diagram [content: string] {
    { result: "wrote" display: (slow_diagram_preview $content) }
}
"#;

/// The diagram arguments every case passes.
const ARGUMENTS: &str = r#"{"content":"graph; a-->b"}"#;

/// A plugin directory under `workdir` holding [`SCRIPT`]'s plugin and
/// [`SLOW_SCRIPT`]'s, each in a directory of its own, and the directory the host
/// scans.
fn written_plugin(workdir: &Path) -> Result<PathBuf> {
    let plugins = workdir.join("plugins");
    let fast = plugins.join("redrawer");
    std::fs::create_dir_all(&fast)?;
    std::fs::write(fast.join("mod.nu"), SCRIPT)?;
    let slow = plugins.join("slowpoke");
    std::fs::create_dir_all(&slow)?;
    std::fs::write(slow.join("mod.nu"), SLOW_SCRIPT)?;
    Ok(plugins)
}

/// The deadline the deadline case bounds its handlers by: long enough for the
/// fast preview, far short of the slow one, and never the built-in default.
const DEADLINE_MS: u64 = 300;

/// A host over `workdir` that has loaded [`SCRIPT`]'s plugin.
async fn loaded_host(workdir: &Path) -> Result<PluginHost> {
    let plugins = written_plugin(workdir)?;
    let mut host = PluginHost::new(
        workdir.to_path_buf(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    );
    host.load(&plugins, AgentContext::default()).await;
    Ok(host)
}

/// A host over `workdir` whose handler deadline is [`DEADLINE_MS`]: a preview
/// that outruns it answers no card, and the case never waits the built-in
/// default that would hang it.
async fn loaded_host_on_a_short_deadline(workdir: &Path) -> Result<PluginHost> {
    let plugins = written_plugin(workdir)?;
    let mut host = PluginHost::new(
        workdir.to_path_buf(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig {
            plugins: PluginsConfig {
                exec_timeout: Some(DEADLINE_MS),
                ..Default::default()
            },
            ..Default::default()
        },
    );
    host.load(&plugins, AgentContext::default()).await;
    Ok(host)
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN the surface asks for a refresh at a width, THE refresher SHALL re-run the
/// preview of every call whose tool declares `redraw`, rendered under that
/// width, and SHALL NOT re-run a tool that declares no `redraw` or one whose
/// plugin declares no preview at all.
#[tokio::test]
async fn test_plugin_preview_refresh_re_renders_only_a_redrawable_tool() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let host = loaded_host(temp.path()).await?;
    host.display().set_width(80);
    let refresher = host.preview_refresher();
    assert!(
        host.previews().redraws("redraw_diagram"),
        "the fixture must load a tool that opts into `redraw`: {:?}",
        host.summary()
    );
    let calls = vec![
        PendingPreview::new("call-redraw", "redraw_diagram", ARGUMENTS),
        PendingPreview::new("call-still", "still_diagram", ARGUMENTS),
        PendingPreview::new("call-builtin", "nu", r#"{"command":"ls"}"#),
    ];

    // -- Exec
    let refreshed = refresher.refresh(&calls).await;

    // -- Check: one answer, for the opted-in call, rendered at the published width.
    assert_eq!(
        refreshed.len(),
        1,
        "only the call whose tool opts into `redraw` may be re-rendered: {refreshed:?}"
    );
    let (call_id, content) = refreshed
        .first()
        .ok_or("the redrawable call must answer a card")?;
    assert_eq!(call_id, "call-redraw", "the answer must name its call");
    assert!(
        content.contains("width 80"),
        "the re-run must render under the published width, got: {content:?}"
    );
    Ok(())
}

/// WHEN the display context's width changes, THE next refresh SHALL render each
/// redrawable card under the new width: the re-run reads the context, it does not
/// replay the card the gate already drew.
#[tokio::test]
async fn test_plugin_preview_refresh_follows_the_display_context() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let host = loaded_host(temp.path()).await?;
    let refresher = host.preview_refresher();
    let calls = vec![PendingPreview::new(
        "call-redraw",
        "redraw_diagram",
        ARGUMENTS,
    )];

    // -- Exec
    host.display().set_width(80);
    let narrow = refresher.refresh(&calls).await;
    host.display().set_width(120);
    let wide = refresher.refresh(&calls).await;

    // -- Check
    let narrow = narrow
        .first()
        .map(|(_, content)| content.clone())
        .ok_or("the narrow refresh must answer a card")?;
    let wide = wide
        .first()
        .map(|(_, content)| content.clone())
        .ok_or("the wide refresh must answer a card")?;
    assert!(
        narrow.contains("width 80") && wide.contains("width 120"),
        "each refresh must render at the width the context holds: {narrow:?} / {wide:?}"
    );
    Ok(())
}

/// WHEN no call opts into `redraw`, THE refresher SHALL answer nothing: a session
/// whose cards are all still pays no engine call.
#[tokio::test]
async fn test_plugin_preview_refresh_answers_nothing_without_an_opt_in() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let host = loaded_host(temp.path()).await?;
    let refresher = host.preview_refresher();
    let calls = vec![PendingPreview::new(
        "call-still",
        "still_diagram",
        ARGUMENTS,
    )];

    // -- Exec
    let refreshed = refresher.refresh(&calls).await;

    // -- Check
    assert!(
        refreshed.is_empty(),
        "a card that does not opt in must not be re-rendered: {refreshed:?}"
    );
    Ok(())
}

/// WHEN a redrawable tool's preview outruns the handler deadline, THE refresh
/// SHALL answer no card for that call and SHALL still answer its sibling's: the
/// elapsed call is skipped, and the batch completes over its remaining calls.
#[tokio::test]
async fn test_plugin_preview_refresh_answers_nothing_when_the_deadline_elapses() -> Result<()> {
    // -- Setup & Fixtures: one preview that runs past the handler deadline,
    // ahead of one that finishes inside it.
    let temp = tempfile::tempdir()?;
    let host = loaded_host_on_a_short_deadline(temp.path()).await?;
    let refresher = host.preview_refresher();
    let calls = vec![
        PendingPreview::new("call-slow", "slow_diagram", ARGUMENTS),
        PendingPreview::new("call-redraw", "redraw_diagram", ARGUMENTS),
    ];

    // -- Exec
    let refreshed = refresher.refresh(&calls).await;

    // -- Check: the elapsed call answered nothing, its sibling still answered,
    // and the iteration ran to the end of the batch.
    assert_eq!(
        refreshed.len(),
        1,
        "a call that outruns the deadline is skipped and the batch completes: {refreshed:?}"
    );
    let (call_id, _) = refreshed
        .first()
        .ok_or("the sibling must still answer its card")?;
    assert_eq!(
        call_id, "call-redraw",
        "the answer must name the call that finished inside the deadline"
    );
    Ok(())
}

// endregion: --- Tests
