//! The thinking clock: the first delta starts it, the settle reads it once, and
//! a second call never inherits the first call's start.

use crate::hook::reasoning_clock::ReasoningClock;
use agnt_kernel::InferenceId;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN a call's first delta arrives, THE clock STARTS at that instant and keeps
/// it through every later delta of the same call.
#[test]
fn test_reasoning_clock_stamps_the_first_delta_only() -> Result<()> {
    // -- Setup & Fixtures
    let clock = ReasoningClock::default();
    let inference = InferenceId::mint();

    // -- Exec
    clock.start(inference);
    std::thread::sleep(std::time::Duration::from_millis(5));
    clock.start(inference);
    let elapsed = clock.take_elapsed(inference);

    // -- Check
    let elapsed = elapsed.ok_or("a started call measures its thinking")?;
    assert!(
        elapsed >= 5,
        "the measure covers the whole stretch, not the last fragment: {elapsed}ms"
    );
    assert!(
        clock.take_elapsed(inference).is_none(),
        "the settle consumes the stamp, so a second read reports nothing"
    );
    Ok(())
}

/// WHEN a call never streamed a delta, THE clock REPORTS nothing — an
/// unmeasured call is not a zero.
#[test]
fn test_reasoning_clock_reports_nothing_for_an_unstarted_call() -> Result<()> {
    // -- Setup & Fixtures
    let clock = ReasoningClock::default();

    // -- Exec
    let elapsed = clock.take_elapsed(InferenceId::mint());

    // -- Check
    assert!(elapsed.is_none());
    Ok(())
}

/// WHEN another call's delta arrives, THE clock REPLACES the stamp, so a settle
/// never measures a different call's thinking.
#[test]
fn test_reasoning_clock_does_not_hand_one_call_another_calls_stamp() -> Result<()> {
    // -- Setup & Fixtures: the first call starts and is never settled.
    let clock = ReasoningClock::default();
    let first = InferenceId::mint();
    let second = InferenceId::mint();
    clock.start(first);

    // -- Exec: the second call starts, then the first one's settle arrives late.
    clock.start(second);
    let first_elapsed = clock.take_elapsed(first);

    // -- Check: the stale settle reads nothing, and the live call keeps its own.
    assert!(first_elapsed.is_none());
    assert!(
        clock.take_elapsed(second).is_some(),
        "the live call's stamp survives the stale read"
    );
    Ok(())
}
