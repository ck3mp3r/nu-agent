//! The observer loop's delivery order: a turn's end reads the fold its own stream
//! records made, never a fold one record behind.
//!
//! The test drives the interleaving the executor produces: the turn's last stream
//! records and its end on the spine both publish while an earlier handler is still
//! running. The agent-class cases drive the other loop: the identity an agent
//! record carries is the snapshot's, read at the dispatch that delivers it. The
//! session-class cases assert the same identity on the spine: the snapshot is the
//! single identity source for both loops.

// region:    --- Modules

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use tokio::sync::Notify;

use crate::plugin::events::{LifecycleContext, LifecycleError, LifecycleEvent, LifecycleHandler};

mod permission;
mod session;

#[path = "test/session_loop.rs"]
mod session_loop;

#[path = "test/agent_identity.rs"]
mod agent_identity;

// endregion: --- Modules

/// How long a test waits for the observer task to reach the point it asserts.
const OBSERVER_WAIT: Duration = Duration::from_secs(5);

// region:    --- Test doubles

/// A handler that gates the turn's start and records the turn's end.
///
/// The gate holds the observer inside one dispatch while the test publishes the
/// turn's last records; the recorder keeps the payload the end carried.
struct ObserverProbe {
    entered: Arc<Notify>,
    release: Arc<Notify>,
    records: Arc<Mutex<Vec<Value>>>,
    delivered: Arc<Notify>,
}

impl LifecycleHandler for ObserverProbe {
    async fn notify(
        &self,
        event: LifecycleEvent,
        context: &LifecycleContext,
    ) -> core::result::Result<(), LifecycleError> {
        // The turn's start is the dispatch that runs while the turn's own records
        // publish, so it holds until the test releases it.
        if event == LifecycleEvent::TurnStarted {
            self.entered.notify_one();
            self.release.notified().await;
            return Ok(());
        }
        self.records
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(context.payload.clone());
        self.delivered.notify_one();
        Ok(())
    }
}

/// A handler that records what each dispatch carried.
///
/// The record keeps the identity the context carried beside the event and its
/// payload, so a test asserts the whole dispatch rather than the payload alone.
/// `delivered` is the midpoint a test waits on when it acts between two records;
/// a test that drains one whole run leaves it `None`.
#[derive(Clone)]
struct ContextProbe {
    records: Arc<Mutex<Vec<ContextObservation>>>,
    delivered: Option<Arc<Notify>>,
}

impl LifecycleHandler for ContextProbe {
    async fn notify(
        &self,
        event: LifecycleEvent,
        context: &LifecycleContext,
    ) -> core::result::Result<(), LifecycleError> {
        self.records
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(ContextObservation {
                event,
                agent: context.agent.clone(),
                model: context.model.clone(),
                payload: context.payload.clone(),
            });
        if let Some(delivered) = &self.delivered {
            delivered.notify_one();
        }
        Ok(())
    }
}

/// One dispatch, as the handler saw it.
#[derive(Clone)]
struct ContextObservation {
    event: LifecycleEvent,
    agent: Option<String>,
    model: Option<String>,
    payload: Value,
}

// endregion: --- Test doubles
