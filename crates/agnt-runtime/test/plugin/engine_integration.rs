//! The engine's external call: `^binary` compiles and spawns a real child.
//!
//! The test drives a real process, so it runs only under the integration
//! feature. It mirrors `test/plugin/host/exec.rs`, which is Unix-assumed for the
//! same reason.

use nu_protocol::Signals;

use crate::plugin::{EmbeddedEngine, HostServices};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// `^binary` is a real spawn, not a compile-time promise: the session runs
/// `/bin/sh` and answers the output the child wrote.
///
/// The script pipes the call into `str trim` because a bare external call at the
/// top of a script inherits the host's stdout, exactly as it does in a nushell
/// REPL: only a piped call is captured as the pipeline's value.
///
/// The path is absolute so the test pins the capture, not name resolution: a
/// bare name resolves through the session's seeded `PATH`.
#[tokio::test]
async fn test_plugin_engine_integration_run_external_captures_its_output() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;

    // -- Exec
    let value = engine
        .eval_script("^/bin/sh -c 'printf ran' | str trim")
        .await?;

    // -- Check
    assert_eq!(
        value.as_str()?,
        "ran",
        "the session's external call must answer the child's own output"
    );
    Ok(())
}
