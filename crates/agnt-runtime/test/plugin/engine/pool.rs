//! The blocking-pool bridge: the engine's eval is synchronous, and the host
//! face moves it off the runtime thread.

use std::time::Duration;

use crate::plugin::HostServices;

use super::EmbeddedEngine;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// The engine's eval is synchronous; its host face moves the sync eval onto the
/// blocking pool. On a single-threaded runtime the timer can only fire while the
/// eval is in flight if the eval is not occupying the runtime thread, so the
/// timer winning the race is the evidence that the eval rode the pool.
#[tokio::test(flavor = "current_thread")]
async fn test_plugin_engine_eval_script_rides_the_blocking_pool() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;
    let mut eval = Box::pin(engine.eval_script("sleep 200ms; 'done'"));
    let timer = tokio::time::sleep(Duration::from_millis(20));
    tokio::pin!(timer);

    // -- Exec
    tokio::select! {
        () = &mut timer => {}
        finished = &mut eval => {
            return Err(format!(
                "the eval answered before the timer, so it ran on the runtime thread: {finished:?}"
            )
            .into());
        }
    }
    let value = eval.await?;

    // -- Check
    assert_eq!(value.as_str()?, "done");
    Ok(())
}

// endregion: --- Tests
