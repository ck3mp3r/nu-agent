//! The plugin lifecycle notifications: one per lifecycle capability a script
//! declares, delivered in-process to the session's own engine.
//!
//! Every notification is observe-only. A handler may journal, announce, or
//! audit, and none of that is a write the turn depends on: the harness awaits
//! the handler, bounds it with a deadline, and a failure or a deadline costs a
//! log line and nothing else. The turn and the session never fail on a handler.
//!
//! A plugin declares the events it wants with the capabilities in its manifest,
//! and each one is the command of the same name ([`crate::plugin::declaration`]).
//! The handlers run in declaration order, and the context they read is plain data
//! — the turn's working directory and its prompt — so the seam itself carries no
//! engine type.
//!
//! Who delivers is a channel, never a caller ([`crate::plugin::observer`]):
//! every notification names the record a channel carries, and the observer folds
//! that channel into this list. The seventeen session-class events ride the
//! session's own bus; `on_agent_started` and `on_agent_stopped` ride the
//! process-wide agent channel, because the process starts and stops once while
//! sessions come and go.

// region:    --- Modules

use std::time::Duration;

use serde_json::{Value, json};

use agnt_kernel::plugin::PluginCapability;

use super::PluginEngine;

// endregion: --- Modules

// region:    --- Types

/// A lifecycle notification the harness delivers in-process.
///
/// One variant per lifecycle capability: `tool` contributes tools and `on_prompt`
/// augments the prompt, so neither is a notification, and every other capability
/// names exactly one event here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LifecycleEvent {
    /// A turn started.
    TurnStarted,
    /// A turn settled.
    TurnCompleted,
    /// A tool call started.
    ToolStarted,
    /// A tool call completed.
    ToolCompleted,
    /// A session started.
    SessionStarted,
    /// A session ended.
    SessionEnded,
    /// The agent asked permission for a tool call.
    PermissionRequested,
    /// A permission request was not answered in time.
    PermissionDecisionTimedOut,
    /// A permission request was answered.
    PermissionDecisionSubmitted,
    /// A permission request was dropped without an answer.
    PermissionDecisionIgnored,
    /// A permission request was cancelled.
    PermissionRequestCancelled,
    /// A permission request was resolved without asking.
    PermissionAutoResolved,
    /// Compaction started.
    CompactionStarted,
    /// Compaction completed.
    CompactionCompleted,
    /// Compaction failed.
    CompactionFailed,
    /// The session switched to another agent.
    AgentSwitched,
    /// The session switched to another model.
    ModelSwitched,
    /// The agent started: the session's plugins are loaded and ready.
    AgentStarted,
    /// The session is ending: the surface's last call.
    AgentStopped,
}

/// The context a lifecycle handler reads: plain data.
///
/// The identity and the dispatch instant are source data: both observers read the
/// identity from the session's snapshot and stamp it at each dispatch, so a plugin
/// reads the persona and model the session runs as when the event was dispatched,
/// never a value it derives afterwards.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LifecycleContext {
    /// The session's working directory, as the handler sees it.
    pub(crate) cwd: String,
    /// The prompt the completed turn answered; empty for the agent events.
    pub(crate) prompt: String,
    /// The agent identity active at dispatch, when known.
    pub(crate) agent: Option<String>,
    /// The model identity active at dispatch, when known.
    pub(crate) model: Option<String>,
    /// The session the event belongs to; empty until a session starts.
    pub(crate) session_id: String,
    /// When the producer dispatched the event, as RFC3339.
    pub(crate) timestamp: String,
    /// The event's own data, as the record the bus carried it in holds it.
    ///
    /// Raw arguments, counts, deltas, and enumerated classification — never a
    /// rendered string and never a truncated copy: a plugin derives its own
    /// display from this record. `Value::Null` for an event that names no data
    /// of its own.
    pub(crate) payload: Value,
}

/// One plugin's lifecycle handler: the script command its session engine
/// evaluates, in-process.
///
/// The plugin may declare any of the lifecycle events; the event names the
/// command, so one handler serves every event a plugin declared.
#[derive(Clone)]
pub(crate) struct ScriptLifecycleHandler {
    /// The plugin whose handler this is.
    pub(crate) plugin: String,
    /// The session's engine, the one the handler is evaluated on.
    pub(crate) engine: PluginEngine,
    /// The wall-clock bound one evaluation may take.
    pub(crate) timeout: Duration,
}

/// One handler for one declared lifecycle event: the seam's only extension
/// point.
pub(crate) trait LifecycleHandler: Send + Sync {
    /// Deliver `event` with `context`, and answer why it did not land when it did
    /// not. The caller logs that answer; no caller turns it into a failure.
    fn notify(
        &self,
        event: LifecycleEvent,
        context: &LifecycleContext,
    ) -> impl Future<Output = Result<(), LifecycleError>> + Send;
}

/// The session's lifecycle handlers, keyed by the event each one declared.
///
/// The list keeps declaration order, so two plugins subscribing to the same
/// event run in the order their scripts were declared. Cloneable because the
/// observer task owns its own copy: the host keeps the list for the moments it
/// delivers itself, and the task folds the bus into the same one.
#[derive(Clone)]
pub(crate) struct LifecycleHandlers<H> {
    handlers: Vec<(LifecycleEvent, H)>,
}

/// A handler whose evaluation did not answer.
#[derive(Debug, thiserror::Error)]
pub(crate) enum LifecycleError {
    /// The handler's own evaluation failed, or ran past its deadline.
    #[error("the plugin `{plugin}` did not answer its `{command}` handler: {message}")]
    Evaluation {
        /// The plugin whose handler failed.
        plugin: String,
        /// The command the event names.
        command: &'static str,
        /// Why the handler did not answer.
        message: String,
    },
}

/// The session's script-backed lifecycle handlers.
pub(crate) type PluginLifecycle = LifecycleHandlers<ScriptLifecycleHandler>;

// endregion: --- Types

// region:    --- LifecycleEvent

impl LifecycleEvent {
    /// Every lifecycle notification, in declaration order.
    const ALL: [Self; 19] = [
        Self::TurnStarted,
        Self::TurnCompleted,
        Self::ToolStarted,
        Self::ToolCompleted,
        Self::SessionStarted,
        Self::SessionEnded,
        Self::PermissionRequested,
        Self::PermissionDecisionTimedOut,
        Self::PermissionDecisionSubmitted,
        Self::PermissionDecisionIgnored,
        Self::PermissionRequestCancelled,
        Self::PermissionAutoResolved,
        Self::CompactionStarted,
        Self::CompactionCompleted,
        Self::CompactionFailed,
        Self::AgentSwitched,
        Self::ModelSwitched,
        Self::AgentStarted,
        Self::AgentStopped,
    ];

    /// The event `capability` subscribes to, when it subscribes to one.
    ///
    /// The one mapping from a declared capability to the notification it asks
    /// for: `tool` and `on_prompt` are not lifecycle notifications, so they name
    /// no event. The identity in [`Self::capability`] is the mapping, read back,
    /// so no capability can subscribe to an event it does not name.
    pub(crate) fn subscribed(capability: PluginCapability) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|event| event.capability() == capability)
    }

    /// The capability that subscribes to this event.
    const fn capability(self) -> PluginCapability {
        match self {
            Self::TurnStarted => PluginCapability::OnTurnStarted,
            Self::TurnCompleted => PluginCapability::OnTurnCompleted,
            Self::ToolStarted => PluginCapability::OnToolStarted,
            Self::ToolCompleted => PluginCapability::OnToolCompleted,
            Self::SessionStarted => PluginCapability::OnSessionStarted,
            Self::SessionEnded => PluginCapability::OnSessionEnded,
            Self::PermissionRequested => PluginCapability::OnPermissionRequested,
            Self::PermissionDecisionTimedOut => PluginCapability::OnPermissionDecisionTimedOut,
            Self::PermissionDecisionSubmitted => PluginCapability::OnPermissionDecisionSubmitted,
            Self::PermissionDecisionIgnored => PluginCapability::OnPermissionDecisionIgnored,
            Self::PermissionRequestCancelled => PluginCapability::OnPermissionRequestCancelled,
            Self::PermissionAutoResolved => PluginCapability::OnPermissionAutoResolved,
            Self::CompactionStarted => PluginCapability::OnCompactionStarted,
            Self::CompactionCompleted => PluginCapability::OnCompactionCompleted,
            Self::CompactionFailed => PluginCapability::OnCompactionFailed,
            Self::AgentSwitched => PluginCapability::OnAgentSwitched,
            Self::ModelSwitched => PluginCapability::OnModelSwitched,
            Self::AgentStarted => PluginCapability::OnAgentStarted,
            Self::AgentStopped => PluginCapability::OnAgentStopped,
        }
    }

    /// The command the event's handler is declared as: the capability's own wire
    /// name.
    ///
    /// The manifest, the declaration check and this call all name one text.
    fn command(self) -> &'static str {
        self.capability().as_str()
    }

    /// The record a script's handler receives.
    ///
    /// The one place the seam's data becomes the engine's argument shape, so the
    /// engine's own types stay on the engine side of the adapter.
    fn script_record(context: &LifecycleContext) -> Value {
        json!({
            "cwd": context.cwd,
            "prompt": context.prompt,
            "agent": context.agent,
            "model": context.model,
            "session_id": context.session_id,
            "timestamp": context.timestamp,
            "payload": context.payload,
        })
    }
}

// endregion: --- LifecycleEvent

// region:    --- LifecycleHandlers

impl<H> LifecycleHandlers<H> {
    /// Handlers over the events each one declared, in declaration order.
    pub(crate) fn new(handlers: impl IntoIterator<Item = (LifecycleEvent, H)>) -> Self {
        Self {
            handlers: handlers.into_iter().collect(),
        }
    }
}

impl<H> Default for LifecycleHandlers<H> {
    fn default() -> Self {
        Self {
            handlers: Vec::new(),
        }
    }
}

impl<H: LifecycleHandler> LifecycleHandlers<H> {
    /// Deliver `event` to every handler that declared it, in declaration order.
    ///
    /// Every matching handler runs even when an earlier one failed: one plugin's
    /// failure is not another plugin's silence. The failure is logged here, at
    /// the one place that knows the plugin and the command, and the caller has
    /// nothing left to decide — an observation never fails a turn.
    pub(crate) async fn dispatch(&self, event: LifecycleEvent, context: &LifecycleContext) {
        for (declared, handler) in &self.handlers {
            if *declared != event {
                continue;
            }
            if let Err(error) = handler.notify(event, context).await {
                log::warn!("a plugin lifecycle handler did not answer: {error}");
            }
        }
    }

    /// Whether any handler is registered: the zero-handler case spawns no task.
    pub(crate) fn is_empty(&self) -> bool {
        self.handlers.is_empty()
    }
}

// endregion: --- LifecycleHandlers

// region:    --- ScriptLifecycleHandler

impl LifecycleHandler for ScriptLifecycleHandler {
    async fn notify(
        &self,
        event: LifecycleEvent,
        context: &LifecycleContext,
    ) -> Result<(), LifecycleError> {
        let arguments = json!({ "context": LifecycleEvent::script_record(context) });
        self.engine
            .eval_handler(event.command(), arguments, self.timeout)
            .await
            .map_err(|error| LifecycleError::Evaluation {
                plugin: self.plugin.clone(),
                command: event.command(),
                message: error.to_string(),
            })?;
        Ok(())
    }
}

// endregion: --- ScriptLifecycleHandler

// region:    --- Tests

#[cfg(all(test, feature = "plugin-nu"))]
#[path = "../../test/plugin/events.rs"]
mod events_test;

#[cfg(all(test, feature = "plugin-nu"))]
#[path = "../../test/plugin/events/payload.rs"]
mod events_payload_test;

// endregion: --- Tests
