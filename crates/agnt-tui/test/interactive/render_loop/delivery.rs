//! The loop's ending hand on the event channel: a fatal condition the surface
//! reports crosses as the surface's own message and stops the loop, and a
//! surface with no fatal condition sends nothing.

use agnt_runtime::bus::Bus;
use agnt_runtime::orchestrator::events::OrchestratorEvent;
use tokio::sync::mpsc;

use crate::interactive::RenderLoopChannels;
use crate::runtime::RuntimeCoordinator;

use super::delivery::retry_pending_delivery;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The message the surface reports when the session cannot continue.
const FATAL_MESSAGE: &str = "the session's model could not be resolved";

/// A coordinator that has published nothing yet.
fn coordinator() -> RuntimeCoordinator {
    RuntimeCoordinator::new(120, 30, Some(true))
}

/// The loop's channel set over `bus`, with no effect of its own pending.
fn loop_channels(bus: &Bus) -> RenderLoopChannels<'_> {
    RenderLoopChannels {
        branch_rx: None,
        theme_persist_tx: None,
        stream: bus.stream(),
        narration: bus.narration(),
        control: bus.control(),
        lifecycle: bus.lifecycle(),
        facts: None,
        dispositions: bus.dispositions(),
    }
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN the surface reports a fatal condition, THE delivery SHALL send that
/// condition's own message as the event and SHALL stop the loop.
#[test]
fn test_render_loop_delivery_sends_the_fatals_own_message() -> Result<()> {
    // -- Setup & Fixtures
    let bus = Bus::default();
    let mut coordinator = coordinator();
    coordinator.fatal_error = Some(FATAL_MESSAGE.to_string());
    let (event_tx, mut event_rx) = mpsc::channel::<OrchestratorEvent>(8);
    let channels = loop_channels(&bus);

    // -- Exec
    let stopping = retry_pending_delivery(&mut coordinator, &event_tx, &channels);

    // -- Check
    assert!(stopping, "a fatal condition must stop the render loop");
    let sent = event_rx
        .try_recv()
        .map_err(|_| "the fatal condition must reach the event channel")?;
    assert!(
        matches!(&sent, OrchestratorEvent::FatalError(message) if message == FATAL_MESSAGE),
        "the event must carry the surface's own message, unwrapped"
    );
    assert!(
        event_rx.try_recv().is_err(),
        "one delivery must send exactly one event"
    );
    Ok(())
}

/// IF the surface reports no fatal condition, THEN the delivery SHALL send
/// nothing and SHALL report no stop.
#[test]
fn test_render_loop_delivery_sends_nothing_without_a_fatal_condition() -> Result<()> {
    // -- Setup & Fixtures
    let bus = Bus::default();
    let mut coordinator = coordinator();
    let (event_tx, mut event_rx) = mpsc::channel::<OrchestratorEvent>(8);
    let channels = loop_channels(&bus);

    // -- Exec
    let stopping = retry_pending_delivery(&mut coordinator, &event_tx, &channels);

    // -- Check
    assert!(
        !stopping,
        "a surface with no fatal condition must keep the loop live"
    );
    assert!(
        event_rx.try_recv().is_err(),
        "a surface with no fatal condition must send nothing"
    );
    Ok(())
}

// endregion: --- Tests
