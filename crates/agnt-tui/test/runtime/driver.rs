//! Test driver for the REAL production render loop.
//!
//! [`RenderLoopDriver`] spawns `run_render_loop` — the same `tokio::select!`
//! loop production runs — against a `TestBackend` terminal and a real [`Bus`],
//! so tests assert coordinator state and rendered frames through the production
//! event routing instead of a synthetic poll-and-drain harness.
//!
//! Determinism contract: the driver yields between scripted sends, so on the
//! current-thread `#[tokio::test]` runtime each event is fully processed by the
//! loop before the next is delivered. `advance_with_frame` additionally settles
//! past the render throttle so a frame lands in the buffer before the loop
//! exits.

use std::time::Duration;

use agnt_runtime::bus::{Bus, ControlCommand, LifecycleEvent};
use agnt_runtime::orchestrator::events::OrchestratorEvent;
use agnt_runtime::protocol::events::{NarrationEvent, PermissionRecord, SessionRecord};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use tokio::sync::mpsc;

use crate::interaction::cancel::CancelController;
use crate::interaction::input::{TerminalEvent, TerminalInput};
use crate::interactive::run_render_loop;
use crate::runtime::RuntimeCoordinator;
use crate::state::AppState;
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::renderer::ItemStatus;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Modules

// The file's tests live beside it: driving the loop and testing it would
// otherwise push one file past the test-file size limit.
#[path = "driver/tests.rs"]
mod tests;

// endregion: --- Modules

// region:    --- Types

/// One scripted input to the render loop: a terminal event or a bus datum.
pub(crate) enum DriveEvent {
    /// Routed through the loop's terminal arm, like a real keypress.
    Key(TerminalEvent),
    /// Published on the bus stream, like a production stage does.
    ///
    /// Boxed because a record is much larger than `TerminalEvent`; clippy's
    /// `large_enum_variant` requires the indirection.
    Record(Box<SessionRecord>),
    /// Published on the bus stream's text lane, like a streaming producer does.
    ///
    /// Boxed for the same reason as `Record`.
    TextRecord(Box<SessionRecord>),
    /// Published on the bus narration channel, like a production stage does.
    Narration(Box<NarrationEvent>),
    /// Published on the bus turn spine, like the turn executor does.
    Lifecycle(Box<LifecycleEvent>),
    /// Published on the bus control channel, like a production stage does.
    ///
    /// Boxed for the same reason as `Record`: the enum stays small.
    Control(Box<ControlCommand>),
    /// Published on the dispositions lane, like a production gate does.
    ///
    /// Boxed for the same reason as `Record`: the enum stays small.
    Permission(Box<PermissionRecord>),
}

/// A cell from the last rendered frame: where it sits, its glyph, and its
/// resolved style.
#[derive(Debug, Clone)]
pub(crate) struct CellProbe {
    pub(crate) position: ratatui::layout::Position,
    pub(crate) symbol: String,
    pub(crate) style: ratatui::style::Style,
}

/// Drives the real production render loop with a `TestBackend` terminal.
pub(crate) struct RenderLoopDriver {
    bus: Bus,
    cancel_controller: CancelController,
    coordinator: RuntimeCoordinator,
    terminal: Terminal<TestBackend>,
    orchestrator_events: Vec<OrchestratorEvent>,
}

// endregion: --- Types

impl RenderLoopDriver {
    /// The render loop's own timer cadence, taken from production so the driver
    /// settles in lockstep with the loop it drives.
    const RENDER_TICK: Duration = crate::interactive::RENDER_TICK;

    /// Bounded budget for `advance_with_frame` to await the loop's render tick.
    /// The loop's own timer starts before the driver's, so two tick periods
    /// guarantee its tick fires and the frame is flushed before the terminal
    /// channel closes.
    const FRAME_BUDGET: Duration = Duration::from_millis(500);

    /// Age the painted-frame clock is wound back by, so the loop's 16 ms frame
    /// throttle is open when a mocked settle paints. The coordinator seeds the
    /// same margin in its constructor.
    const THROTTLE_CLEARANCE: Duration = Duration::from_millis(100);

    /// Yields a burst gets to fold every lane that holds a record. Each wake
    /// folds at least one record, so a handful covers a burst of a few.
    const BURST_SETTLE_YIELDS: usize = 16;

    // region: Constructors

    pub(crate) fn new(columns: u16, rows: u16) -> Self {
        Self {
            bus: Bus::default(),
            cancel_controller: CancelController::default(),
            coordinator: RuntimeCoordinator::new(columns, rows, None),
            terminal: test_terminal(columns, rows),
            orchestrator_events: Vec::new(),
        }
    }

    // endregion: --- Constructors

    // region: Accessors

    pub(crate) fn coordinator(&self) -> &RuntimeCoordinator {
        &self.coordinator
    }

    pub(crate) fn coordinator_mut(&mut self) -> &mut RuntimeCoordinator {
        &mut self.coordinator
    }

    pub(crate) fn state(&self) -> &AppState {
        &self.coordinator.state
    }

    pub(crate) fn orchestrator_events(&self) -> &[OrchestratorEvent] {
        &self.orchestrator_events
    }

    /// Drains the orchestrator events the loop emitted so far.
    pub(crate) fn take_orchestrator_events(&mut self) -> Vec<OrchestratorEvent> {
        std::mem::take(&mut self.orchestrator_events)
    }

    /// Rendered buffer content as plain text, one screen row per line.
    pub(crate) fn buffer_text(&self) -> String {
        let buffer = self.terminal.backend().buffer();
        let mut text = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                text.push_str(buffer[(x, y)].symbol());
            }
            text.push('\n');
        }
        text
    }

    /// Whether the terminal cursor is visible in the last rendered frame.
    pub(crate) fn cursor_visible(&self) -> bool {
        self.terminal.backend().cursor_visible()
    }

    /// The cell at `(x, y)` in the last rendered frame.
    pub(crate) fn cell_at(&self, x: u16, y: u16) -> CellProbe {
        let cell = &self.terminal.backend().buffer()[(x, y)];
        CellProbe {
            position: ratatui::layout::Position { x, y },
            symbol: cell.symbol().to_string(),
            style: cell.style(),
        }
    }

    /// The first cell (if any) whose glyph equals `symbol`, scanning row-major
    /// across the whole rendered buffer.
    pub(crate) fn cell_with_symbol(&self, symbol: &str) -> Option<CellProbe> {
        self.probe_cells(|cell| cell.symbol() == symbol)
    }

    /// The first cell (if any) whose style carries the reversed modifier,
    /// scanning row-major across the whole rendered buffer.
    pub(crate) fn reversed_cell(&self) -> Option<CellProbe> {
        self.probe_cells(|cell| {
            cell.style()
                .add_modifier
                .contains(ratatui::style::Modifier::REVERSED)
        })
    }

    fn probe_cells(&self, matches: impl Fn(&ratatui::buffer::Cell) -> bool) -> Option<CellProbe> {
        let buffer = self.terminal.backend().buffer();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                let cell = &buffer[(x, y)];
                if matches(cell) {
                    return Some(CellProbe {
                        position: ratatui::layout::Position { x, y },
                        symbol: cell.symbol().to_string(),
                        style: cell.style(),
                    });
                }
            }
        }
        None
    }

    /// Returns the first cell (if any) whose style has no explicit background,
    /// scanning row-major across the whole rendered buffer.
    pub(crate) fn first_cell_without_bg(&self) -> Option<(u16, u16)> {
        let buffer = self.terminal.backend().buffer();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                if buffer[(x, y)].style().bg.is_none() {
                    return Some((x, y));
                }
            }
        }
        None
    }

    /// Rendered buffer content within `rect` as plain text, one screen row per
    /// line (rows outside `rect` are omitted).
    pub(crate) fn buffer_text_in_rect(&self, rect: Rect) -> String {
        let buffer = self.terminal.backend().buffer();
        let mut text = String::new();
        for y in rect.y..rect.y.saturating_add(rect.height) {
            for x in rect.x..rect.x.saturating_add(rect.width) {
                text.push_str(buffer[(x, y)].symbol());
            }
            text.push('\n');
        }
        text
    }

    /// The resolved style of the cell at `(x, y)` in the last rendered frame.
    pub(crate) fn cell_style_at(&self, x: u16, y: u16) -> ratatui::style::Style {
        self.terminal.backend().buffer()[(x, y)].style()
    }

    // endregion: --- Accessors

    // region: Commands

    /// Sends the scripted events, lets the real loop process them, and stops
    /// the loop by closing the terminal channel. Coordinator state and the
    /// `TestBackend` buffer are observable afterwards.
    pub(crate) async fn advance(&mut self, events: &[DriveEvent]) -> Result<()> {
        self.run_loop_once(events, None, false).await
    }

    /// Like [`advance`](Self::advance), but awaits the loop's render-timer tick
    /// with a bounded budget so a frame lands in the `TestBackend` buffer
    /// before the loop exits.
    pub(crate) async fn advance_with_frame(&mut self, events: &[DriveEvent]) -> Result<()> {
        self.run_loop_once(events, Some(Self::FRAME_BUDGET), false)
            .await
    }

    /// Publishes the whole script before yielding once, then lets the loop
    /// settle: it wakes with several lanes ready at once, so the loop's own
    /// fold order — never the driver's send order — decides how the records
    /// fold.
    pub(crate) async fn advance_burst(&mut self, events: &[DriveEvent]) -> Result<()> {
        self.run_loop_once(events, None, true).await
    }

    async fn run_loop_once(
        &mut self,
        events: &[DriveEvent],
        settle: Option<Duration>,
        burst: bool,
    ) -> Result<()> {
        // Tokio time is paused for the whole call: the settle below awaits three
        // ticks of the loop's own render interval, and with a paused clock those
        // ticks complete by mocked-time advance instead of real waiting — the
        // same ticks in the same order, milliseconds instead of a tick period
        // per frame. Only tokio timers are mocked; `std::time` readings (the
        // frame throttle) keep their real values.
        pause_time_once();

        let (event_tx, mut event_rx) = mpsc::channel::<OrchestratorEvent>(256);
        let (terminal_tx, terminal_rx) = mpsc::channel::<TerminalInput>(events.len().max(1));
        let (_branch_tx, branch_rx) = mpsc::channel::<()>(8);

        let mut coordinator = std::mem::replace(
            &mut self.coordinator,
            RuntimeCoordinator::new(1, 1, Some(true)),
        );
        let mut terminal = std::mem::replace(&mut self.terminal, test_terminal(1, 1));

        let bus_for_loop = self.bus.clone();
        let cancel_controller = self.cancel_controller.clone();
        let handle = tokio::spawn(async move {
            let mut live = Some(&mut terminal);
            run_render_loop(
                &mut coordinator,
                &cancel_controller,
                event_tx,
                terminal_rx,
                &mut live,
                crate::interactive::RenderLoopChannels {
                    branch_rx: Some(branch_rx),
                    theme_persist_tx: None,
                    stream: bus_for_loop.stream(),
                    narration: bus_for_loop.narration(),
                    control: bus_for_loop.control(),
                    lifecycle: bus_for_loop.lifecycle(),
                    facts: Some(bus_for_loop.facts().subscribe()),
                    dispositions: bus_for_loop.dispositions(),
                },
            )
            .await;
            (coordinator, terminal)
        });

        // Yield once so the spawned loop subscribes to every bus channel
        // before the first scripted send.
        tokio::task::yield_now().await;

        for event in events {
            let delivered = match event {
                DriveEvent::Key(key) => {
                    let input = TerminalInput {
                        event: key.clone(),
                        read_at: std::time::Instant::now(),
                    };
                    terminal_tx.send(input).await.is_ok()
                }
                DriveEvent::Record(record) => self.bus.stream().publish((**record).clone()).is_ok(),
                DriveEvent::TextRecord(record) => {
                    self.bus.stream().publish_text((**record).clone()).is_ok()
                }
                DriveEvent::Narration(event) => {
                    self.bus.narration().publish((**event).clone()).is_ok()
                }
                DriveEvent::Lifecycle(event) => {
                    self.bus.lifecycle().publish((**event).clone()).is_ok()
                }
                DriveEvent::Control(command) => {
                    self.bus.control().publish((**command).clone()).is_ok()
                }
                DriveEvent::Permission(record) => {
                    self.bus.dispositions().publish((**record).clone()).is_ok()
                }
            };
            if !delivered {
                // The loop has exited (for example on quit); later scripted
                // events cannot reach it.
                break;
            }
            // Yield so the loop processes this event before the next scripted
            // send (deterministic on the current-thread test runtime). A burst
            // publishes the whole script first, so this yield goes away.
            if !burst {
                tokio::task::yield_now().await;
            }
        }

        if burst {
            // Every scripted event is already published, so the loop wakes with
            // several lanes ready at once and folds them over the yields below.
            for _ in 0..Self::BURST_SETTLE_YIELDS {
                tokio::task::yield_now().await;
            }
        }

        if let Some(budget) = settle {
            // The loop flushes a pending frame on its render tick. The driver
            // cannot observe a frame while the loop owns the terminal, so await
            // two of the loop's ticks with a bounded budget: the loop's timer
            // starts first, so its tick fires within the first period and the
            // second gives it slack to flush before the terminal channel closes.
            let mut render_tick = tokio::time::interval(Self::RENDER_TICK);
            let _ = tokio::time::timeout(budget, async {
                render_tick.tick().await;
                render_tick.tick().await;
                render_tick.tick().await;
            })
            .await;
        }
        drop(terminal_tx);

        let (coordinator, terminal) = handle
            .await
            .map_err(|error| format!("render loop task failed: {error}"))?;
        self.coordinator = coordinator;
        self.terminal = terminal;
        if settle.is_some() {
            self.paint_settled_frame();
        }
        while let Some(event) = event_rx.recv().await {
            self.orchestrator_events.push(event);
        }
        Ok(())
    }

    /// Paints the frame a mocked settle left pending.
    ///
    /// The loop's frame throttle reads `std::time`, which a paused tokio clock
    /// does not mock. The scripted folds therefore land inside the throttle's
    /// window, so the settle's ticks are throttled and the last frame stays
    /// pending — where in real time the settle's own duration always cleared the
    /// window. Reopening it and painting through the loop's own path yields the
    /// frame the loop's next tick would have painted.
    fn paint_settled_frame(&mut self) {
        self.coordinator.last_render_at = std::time::Instant::now() - Self::THROTTLE_CLEARANCE;
        let mut live = Some(&mut self.terminal);
        let _ = self.coordinator.render_if_needed(&mut live);
    }

    // endregion: --- Commands
}

// region:    --- Support

/// Pauses the loop's clock once per thread, so every `run_loop_once` call runs
/// on mocked time.
///
/// `tokio::time::pause` panics when the clock is already frozen and requires the
/// `current_thread` runtime, so the guard makes the first call the only one and
/// a multi-threaded runtime keeps its real-time settle. A test that already
/// starts paused (`#[tokio::test(start_paused = true)]`) must drive the loop
/// without this driver: its clock is frozen before the first call.
fn pause_time_once() {
    thread_local! {
        static PAUSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    PAUSED.with(|paused| {
        if paused.get() {
            return;
        }
        if tokio::runtime::Handle::current().runtime_flavor()
            == tokio::runtime::RuntimeFlavor::CurrentThread
        {
            tokio::time::pause();
        }
        paused.set(true);
    });
}

fn test_terminal(columns: u16, rows: u16) -> Terminal<TestBackend> {
    match Terminal::new(TestBackend::new(columns, rows)) {
        Ok(terminal) => terminal,
        // TestBackend terminal construction is infallible: the error type is
        // uninhabited.
        Err(never) => match never {},
    }
}

// endregion: --- Support
