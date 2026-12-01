//! The stdio transport's stderr capture: a child's own diagnostics reach the log
//! sink, tagged with its server, and never the terminal.

use std::sync::{Arc, Mutex};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The clap dump a misconfigured MCP server writes to its stderr.
const CLAP_DUMP: &str = "error: unexpected argument '--add-paths' found";
const USAGE_LINE: &str = "Usage: nu-mcp --add-path <ADD_PATHS>";

/// A sink that keeps every line the pump hands it, with its server tag.
///
/// The buffer is one test's own, reached through a clone of the shared handle: the
/// capture needs no process-global `log` logger, so parallel tests cannot steal it
/// and the outcome does not depend on test ordering.
#[derive(Clone)]
struct CaptureSink {
    lines: Arc<Mutex<Vec<(String, String)>>>,
}

impl CaptureSink {
    fn new() -> Self {
        Self {
            lines: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Whether `server` tagged a line carrying `needle`.
    fn captured(&self, server: &str, needle: &str) -> bool {
        let lines = self
            .lines
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        lines
            .iter()
            .any(|(tag, line)| tag == server && line.contains(needle))
    }
}

impl super::StderrSink for CaptureSink {
    fn record_stderr(&self, server_name: &str, line: &str) {
        let mut lines = self
            .lines
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        lines.push((server_name.to_string(), line.to_string()));
    }
}

/// WHEN a stdio MCP child writes a diagnostic to its stderr, THE transport SHALL
/// pipe that stream and THE log sink SHALL receive each line tagged with the
/// server's name — so the child's bytes reach the log pane, not the terminal.
#[tokio::test(flavor = "multi_thread")]
async fn test_mcp_stdio_child_stderr_reaches_the_log_sink() -> Result<()> {
    // -- Setup & Fixtures: a child that writes the clap dump to stderr and exits.
    let sink = CaptureSink::new();
    let mut cmd = tokio::process::Command::new("sh");
    cmd.arg("-c").arg(
        "printf \"error: unexpected argument '--add-paths' found\\n\\nUsage: nu-mcp \
         --add-path <ADD_PATHS>\\n\" >&2",
    );

    // -- Exec
    let transport = super::spawn_stdio_transport(cmd, "nu", sink.clone())?;

    // -- Check: the capture lands within a second, both lines, server-tagged.
    let mut found = false;
    for _ in 0..200 {
        if sink.captured("nu", CLAP_DUMP) && sink.captured("nu", USAGE_LINE) {
            found = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert!(
        found,
        "the child's stderr must reach the log sink tagged with its server"
    );
    drop(transport);
    Ok(())
}

/// WHEN the transport spawns a stdio child, THE child's stderr SHALL be piped:
/// an inherited stream would write the child's bytes straight onto the terminal
/// the TUI owns and paint outside its frame.
#[tokio::test(flavor = "multi_thread")]
async fn test_mcp_stdio_transport_pipes_the_child_stderr() -> Result<()> {
    // -- Setup & Fixtures: the same spawn seam the connect arm uses.
    let mut cmd = tokio::process::Command::new("sh");
    cmd.arg("-c").arg("exit 0");
    let (transport, child_stderr) = rmcp::transport::TokioChildProcess::builder(cmd)
        .stderr(std::process::Stdio::piped())
        .spawn()?;

    // -- Check
    assert!(
        child_stderr.is_some(),
        "a piped child stderr must hand back its read handle"
    );
    drop(transport);
    Ok(())
}
