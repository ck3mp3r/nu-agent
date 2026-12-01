//! The plugin seam a surface seeds from: the load summary, read through the
//! `PluginSession` contract rather than folded from the facts ring.
//!
//! The load runs before any surface subscribes, and the facts concern replays
//! nothing to a late subscriber, so the summary the host retains is the only
//! place a surface can learn what loaded. Every test drives a real runtime over
//! a real plugin host through the harness.

use super::Result;
use super::harness::*;
use crate::bus::FactRecord;
use crate::conversation::contracts::PluginSession;

// region:    --- Tests

/// WHEN a plugin has loaded, THE `PluginSession::plugin_summary` method SHALL
/// answer the host's own load summary.
#[tokio::test]
async fn test_plugin_seam_summary_answers_the_host_summary() -> Result<()> {
    // -- Setup & Fixtures
    let harness = PluginHarness::build("tools", text_model("done")).await?;

    // -- Exec
    let summary = harness.runtime.plugin_summary();

    // -- Check
    let [FactRecord::PluginLoaded { name, tools, .. }] = summary.as_slice() else {
        return Err(format!("the seam must answer the host's summary: {summary:?}").into());
    };
    assert_eq!(
        name, "greeter",
        "the seam must answer the record the load retained"
    );
    assert_eq!(
        tools.as_slice(),
        &["greet".to_string(), "add".to_string()],
        "the seam must carry the plugin's declared tool names"
    );
    Ok(())
}

// endregion: --- Tests
