//! The engine's external call: `^binary` compiles and spawns a real child.
//!
//! The test drives a real process, so it runs only under the integration
//! feature. It mirrors `test/plugin/host/exec.rs`, which is Unix-assumed for the
//! same reason.

use nu_protocol::shell_error::io::ErrorKind;
use nu_protocol::{ShellError, Signals};

use crate::plugin::{EmbeddedEngine, HostServices};

use super::{EngineError, EvalClass};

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

/// An `http get` handler reaches the network: the `http` family resolves the
/// working directory from the engine state alone, so a state that carries no
/// `PWD` fails every request with `$env.PWD not found` before it ever dials.
///
/// The port is one this test bound and released, so nothing listens on it: the
/// request must fail on the connection, never on the cwd and never on the TLS
/// provider. The provider is the engine's own install, process-global and set
/// once at the construction funnel (`nu_command::tls::CRYPTO_PROVIDER`), so this
/// test installs nothing and proves the funnel did.
#[tokio::test]
async fn test_plugin_engine_integration_http_get_reaches_the_connection() -> Result<()> {
    // -- Setup & Fixtures
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        listener.local_addr()?.port()
    };
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    engine
        .eval_script(&format!(
            "def probe [] {{\n    http get --max-time 5sec 'http://127.0.0.1:{port}/probe'\n}}"
        ))
        .await?;

    // -- Exec
    let answer = engine
        .eval_tool("probe", serde_json::json!({}), EvalClass::Tool)
        .await;

    // -- Check
    let Err(error) = answer else {
        return Err(format!("a request to a closed port must fail: {answer:?}").into());
    };
    assert!(
        !error.to_string().to_lowercase().contains("pwd"),
        "the state must carry PWD, so no reader raises the cwd error: {error}"
    );
    assert_connection_failure(&error)
}

// region:    --- Test Support

/// Assert `error` is the failure to reach the port, not a failure to start the
/// request: the engine's own eval wrap around a connection-class shell error.
fn assert_connection_failure(error: &EngineError) -> Result<()> {
    let EngineError::Eval(shell) = error else {
        return Err(format!("a failing eval must keep the engine's own wrap: {error}").into());
    };
    match shell.as_ref() {
        ShellError::Io(io) => assert!(
            matches!(
                io.kind,
                ErrorKind::Std(std::io::ErrorKind::ConnectionRefused, ..)
            ),
            "the request must fail on a refused connection: {io:?}"
        ),
        ShellError::NetworkFailure { msg, .. } => assert!(
            msg.to_lowercase().contains("connection"),
            "the request must fail on the connection: {msg}"
        ),
        other => return Err(format!("the failure must be the connection: {other:?}").into()),
    }
    Ok(())
}

// endregion: --- Test Support
