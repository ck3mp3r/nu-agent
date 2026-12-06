//! The plugin observer: the channel subscriptions that turn session and process
//! events into in-process handler calls.
//!
//! Two delivery classes, two channels, one handler list:
//!
//! - Seventeen session-class events ride the session's own bus. Turn, session,
//!   switch and compaction records are on the ordered lifecycle spine, and tool
//!   records are on the session stream. The observer folds both, so the order a
//!   plugin reads is the order the session published. A gate record is not on
//!   the stream: its six beats ride the strict dispositions lane, and the stream
//!   carries gate records only as the history a resumed or switched session
//!   replays. Those are folded to nothing — the beat belongs to a gate that is
//!   open now, and a replayed ask names none.
//! - Two agent-class events ride the process-wide agent channel. The process
//!   starts and stops once while sessions come and go, so those records are not
//!   on a session bus at all.
//!
//! Every record's event is the record's own variant, decided by matching it. No
//! name is parsed: a variant this module does not map is a record no plugin
//! asked about, and mapping it later is one arm.
//!
//! The context a handler reads is plain data — the session's working directory,
//! the prompt of the turn in flight, the identity the session's snapshot holds at
//! the dispatch, the event's own payload, and the instant the event was
//! dispatched — assembled here from the records the bus carried. Nothing is
//! written to a pipe, because nothing leaves the process.
//!
//! The payload is the record's own data (`payload`): raw arguments, counts,
//! deltas, and the record's enumerated classification. A turn's counts fold from
//! that turn's stream records into [`TurnFold`], because only the turn's own
//! records know them; the turn's end that dispatches the event arrives on the
//! spine and carries the one fact no record folds — its wall clock. Two channels
//! have no shared order, so a turn's end drains the stream before it reads the
//! fold: the turn's last records are published before it, and a fold one record
//! behind would publish silently wrong totals.

// region:    --- Modules

mod payload;
mod turn;

pub(crate) use payload::{session_event, stream_event};
pub(crate) use turn::TurnFold;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use agnt_kernel::bus::{
    AgentRx, AgentTx, ChannelError, LifecycleEvent as SessionEvent, ReceiveError, SessionRecord,
    Stream, StrictSubscription, Subscription, TryReceiveError,
};
use agnt_kernel::records::{PermissionRecord, TurnRecord};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::agent_context::AgentContext;
use crate::bus::{DispositionsTx, LifecycleTx};

use super::events::{LifecycleContext, LifecycleEvent, LifecycleHandler, LifecycleHandlers};

// endregion: --- Modules

// region:    --- Constants

/// How long one drain waits, in total, for the observer tasks to deliver the
/// events already queued when the process exits.
///
/// One drain shares one deadline across every task it waits for, so a process
/// with N sessions never delays exit past this value. The bound covers a queued
/// event whose handler is one in-process evaluation; a handler that hangs is
/// abandoned rather than allowed to hold the exit.
pub const PLUGIN_DRAIN_TIMEOUT: Duration = Duration::from_secs(2);

// endregion: --- Constants

// region:    --- Types

/// The handle that ends one observer task.
///
/// A session's observer ends when its bus closes, which at process exit can be
/// later than the moment its queued beats matter: a beat the release handler
/// must not pre-empt would arrive behind it. Setting this flag lets the task
/// deliver what is queued at that instant and return, so an exit waits for the
/// beats instead of pausing and hoping.
#[derive(Clone, Default)]
pub(crate) struct ObserverStop {
    flag: Arc<AtomicBool>,
    /// Wakes the task out of its select: a flag written while the task parks on
    /// an empty channel is otherwise invisible to it.
    signal: Arc<Notify>,
}

impl ObserverStop {
    /// Ask the task to deliver what is queued and end.
    pub(crate) fn request(&self) {
        self.flag.store(true, Ordering::Release);
        self.signal.notify_one();
    }

    /// Whether the task has been asked to end.
    pub(crate) fn is_requested(&self) -> bool {
        self.flag.load(Ordering::Acquire)
    }

    /// Resolve once the task has been asked to end.
    ///
    /// The flag is read first, so a request that landed before this call does
    /// not wait on a signal meant for a later one.
    pub(crate) async fn ended(&self) {
        if self.is_requested() {
            return;
        }
        self.signal.notified().await;
    }
}

/// The session-class observer task a surface drains at exit.
///
/// Held beside the agent-class handles because the two classes end in a fixed
/// order: the session-class beats land first, then the agent stop's release.
pub struct SessionObserver {
    stop: ObserverStop,
    task: JoinHandle<()>,
}

impl SessionObserver {
    /// A drainable observer over `task`, ending when `stop` is requested.
    pub(crate) fn new(stop: ObserverStop, task: JoinHandle<()>) -> Self {
        Self { stop, task }
    }

    /// Ask the task to deliver what is queued and end, then wait for it until
    /// `deadline`.
    ///
    /// The caller owns the deadline, so one drain over N observers shares one
    /// bound ([`PLUGIN_DRAIN_TIMEOUT`]). A handler that outlasts it is abandoned,
    /// never awaited open-ended, and logged once.
    pub async fn drain(self, deadline: tokio::time::Instant) {
        self.stop.request();
        if tokio::time::timeout_at(deadline, self.task).await.is_err() {
            log::warn!("the plugin session handlers did not drain within {PLUGIN_DRAIN_TIMEOUT:?}");
        }
    }
}

/// What one poll of the lifecycle spine answered.
///
/// The select cannot hand its record straight to the mapping: both branch
/// futures borrow the rings, so the work a record needs runs once the select has
/// dropped them. The stream arm does its own work inside the select — it touches
/// no ring but its own — so only the spine record rides out.
enum SpineRecord {
    /// The spine delivered one record.
    Received(SessionEvent),
    /// The stream arm answered, so the spine has nothing to hand on.
    Absent,
    /// The spine closed, so the session is over.
    Closed,
}

// endregion: --- Types

// region:    --- Observers

/// Spawn the session-class observer over `stream` and `lifecycle`.
///
/// Subscribes before the task starts, so no event published after this call is
/// missed. The task ends when either channel closes or `stop` is requested: a
/// request lets it deliver the beats queued at that instant and return, so the
/// exit that asked never waits on a bus that stays open.
///
/// `agent_context` is the session's snapshot: every record stamped here reads the
/// identity at its own dispatch, so a persona or model switch between two records
/// is the identity the later one carries.
pub(crate) fn spawn_session<H>(
    stream: &Stream,
    dispositions: &DispositionsTx,
    lifecycle: &LifecycleTx,
    handlers: LifecycleHandlers<H>,
    cwd: PathBuf,
    agent_context: AgentContext,
    stop: ObserverStop,
) -> JoinHandle<()>
where
    H: LifecycleHandler + 'static,
{
    let mut stream = stream.subscribe();
    let mut dispositions = dispositions.subscribe();
    let mut lifecycle = lifecycle.subscribe();
    tokio::spawn(async move {
        let mut context = context_of(cwd);
        let mut turn = TurnFold::default();
        loop {
            // A stop request ends the task, but not before the beats queued at
            // that instant land: the release handler runs after them.
            if stop.is_requested() {
                drain_queued(
                    &mut stream,
                    &mut dispositions,
                    &mut lifecycle,
                    &mut context,
                    &mut turn,
                    &handlers,
                    &agent_context,
                )
                .await;
                return;
            }
            let spine = tokio::select! {
                biased;

                // The stop arm is polled first: a request that arrived after the
                // check above must not be queued behind a record.
                () = stop.ended() => continue,

                // The spine arm is polled before the stream's: the turn's
                // prompt is stamped before the records of that turn arrive on
                // the stream.
                spine = lifecycle.recv() => match spine {
                    Ok(spine) => SpineRecord::Received(spine),
                    Err(_) => SpineRecord::Closed,
                },
                record = stream.recv() => {
                    match record {
                        Ok(record) => {
                            stamp_identity(&mut context, &agent_context);
                            let event = stream_event(&record, &mut context, &mut turn);
                            deliver(event, &mut context, &handlers).await;
                        }
                        Err(ReceiveError::Lagged(dropped)) => {
                            // The records are gone; the observer resumes at the
                            // tail.
                            log::warn!(
                                "the plugin observer lagged on the session stream: {dropped} record(s) dropped"
                            );
                        }
                        Err(_) => return,
                    }
                    SpineRecord::Absent
                }
                // The gate beats ride their own lane: no spine record follows
                // them, and the lane keeps them in publication order, so a
                // gate's request always reaches the handlers before its settle.
                record = dispositions.recv() => {
                    match record {
                        Ok(record) => {
                            stamp_identity(&mut context, &agent_context);
                            let event = payload::disposition_event(&record, &mut context);
                            deliver(event, &mut context, &handlers).await;
                        }
                        Err(_) => return,
                    }
                    SpineRecord::Absent
                }
            };
            let event = match spine {
                SpineRecord::Received(spine) => {
                    // A turn's end reads the turn's fold, and the executor
                    // publishes the turn's last stream records before it with no
                    // await between: drain them first, so the fold is never one
                    // record behind the totals it publishes.
                    if matches!(&spine, SessionEvent::TurnCompleted { .. }) {
                        if !drain_stream(
                            &mut stream,
                            &mut context,
                            &mut turn,
                            &handlers,
                            &agent_context,
                        )
                        .await
                        {
                            return;
                        }
                        drain_dispositions(
                            &mut dispositions,
                            &mut context,
                            &handlers,
                            &agent_context,
                        )
                        .await;
                    }
                    stamp_identity(&mut context, &agent_context);
                    session_event(spine, &mut context, &mut turn)
                }
                SpineRecord::Absent => continue,
                SpineRecord::Closed => {
                    // The spine closed: the session is over, so deliver what the
                    // gate lane still holds before the task ends.
                    drain_queued(
                        &mut stream,
                        &mut dispositions,
                        &mut lifecycle,
                        &mut context,
                        &mut turn,
                        &handlers,
                        &agent_context,
                    )
                    .await;
                    return;
                }
            };
            deliver(event, &mut context, &handlers).await;
        }
    })
}

/// Spawn the agent-class observer over the process-wide `agent_tx`.
///
/// Agent events are process-scoped, so the context carries the working directory
/// and no prompt: there is no turn to name, and `session_id` stays empty. The
/// identity is the session's own snapshot, read at each dispatch rather than
/// captured once, so a switch between two records is the identity the later one
/// carries. A snapshot holding no persona leaves the identity absent, which is
/// what a process started with no persona has.
pub(crate) fn spawn_agent<H>(
    agent_tx: &AgentTx,
    handlers: LifecycleHandlers<H>,
    cwd: PathBuf,
    agent_context: AgentContext,
) -> JoinHandle<()>
where
    H: LifecycleHandler + 'static,
{
    let mut agent_rx: AgentRx = agent_tx.subscribe();
    tokio::spawn(async move {
        let mut context = context_of(cwd);
        loop {
            let event = match agent_rx.recv().await {
                Ok(record) => {
                    stamp_identity(&mut context, &agent_context);
                    payload::agent_event(record, &mut context)
                }
                Err(ChannelError::Lagged { .. }) => continue,
                Err(_) => return,
            };
            deliver(Some(event), &mut context, &handlers).await;
        }
    })
}

// endregion: --- Observers

// region:    --- Support

/// The context every notification of one observer carries, before any event.
fn context_of(cwd: PathBuf) -> LifecycleContext {
    LifecycleContext {
        cwd: cwd.to_string_lossy().into_owned(),
        ..LifecycleContext::default()
    }
}

/// Stamp the identity the session's snapshot holds at this dispatch.
///
/// The snapshot is the single identity source for both observer classes, so the
/// records themselves need not carry one: a record's payload is its own data, and
/// a switch that changed the persona is already in the snapshot when its record
/// reaches the observer.
fn stamp_identity(context: &mut LifecycleContext, agent_context: &AgentContext) {
    context.agent = agent_context.persona();
    let model = agent_context.model();
    context.model = (!model.is_empty()).then_some(model);
}

/// The instant the producer dispatches an event, as RFC3339.
///
/// Source data: the instant the producer knows, not a value the handler derives
/// after the fact.
pub(crate) fn dispatch_timestamp() -> String {
    chrono::Utc::now().to_rfc3339()
}

/// Fold and dispatch the stream records published before a turn's end, oldest
/// first.
///
/// The stream and the spine are separate channels, so the order the publisher
/// wrote them in is not the order they arrive here. A turn's end reads the fold
/// the other channel made, so the records published before it are taken first —
/// the order the single-channel runner had. The turn's own end on the stream is
/// where its records stop: a later turn's records may already be queued behind
/// it, and they belong to that turn, not this one.
///
/// Answers `false` when the stream ring is closed, so the caller ends the task.
async fn drain_stream<H>(
    stream: &mut Subscription<SessionRecord>,
    context: &mut LifecycleContext,
    turn: &mut TurnFold,
    handlers: &LifecycleHandlers<H>,
    agent_context: &AgentContext,
) -> bool
where
    H: LifecycleHandler,
{
    loop {
        let record = match stream.try_recv() {
            Ok(record) => record,
            // Nothing is queued: the fold is as current as the stream can make
            // it.
            Err(TryReceiveError::Empty) => return true,
            // A drain loses exactly what the blocking path loses at the same
            // lag, and resumes at the tail the same way.
            Err(TryReceiveError::Lagged(dropped)) => {
                log::warn!(
                    "the plugin observer lagged on the session stream: {dropped} record(s) dropped"
                );
                continue;
            }
            Err(TryReceiveError::Closed) => return false,
        };
        let turn_ended = matches!(&record, SessionRecord::Turn(TurnRecord::Completed { .. }));
        stamp_identity(context, agent_context);
        deliver(stream_event(&record, context, turn), context, handlers).await;
        if turn_ended {
            return true;
        }
    }
}

/// Deliver every gate record already queued on the dispositions lane, oldest
/// first.
///
/// A turn's end and the session's exit both read a state the gate beats helped
/// make, and the lane is a separate channel from the stream and the spine: the
/// beats published before that end are taken first, exactly as the single-lane
/// runner had them.
async fn drain_dispositions<H>(
    dispositions: &mut StrictSubscription<PermissionRecord>,
    context: &mut LifecycleContext,
    handlers: &LifecycleHandlers<H>,
    agent_context: &AgentContext,
) where
    H: LifecycleHandler,
{
    while let Ok(record) = dispositions.try_recv() {
        stamp_identity(context, agent_context);
        deliver(
            payload::disposition_event(&record, context),
            context,
            handlers,
        )
        .await;
    }
}

/// Deliver every beat both rings hold at this instant, then return.
///
/// The stop path's drain. A request ends the task, but not before the beats
/// already queued have landed: the exit that asked publishes its agent stop
/// only after this drain, so the release handler runs behind them. The spine is
/// taken first and a turn's end takes its own stream records first, exactly as
/// the live loop does, so the fold a turn's end publishes is never one record
/// behind.
async fn drain_queued<H>(
    stream: &mut Subscription<SessionRecord>,
    dispositions: &mut StrictSubscription<PermissionRecord>,
    spine: &mut StrictSubscription<SessionEvent>,
    context: &mut LifecycleContext,
    turn: &mut TurnFold,
    handlers: &LifecycleHandlers<H>,
    agent_context: &AgentContext,
) where
    H: LifecycleHandler,
{
    loop {
        let mut queued = false;
        loop {
            match spine.try_recv() {
                Ok(event) => {
                    queued = true;
                    if matches!(&event, SessionEvent::TurnCompleted { .. }) {
                        drain_stream(stream, context, turn, handlers, agent_context).await;
                    }
                    stamp_identity(context, agent_context);
                    deliver(session_event(event, context, turn), context, handlers).await;
                }
                Err(TryReceiveError::Lagged(dropped)) => {
                    log::warn!(
                        "the plugin observer lagged on the session stream: {dropped} record(s) dropped"
                    );
                    queued = true;
                }
                Err(_) => break,
            }
        }
        loop {
            match stream.try_recv() {
                Ok(record) => {
                    queued = true;
                    stamp_identity(context, agent_context);
                    deliver(stream_event(&record, context, turn), context, handlers).await;
                }
                Err(TryReceiveError::Lagged(dropped)) => {
                    log::warn!(
                        "the plugin observer lagged on the session stream: {dropped} record(s) dropped"
                    );
                    queued = true;
                }
                Err(_) => break,
            }
        }
        while let Ok(record) = dispositions.try_recv() {
            queued = true;
            stamp_identity(context, agent_context);
            deliver(
                payload::disposition_event(&record, context),
                context,
                handlers,
            )
            .await;
        }
        // Nothing was queued on either ring: the beats queued at the request
        // have landed. A beat that arrived while this pass delivered is taken by
        // the next one, so nothing published before the request is left behind.
        if !queued {
            return;
        }
    }
}

/// Dispatch the notification a received record names, stamped with the instant
/// the observer hands it on.
async fn deliver<H>(
    event: Option<LifecycleEvent>,
    context: &mut LifecycleContext,
    handlers: &LifecycleHandlers<H>,
) where
    H: LifecycleHandler,
{
    if let Some(event) = event {
        context.timestamp = dispatch_timestamp();
        handlers.dispatch(event, context).await;
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/plugin/observer/test.rs"]
mod test;

// endregion: --- Tests
