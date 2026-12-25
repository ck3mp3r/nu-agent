//! The closure seam on a session engine: a plugin script's tools run through
//! the declared-command seam, so the engine registers no closure and a call on
//! the closure seam answers the unavailable failure.

use crate::plugin::HostServices;
use crate::tools::closure::ClosureEvaluator;

use super::EmbeddedEngine;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

#[tokio::test]
async fn test_plugin_engine_closure_seam_answers_unavailable_for_a_name() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

    // -- Exec
    let answer = engine.eval_tool("greet", &serde_json::json!({ "x": 1 }));

    // -- Check
    let error = answer
        .err()
        .ok_or("a session engine registers no closure, so the call must fail")?;
    assert!(
        error
            .to_string()
            .contains("no script tool `greet` is registered"),
        "the failure must name the unregistered tool, got: {error}"
    );
    Ok(())
}

// endregion: --- Tests
