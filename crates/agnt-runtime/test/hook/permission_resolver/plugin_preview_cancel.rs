//! The preview's interrupt class: a turn cancel reaches a running preview script,
//! exactly as it reaches the tool call the preview describes.
//!
//! The script marks its own start, so the test knows the evaluation is running
//! before it cancels, and then works through short pipelines, so an interrupted
//! eval meets a signal check within one nap rather than at the end of the work.

use std::time::{Duration, Instant};

use crate::bus::CancelEvent;

use super::*;

// region:    --- Fixtures

/// The plugin the interrupt tests load: `explode`'s preview marks its start, naps
/// through `NAPS`, then answers. `MARKER` and `NAPS` are filled per test.
const MARKED_PREVIEW: &str = r#"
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

def explode_preview [] {
    "started" | save --force "MARKER"
    NAPS
    'late'
}
"#;

/// The marker window: how long the test waits for the preview to prove it runs.
const MARKER_WINDOW: Duration = Duration::from_secs(5);

/// The interrupt window: the longest the gate may wait once the turn is cancelled.
const INTERRUPT_WINDOW: Duration = Duration::from_secs(1);

/// One nap of the preview's work loop.
const NAP: &str = "sleep 30ms; ";

/// The preview script: `steps` naps after the marker, three seconds of work for a
/// hundred steps.
fn marked_preview(marker: &Path, steps: usize) -> String {
    MARKED_PREVIEW
        .replace("MARKER", &marker.display().to_string())
        .replace("NAPS", &NAP.repeat(steps))
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN the turn is cancelled while a plugin preview script runs, THE preview
/// evaluation SHALL be interrupted at its next signal check — the turn's own
/// interrupt class, as for the tool call it describes — so the gate prompts without
/// a card instead of waiting out the script's work.
#[tokio::test]
async fn test_hook_permission_resolver_cancelled_turn_interrupts_the_preview() -> Result<()> {
    // -- Setup & Fixtures: a preview that marks its start, then works for ~3s.
    let temp = tempfile::tempdir()?;
    let marker = temp.path().join("preview-started");
    let plugins = written_plugin(temp.path(), &marked_preview(&marker, 100))?;
    let bus = Bus::default();
    let host = loaded_host_on(bus.clone(), temp.path(), &plugins, PluginConfig::default()).await?;
    let (resolver, permission_bus) = make_interactive(ask_global_with_read_allowed_config());
    let resolver = resolver.with_plugin_previews(host.previews());
    let mut permission_rx = permission_bus.dispositions().subscribe();
    let resolver_for_task = resolver.clone();

    // -- Exec
    let resolve_task = tokio::spawn({
        let bus = permission_bus.clone();
        async move {
            resolver_for_task
                .resolve(
                    "explode",
                    "{}",
                    None,
                    bus.dispositions(),
                    bus.facts(),
                    bus.cancel(),
                )
                .await
        }
    });
    wait_for_file(&marker, MARKER_WINDOW).await?;
    let cancelled_at = Instant::now();
    bus.cancel()
        .send(CancelEvent::Requested)
        .await
        .map_err(|error| format!("the cancel must reach the host: {error}"))?;
    let record = tokio::time::timeout(INTERRUPT_WINDOW, permission_rx.recv())
        .await
        .map_err(|_| "the cancel must stop the running preview, not wait out its work")?
        .map_err(|_| "the gate must still ask once the preview is gone")?;
    let interrupted_after = cancelled_at.elapsed();
    let PermissionRecord::Requested {
        request_id,
        shows_preview,
        preview,
        ..
    } = &record
    else {
        panic!("Expected a Requested permission record")
    };
    submit_decision(
        &resolver,
        request_id.as_str(),
        ProtocolPermissionDecision::AllowOnce,
    );
    let decision = resolve_task
        .await
        .map_err(|e| format!("resolve task panicked: {e:?}"))?;

    // -- Check
    assert_eq!(decision, PermissionDecision::Allow);
    assert!(
        !shows_preview && preview.is_none(),
        "an interrupted preview leaves no card: {record:?}"
    );
    assert!(
        interrupted_after < INTERRUPT_WINDOW,
        "the cancel must stop the preview at its next check, not at the end of its work: {interrupted_after:?}"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// Wait until `path` exists, bounded by `window`: the moment the test knows the
/// preview script is running.
async fn wait_for_file(path: &Path, window: Duration) -> Result<()> {
    let deadline = tokio::time::Instant::now() + window;
    loop {
        if path.exists() {
            return Ok(());
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(format!("{} must appear within {window:?}", path.display()).into());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

// endregion: --- Test Support
