//! The drain task the tuiless modes render through.
//!
//! Two loops over the same bus, one per surface's lane set: the standing log's,
//! which folds narration text, and the transcript's, which folds the record
//! stream's own text lane. The mode owns the lifetime — it stops the loop and
//! flushes the renderer when its own work is done.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use agnt_runtime::bus::{DispositionsTx, LifecycleTx, NarrationTx, Stream, Subscription};
use agnt_runtime::conversation::contracts::RuntimeAccess;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::protocol::events::SessionRecord;

use agnt_tty::renderer::{RenderInput, UiRenderer};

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
}

/// Spawn the drain loop over `lanes`, drawing on `renderer` until `stop` is set.
pub(crate) fn spawn_drain<RU, R>(
    runtime: &RU,
    lanes: DrainLanes,
    renderer: Arc<std::sync::Mutex<R>>,
    stop: Arc<AtomicBool>,
) where
    RU: CoreRuntime + RuntimeAccess,
    R: UiRenderer + Send + 'static,
{
    runtime.spawn(async move {
        let mut stream_rx = lanes.stream.subscribe();
        let mut disposition_rx = lanes.dispositions.subscribe();
        let mut narration_rx = lanes.narration.subscribe();
        let mut lifecycle_rx = lanes.lifecycle.subscribe();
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
    });
}

/// Stop the drain after the bounded settle and flush whatever it left buffered.
pub(crate) async fn settle_drain<R>(renderer: &Arc<std::sync::Mutex<R>>, stop: &Arc<AtomicBool>)
where
    R: UiRenderer,
{
    tokio::time::sleep(DRAIN_SETTLE).await;
    stop.store(true, Ordering::SeqCst);
    if let Ok(mut guard) = renderer.lock() {
        guard.flush();
    }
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

/// The lanes the transcript drain subscribes: the record stream's two lanes and
/// the gate beats.
///
/// The transcript folds the streamed text from the record stream's own text
/// lane — the same records the TUI folds — so it reads no narration, and it
/// draws no lifecycle row.
pub(crate) struct TranscriptLanes {
    stream: Stream,
    dispositions: DispositionsTx,
}

impl TranscriptLanes {
    /// The lanes, taken one hand at a time off the bus that owns them.
    pub(crate) fn new(stream: Stream, dispositions: DispositionsTx) -> Self {
        Self {
            stream,
            dispositions,
        }
    }
}

/// Spawn the transcript's drain loop over `lanes`, drawing on `renderer` until
/// `stop` is set.
///
/// The subscriptions are taken in one fixed order, text lane first: a producer
/// that sees the event lane's subscriber knows every lane of this drain is live,
/// so the record that closes a streamed block never lands in a lane set that
/// would miss the block's chunks.
pub(crate) fn spawn_transcript_drain<RU, R>(
    runtime: &RU,
    lanes: TranscriptLanes,
    renderer: Arc<std::sync::Mutex<R>>,
    stop: Arc<AtomicBool>,
) where
    RU: CoreRuntime + RuntimeAccess,
    R: UiRenderer + Send + 'static,
{
    runtime.spawn(async move {
        let mut text_rx = lanes.stream.subscribe_text();
        let mut disposition_rx = lanes.dispositions.subscribe();
        let mut stream_rx = lanes.stream.subscribe();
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
                    drain_transcript_text(&mut text_rx, &renderer);
                    draw_transcript_record(&renderer, &record);
                }
                Ok(record) = text_rx.recv() => {
                    draw_transcript_record(&renderer, &record);
                }
                Ok(permission) = disposition_rx.recv() => {
                    draw_permission_lane(&mut disposition_rx, permission, |record| {
                        draw_transcript_record(&renderer, record);
                    });
                }
                _ = tick.tick() => {
                    if let Ok(mut guard) = renderer.lock() {
                        guard.tick();
                    }
                }
            }
        }
    });
}

// endregion: --- Transcript drain

// region:    --- Transcript support

/// Draw one record on the transcript renderer.
fn draw_transcript_record<R: UiRenderer>(
    renderer: &Arc<std::sync::Mutex<R>>,
    record: &SessionRecord,
) {
    if let Ok(mut guard) = renderer.lock() {
        guard.draw(RenderInput::Record(record));
    }
}

/// Fold every chunk the text lane already holds, oldest first.
fn drain_transcript_text<R: UiRenderer>(
    rx: &mut Subscription<SessionRecord>,
    renderer: &Arc<std::sync::Mutex<R>>,
) {
    while let Ok(record) = rx.try_recv() {
        draw_transcript_record(renderer, &record);
    }
}

// endregion: --- Transcript support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/mode/drain.rs"]
mod drain_test;

// endregion: --- Tests
