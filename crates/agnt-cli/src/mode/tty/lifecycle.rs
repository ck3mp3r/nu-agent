//! The mode's process-scoped brackets: the agent lifecycle a TTY session runs
//! inside, and the entry that closes it.

use std::io::Write;

use agnt_runtime::bus::AgentTx;
use agnt_runtime::conversation::contracts::{PluginSession, RuntimeAccess};
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::session::management::SessionPersistence;
use nu_protocol::Value;

use crate::error::Result;
use crate::mode::log_surface::columns;
use crate::mode::{A2aContext, AgentLifecycle, run_with_agent_lifecycle};

use super::dispatch::run_tty_mode_inner;
use super::input::TtyModeOptions;

// region:    --- Functions

/// Run a single turn in TTY mode.
///
/// A pending A2A completion event or incoming task takes priority over the
/// CLI-provided `prompt`. When neither is present, `prompt` must be `Some`.
///
/// Publishes the process-wide `AgentEvent::Started`/`Shutdown` pair around the
/// turn, and subscribes the session's plugins to it before the start is
/// published. The drain is best-effort: the observer tasks are detached and the
/// process exits as soon as this returns, so a queued observation gets a bounded
/// moment to land.
pub(crate) async fn run_tty_mode<R, W>(
    runtime: &mut R,
    prompt: Option<String>,
    context: Option<String>,
    options: TtyModeOptions,
    a2a: A2aContext,
    writer: W,
) -> Result<Value>
where
    R: CoreRuntime + RuntimeAccess + SessionPersistence + PluginSession,
    W: Write + Send + 'static,
{
    let agent_lifecycle = open_tty_lifecycle(runtime, &options).await;

    let result = run_with_agent_lifecycle(agent_lifecycle, "completed", || {
        run_tty_mode_inner(runtime, prompt, context, options, a2a, writer)
    })
    .await;

    // The session is over: give the session-class observer the bounded moment its
    // queued observations need before the process exits.
    runtime.shutdown_plugins().await;

    result
}

/// Open the process-scoped brackets a TTY session runs inside.
///
/// The plugin render reads the terminal this session paints into, so it is sized
/// here, where the surface owns rows and columns at spawn. The theme is the one
/// this session resolved: TTY mode paints no theme picker, so the palette is
/// published once and stays.
///
/// Agent events are process-scoped: the channel exists once, and the session's
/// plugins subscribe to it before the start is published.
pub(crate) async fn open_tty_lifecycle<R>(
    runtime: &mut R,
    options: &TtyModeOptions,
) -> AgentLifecycle
where
    R: RuntimeAccess + PluginSession,
{
    let display = runtime.display_context();
    display.set_palette(agnt_tui::rendering::theme::palette_value(
        &options.theme_name.resolve(),
    ));
    display.set_width(u16::try_from(columns(options.is_terminal)).unwrap_or(u16::MAX));

    let agent_tx = AgentTx::new("agent", 16);
    let session = runtime.observe_session_events();
    let observers = runtime
        .observe_agent_events(&agent_tx)
        .into_iter()
        .collect();
    AgentLifecycle::start(agent_tx, "tty", session, observers).await
}

// endregion: --- Functions
