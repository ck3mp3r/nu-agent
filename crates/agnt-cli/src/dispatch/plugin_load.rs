//! Where the session's plugin load lands, per mode: the TUI keeps the
//! completion signal and paints while the load runs, every other mode waits for
//! it before its first turn.

use agnt_runtime::conversation::mode_logic::AgentMode;
use agnt_runtime::plugin::{PluginLoadSignal, PluginLoadTarget, settle_plugin_load};

// region:    --- Functions

/// Land a spawned plugin load on the mode that owns its completion.
///
/// A mode that runs its turn outside a draw loop waits here, so its first turn
/// never runs against a catalog that excludes a plugin still loading. The TUI
/// keeps the signal: its first frame paints while the plugins load.
pub(crate) async fn land_plugin_load<R: PluginLoadTarget>(
    mode: AgentMode,
    runtime: &mut R,
    load: PluginLoadSignal,
) {
    if mode.is_tui() {
        runtime.defer_plugin_load(load);
        return;
    }
    settle_plugin_load(runtime, load).await;
}

// endregion: --- Functions

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/dispatch/plugin_load.rs"]
mod plugin_load_test;

// endregion: --- Tests
