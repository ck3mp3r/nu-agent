//! The drain task the tuiless modes render through.
//!
//! Two loops over the same bus, one per surface's lane set: the standing log's,
//! which folds narration text, and the transcript's, which folds the record
//! stream's own text lane. The mode owns the lifetime — it stops the loop and
//! flushes the renderer when its own work is done.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(feature = "tty")]
use agnt_runtime::bus::Subscription;
use agnt_runtime::bus::{DispositionsTx, LifecycleTx, NarrationTx, Stream};
use agnt_runtime::conversation::contracts::RuntimeAccess;
use agnt_runtime::protocol::contracts::CoreRuntime;
#[cfg(feature = "tty")]
use agnt_runtime::protocol::events::SessionRecord;
#[cfg(feature = "tty")]
use agnt_runtime::protocol::events::{InferenceRecord, NarrationEvent, NoticeKind, Usage};

use agnt_tty::renderer::{RenderInput, UiRenderer};
#[cfg(feature = "tty")]
use agnt_tty::{LoopPosting, StreamedRows};

/// The usage one turn's stream reported: one entry per completed call, in stream
/// order.
///
/// A turn can hold more than one call, and the accumulator that prints money counts
/// per call, so the drain keeps them apart instead of summing them here.
#[cfg(feature = "tty")]
pub(crate) type UsageSink = Arc<std::sync::Mutex<Vec<Usage>>>;

/// Where a streaming surface's rows go as it folds them.
///
/// A renderer that answers rows — the transcript view does — hands each answer to
/// this sink, and the loop paints it: the finished rows above its live region and
/// the open tail inside it. `None` is a surface that paints its own frame, where
/// the rows arrive through the writer and nowhere else.
#[cfg(feature = "tty")]
pub(crate) type FrameSink = Option<std::sync::mpsc::Sender<LoopPosting>>;

/// The usage `record` reports, when it completes a call.
///
/// The completion record is the one carrier of a call's totals, so this is the
/// whole fold: no second decoder sits between the stream and the footer.
#[cfg(feature = "tty")]
pub(crate) fn record_usage(record: &SessionRecord) -> Option<Usage> {
    match record {
        SessionRecord::Inference(InferenceRecord::Completed { usage }) => Some(usage.clone()),
        _ => None,
    }
}

/// How long a stopping mode gives the drain to take in the turn's last rows
/// before it stops the loop. The bus delivers in order, so this is the settle
/// window, not a race: anything already published ahead of the stop lands.
pub(crate) const DRAIN_SETTLE: std::time::Duration = std::time::Duration::from_millis(5);

/// The four lanes the drain subscribes: the concerns a turn publishes on.
///
/// Taken one hand at a time, never as the whole bus: a drain that could reach
/// every concern could draw from one it has no business reading.
pub(crate) struct DrainLanes {
    stream: Stream,
    dispositions: DispositionsTx,
    narration: NarrationTx,
    lifecycle: LifecycleTx,
}

impl DrainLanes {
    /// The four lanes, taken one hand at a time off the bus that owns them.
    ///
    /// The caller reads them from the bus it already holds: the drain itself is
    /// never handed the whole bus, so it cannot reach a concern it does not draw
    /// from.
    pub(crate) fn new(
        stream: Stream,
        dispositions: DispositionsTx,
        narration: NarrationTx,
        lifecycle: LifecycleTx,
    ) -> Self {
        Self {
            stream,
            dispositions,
            narration,
            lifecycle,
        }
    }

    /// Spawn the drain loop over these lanes, drawing on `renderer` until `stop`
    /// is set.
    pub(crate) fn spawn<RU, R>(
        self,
        runtime: &RU,
        renderer: Arc<std::sync::Mutex<R>>,
        stop: Arc<AtomicBool>,
    ) -> tokio::task::JoinHandle<()>
    where
        RU: CoreRuntime + RuntimeAccess,
        R: UiRenderer + Send + 'static,
    {
        runtime.spawn(async move {
            let mut stream_rx = self.stream.subscribe();
            let mut disposition_rx = self.dispositions.subscribe();
            let mut narration_rx = self.narration.subscribe();
            let mut lifecycle_rx = self.lifecycle.subscribe();
            // Emit a periodic Tick so the running glyphs animate while a call runs
            // (the renderer's tick gate throttles the repaint).
            let mut tick = tokio::time::interval(std::time::Duration::from_millis(16));
            loop {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                tokio::select! {
                    Ok(record) = stream_rx.recv() => {
                        if let Ok(mut guard) = renderer.lock() {
                            guard.draw(RenderInput::Record(&record));
                        }
                    }
                    Ok(permission) = disposition_rx.recv() => {
                        // The gate beats ride the lossless lane. Each is wrapped into
                        // the record form the renderer already draws, so the renderer
                        // is untouched by the lane split.
                        draw_permission_lane(&mut disposition_rx, permission, |record| {
                            if let Ok(mut guard) = renderer.lock() {
                                guard.draw(RenderInput::Record(record));
                            }
                        });
                    }
                    Ok(event) = narration_rx.recv() => {
                        if let Ok(mut guard) = renderer.lock() {
                            guard.draw(RenderInput::Narration(&event));
                        }
                    }
                    Ok(event) = lifecycle_rx.recv() => {
                        if let Ok(mut guard) = renderer.lock() {
                            guard.draw(RenderInput::Lifecycle(&event));
                        }
                    }
                    _ = tick.tick() => {
                        if let Ok(mut guard) = renderer.lock() {
                            guard.tick();
                        }
                    }
                }
            }
        })
    }
}

/// Stop the drain after the bounded settle, flush whatever it left buffered, and
/// wait for it to finish.
///
/// The wait is what keeps a turn's drain from outliving the turn: the next turn
/// subscribes its own lanes, and the previous turn's subscriber is gone before
/// the first record of the next one is published.
pub(crate) async fn settle_drain<R>(
    renderer: &Arc<std::sync::Mutex<R>>,
    stop: &Arc<AtomicBool>,
    drain: tokio::task::JoinHandle<()>,
) where
    R: UiRenderer,
{
    tokio::time::sleep(DRAIN_SETTLE).await;
    stop.store(true, Ordering::SeqCst);
    if let Ok(mut guard) = renderer.lock() {
        guard.flush();
    }
    let _ = drain.await;
}

/// Draw every gate beat queued on the dispositions lane, this wake's beat
/// included, oldest first.
///
/// The lane is strict: nothing is lost, so the drain runs to empty instead of
/// stopping at a lag. Each beat is wrapped into the record form the renderer
/// already draws, which is what keeps the renderer untouched by the lane split.
/// Answers how many beats were drawn.
pub(crate) fn draw_permission_lane(
    rx: &mut agnt_runtime::bus::StrictSubscription<
        agnt_runtime::protocol::events::PermissionRecord,
    >,
    first: agnt_runtime::protocol::events::PermissionRecord,
    mut draw: impl FnMut(&agnt_runtime::protocol::events::SessionRecord),
) -> usize {
    let mut drawn = 1;
    let record = agnt_runtime::protocol::events::SessionRecord::Permission(first);
    draw(&record);
    while let Ok(permission) = rx.try_recv() {
        let record = agnt_runtime::protocol::events::SessionRecord::Permission(permission);
        draw(&record);
        drawn += 1;
    }
    drawn
}

// region:    --- Transcript drain

/// The lanes the transcript drain subscribes: the record stream's two lanes, the
/// gate beats, and the narration a turn narrates.
///
/// The transcript folds the streamed text from the record stream's own text
/// lane — the same records the TUI folds — so no narration becomes a row, and it
/// draws no lifecycle row. The narration lane is read for one fact only: the warning a
/// loop-hosted surface marks its status line with, which is footer state and never
/// content.
#[cfg(feature = "tty")]
pub(crate) struct TranscriptLanes {
    stream: Stream,
    dispositions: DispositionsTx,
    narration: NarrationTx,
}

#[cfg(feature = "tty")]
impl TranscriptLanes {
    /// The lanes, taken one hand at a time off the bus that owns them.
    pub(crate) fn new(
        stream: Stream,
        dispositions: DispositionsTx,
        narration: NarrationTx,
    ) -> Self {
        Self {
            stream,
            dispositions,
            narration,
        }
    }

    /// Spawn the transcript's drain loop over these lanes, drawing on `renderer`
    /// and folding each completed call's usage into `usage`, until `stop` is set.
    ///
    /// The subscriptions are taken in one fixed order, and the event lane last: a
    /// producer that waits on the event lane's subscriber then knows every lane of this
    /// drain is live, so the record that closes a streamed block — and the warning
    /// narrated beside it — never lands in a lane set that would miss it.
    pub(crate) fn spawn<RU, R>(
        self,
        runtime: &RU,
        renderer: Arc<std::sync::Mutex<R>>,
        usage: UsageSink,
        stop: Arc<AtomicBool>,
        frames: FrameSink,
    ) -> tokio::task::JoinHandle<()>
    where
        RU: CoreRuntime + RuntimeAccess,
        R: UiRenderer + Send + 'static,
    {
        runtime.spawn(async move {
            let mut text_rx = self.stream.subscribe_text();
            let mut disposition_rx = self.dispositions.subscribe();
            let mut narration_rx = self.narration.subscribe();
            let mut stream_rx = self.stream.subscribe();
            let mut tick = tokio::time::interval(std::time::Duration::from_millis(16));
            loop {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                tokio::select! {
                    Ok(record) = stream_rx.recv() => {
                        // The text lane drains before the record that woke this arm:
                        // a chunk folded after the record closing its block would
                        // open a second block for the answer it belongs to.
                        drain_transcript_text(&mut text_rx, &renderer, &frames);
                        fold_usage(&usage, &record);
                        draw_transcript_record(&renderer, &frames, &record);
                    }
                    Ok(record) = text_rx.recv() => {
                        draw_transcript_record(&renderer, &frames, &record);
                    }
                    Ok(permission) = disposition_rx.recv() => {
                        draw_permission_lane(&mut disposition_rx, permission, |record| {
                            draw_transcript_record(&renderer, &frames, record);
                        });
                    }
                    Ok(event) = narration_rx.recv() => {
                        // No row, and no fold: the one narration a turn owes a surface
                        // is the warning its status line marks, and that line exists
                        // only where a sink is bound.
                        post_warning(&frames, &event);
                    }
                    _ = tick.tick() => {
                        if let Ok(mut guard) = renderer.lock() {
                            guard.tick();
                        }
                    }
                }
            }
        })
    }
}

// endregion: --- Transcript drain

// region:    --- Transcript support

/// Fold one record's usage into the turn's sink, when the record completes a call.
#[cfg(feature = "tty")]
fn fold_usage(usage: &UsageSink, record: &SessionRecord) {
    let Some(call) = record_usage(record) else {
        return;
    };
    if let Ok(mut guard) = usage.lock() {
        guard.push(call);
    }
}

/// Draw one record on the transcript renderer, and hand the rows it grew to the
/// loop.
///
/// The draw and the answer are one step: a row that landed is a row the surface
/// owes, and nothing between the fold and the sink decides what a row says.
#[cfg(feature = "tty")]
fn draw_transcript_record<R: UiRenderer>(
    renderer: &Arc<std::sync::Mutex<R>>,
    frames: &FrameSink,
    record: &SessionRecord,
) {
    let Ok(mut guard) = renderer.lock() else {
        return;
    };
    guard.draw(RenderInput::Record(record));
    if let Some(rows) = guard.stream() {
        post_frame(frames, rows);
    }
}

/// Hand one streamed answer to the loop, when a sink is bound.
///
/// The answer is the drawer's and the posting is the loop's own vocabulary, so
/// the two meet here: the finished rows the loop prints and the open tail it keeps
/// live ride one posting, and an answer holding no row costs the loop no paint.
#[cfg(feature = "tty")]
fn post_frame(frames: &FrameSink, rows: StreamedRows) {
    let Some(frames) = frames else {
        return;
    };
    if rows.is_empty() {
        return;
    }
    if frames.send(LoopPosting::Frame(rows)).is_err() {
        log::debug!("the loop is gone: the streamed rows reached no one");
    }
}

/// Hand one narrated warning to the loop, when a sink is bound.
///
/// A warning is transient footer state: the loop marks its status line with it while it
/// shows and paints no row, so a resumed session replays none. Nothing else on the
/// narration lane is a surface's to carry — a system line is transcript content and
/// arrives as a record, and a turn error is the settle's own report.
#[cfg(feature = "tty")]
fn post_warning(frames: &FrameSink, event: &NarrationEvent) {
    let Some(frames) = frames else {
        return;
    };
    let NarrationEvent::SystemMessage {
        kind: NoticeKind::Warning,
        text,
    } = event
    else {
        return;
    };
    if frames.send(LoopPosting::Warning(text.clone())).is_err() {
        log::debug!("the loop is gone: the warning reached no one");
    }
}

/// Fold every chunk the text lane already holds, oldest first.
#[cfg(feature = "tty")]
fn drain_transcript_text<R: UiRenderer>(
    rx: &mut Subscription<SessionRecord>,
    renderer: &Arc<std::sync::Mutex<R>>,
    frames: &FrameSink,
) {
    while let Ok(record) = rx.try_recv() {
        draw_transcript_record(renderer, frames, &record);
    }
}

// endregion: --- Transcript support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/mode/drain.rs"]
mod drain_test;

// endregion: --- Tests
