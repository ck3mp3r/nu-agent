//! Shared fixtures for the plugin-load gate's loop tests.

use super::*;

use std::sync::{Mutex, Once};

use tokio::sync::{Mutex as AsyncMutex, MutexGuard as AsyncMutexGuard};

use crate::bus::Bus;
use crate::config::PluginConfig;
use crate::plugin::PluginHost;
use crate::types::ToolServer;

/// A plugin host over a fresh directory with nothing loaded: no engine is built
/// and no plugin directory is read.
pub(super) fn plugin_host() -> Result<PluginHost> {
    let cwd = std::env::current_dir()?;
    Ok(PluginHost::new(
        cwd,
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    ))
}

/// The turn a capture test takes for its whole body.
///
/// The buffer is process-wide, so two capture tests in one binary would read
/// each other's records under the threaded runner. The turn serializes them:
/// a second capture test waits in [`capture_logs`] until the first one ends.
/// It is the async mutex because the turn is held across the test's awaits.
static CAPTURE_TURN: AsyncMutex<()> = AsyncMutex::const_new(());

/// The log lines every [`CaptureLogger`] record lands in.
static CAPTURED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A logger that keeps the records a test asserts on.
struct CaptureLogger;

impl log::Log for CaptureLogger {
    fn enabled(&self, _metadata: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        if let Ok(mut logs) = CAPTURED.lock() {
            logs.push(record.args().to_string());
        }
    }

    fn flush(&self) {}
}

/// Install [`CaptureLogger`] once per test binary, take the capture turn, and
/// clear the buffer.
///
/// The returned guard holds the turn: the caller keeps it for its whole body,
/// so no other capture test records into the buffer the caller asserts on.
pub(super) async fn capture_logs() -> AsyncMutexGuard<'static, ()> {
    static SETUP: Once = Once::new();
    SETUP.call_once(|| {
        let _ = log::set_boxed_logger(Box::new(CaptureLogger));
        log::set_max_level(log::LevelFilter::Warn);
    });
    let turn = CAPTURE_TURN.lock().await;
    if let Ok(mut logs) = CAPTURED.lock() {
        logs.clear();
    }
    turn
}

/// The records the run has logged so far.
pub(super) fn captured_logs() -> Vec<String> {
    CAPTURED.lock().map(|logs| logs.clone()).unwrap_or_default()
}
