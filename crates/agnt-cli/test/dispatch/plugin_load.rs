//! Where the session's plugin load lands: the TUI goes on with its first frame
//! while the load runs, and every other mode waits for it before its first turn.

use std::time::Duration;

use agnt_runtime::bus::Bus;
use agnt_runtime::config::PluginConfig;
use agnt_runtime::plugin::{PluginHost, PluginLoadSignal, PluginLoadTarget};
use agnt_runtime::types::ToolServer;

use tokio::sync::mpsc;

use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// How long the dispatch of a mode that waits is observed before the load
/// lands: a mode that waited runs on only after the signal fires.
const DISPATCH_BOUND: Duration = Duration::from_millis(50);

/// A runtime that records where the load landed.
#[derive(Default)]
struct RecordingRuntime {
    installed: usize,
    deferred: usize,
}

impl PluginLoadTarget for RecordingRuntime {
    fn install_plugin_host(&mut self, _host: PluginHost) {
        self.installed += 1;
    }

    fn defer_plugin_load(&mut self, _load: PluginLoadSignal) {
        self.deferred += 1;
    }
}

/// IF the mode is TUI, THEN the dispatch SHALL proceed while the load signal is
/// unset: the first frame paints before the load lands.
#[tokio::test]
async fn test_dispatch_plugin_load_tui_proceeds_while_the_signal_is_unset() -> Result<()> {
    // -- Setup & Fixtures
    let (tx, rx) = mpsc::channel(1);
    let mut runtime = RecordingRuntime::default();

    // -- Exec
    let dispatch = tokio::time::timeout(
        DISPATCH_BOUND,
        land_plugin_load(AgentMode::Tui, &mut runtime, rx),
    )
    .await;

    // -- Check: the dispatch returned with the signal still unset, so the load
    // was kept for the loop rather than waited for.
    assert!(
        dispatch.is_ok(),
        "the TUI dispatch must not wait for the plugin load"
    );
    assert_eq!(
        runtime.deferred, 1,
        "the TUI dispatch must keep the load signal for its loop"
    );
    assert_eq!(
        runtime.installed, 0,
        "the TUI dispatch must install no host before the load lands"
    );
    drop(tx);
    Ok(())
}

/// IF the mode is TTY or one-shot, THEN the dispatch SHALL wait for the load
/// before its first turn: no turn runs against a catalog the load has not
/// installed.
#[tokio::test]
async fn test_dispatch_plugin_load_terminal_waits_for_the_signal() -> Result<()> {
    for mode in [AgentMode::Tty, AgentMode::Headless] {
        // -- Setup & Fixtures
        let (tx, rx) = mpsc::channel(1);
        let mut runtime = RecordingRuntime::default();
        let dispatching = tokio::spawn(async move {
            land_plugin_load(mode, &mut runtime, rx).await;
            runtime
        });

        // -- Exec & Check: the load has not landed, so the dispatch has not gone
        // on; the host lands and the dispatch completes.
        tokio::time::sleep(DISPATCH_BOUND).await;
        let waiting = !dispatching.is_finished();
        tx.send(host()?)
            .await
            .map_err(|e| format!("the host must reach the dispatch: {e}"))?;
        let runtime = dispatching.await?;

        assert!(
            waiting,
            "{mode:?} must wait for the plugin load before its first turn"
        );
        assert_eq!(
            runtime.installed, 1,
            "{mode:?} must install the host the load ran on"
        );
        assert_eq!(runtime.deferred, 0, "{mode:?} waits, it never defers");
    }
    Ok(())
}

// region:    --- Test Support

/// A plugin host with nothing loaded: no engine is built and no plugin
/// directory is read.
fn host() -> Result<PluginHost> {
    let cwd = std::env::current_dir()?;
    Ok(PluginHost::new(
        cwd,
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    ))
}

// endregion: --- Test Support
