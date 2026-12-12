//! The tool clock: the started record starts it, the settle reads it once, and
//! a second call never inherits the first call's start.

use crate::hook::tool_clock::ToolClock;
use agnt_kernel::ToolCallId;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN a call's started record is published, THE clock STARTS at that instant
/// and keeps it through a repeated start of the same call.
#[test]
fn test_tool_clock_stamps_the_first_start_only() -> Result<()> {
    // -- Setup & Fixtures
    let clock = ToolClock::default();
    let call = ToolCallId::new("nu", r#"{"command":"ls"}"#);

    // -- Exec
    clock.start(&call);
    std::thread::sleep(std::time::Duration::from_millis(5));
    clock.start(&call);
    let elapsed = clock.take(&call);

    // -- Check
    let elapsed = elapsed.ok_or("a started call measures its run")?;
    assert!(
        elapsed >= 5,
        "the measure covers the whole call, not the last record: {elapsed}ms"
    );
    assert!(
        clock.take(&call).is_none(),
        "the settle consumes the stamp, so a second read reports nothing"
    );
    Ok(())
}

/// WHEN a call never started a clock, THE clock REPORTS nothing — an unmeasured
/// call is not a zero.
#[test]
fn test_tool_clock_reports_nothing_for_an_unstarted_call() -> Result<()> {
    // -- Setup & Fixtures
    let clock = ToolClock::default();

    // -- Exec
    let elapsed = clock.take(&ToolCallId::new("nu", r#"{"command":"ls"}"#));

    // -- Check
    assert!(elapsed.is_none());
    Ok(())
}

/// WHEN two calls interleave, THE clock REPLACES the stamp, so a settle never
/// measures a different call's run.
#[test]
fn test_tool_clock_does_not_hand_one_call_another_calls_stamp() -> Result<()> {
    // -- Setup & Fixtures: the first call starts and is never settled.
    let clock = ToolClock::default();
    let first = ToolCallId::new("nu", r#"{"command":"ls"}"#);
    let second = ToolCallId::new("nu", r#"{"command":"echo hi"}"#);
    clock.start(&first);

    // -- Exec: the second call starts, then the first one's settle arrives late.
    clock.start(&second);
    let first_elapsed = clock.take(&first);

    // -- Check: the stale settle reads nothing, and the live call keeps its own.
    assert!(first_elapsed.is_none());
    assert!(
        clock.take(&second).is_some(),
        "the live call's stamp survives the stale read"
    );
    Ok(())
}

/// WHEN two identical calls interleave, THE slot keeps one stamp: the first
/// settle takes it and the second reports nothing — never a forged value.
#[test]
fn test_tool_clock_reports_nothing_for_the_displaced_identical_call() -> Result<()> {
    // -- Setup & Fixtures: the same name and arguments twice, which is one id.
    let clock = ToolClock::default();
    let call = ToolCallId::new("nu", r#"{"command":"ls"}"#);
    let same = ToolCallId::new("nu", r#"{"command":"ls"}"#);

    // -- Exec & Check: the first settle measures, the second reports nothing.
    clock.start(&call);
    clock.start(&same);
    assert!(clock.take(&call).is_some());
    assert!(clock.take(&same).is_none());
    Ok(())
}
