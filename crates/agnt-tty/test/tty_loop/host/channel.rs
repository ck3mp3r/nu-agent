//! The loop's channel end: what the host reports when no message will ever arrive
//! again.

// region:    --- Modules

use crate::tty_loop::effect::LoopFlow;

use super::Result;
use super::fixtures::host;

// endregion: --- Modules

// region:    --- Channel

/// WHEN the channel closes instead of a quit, THEN the host reports it rather
/// than spinning.
#[test]
fn test_host_reports_a_closed_channel() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, _, tx) = host();
    drop(tx);

    // -- Exec
    let outcome = host.run(|_| LoopFlow::Continue);

    // -- Check
    assert!(
        outcome.is_err(),
        "a closed channel ends the loop with a reason"
    );
    Ok(())
}

// endregion: --- Channel
