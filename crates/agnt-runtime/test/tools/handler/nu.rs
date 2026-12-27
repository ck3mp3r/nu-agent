use crate::tools::handler::ErrorRecord;
use crate::tools::handler::ToolErrorKind;
use crate::tools::handler::builtin_tool::BuiltinTool;
use crate::tools::handler::nu::NuTool;
use crate::types::{ToolOutput, ToolResultContent};
use agnt_kernel::bus::{CancelEvent, CancelTx};
use std::path::Path;
use std::time::Duration;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[tokio::test]
#[ignore]
async fn nu_executes_simple_command() -> Result<()> {
    let cancel = CancelTx::new("test", 8);
    let result = NuTool::execute(
        &serde_json::json!({"command": "echo hello"}),
        Path::new("/tmp"),
        &cancel,
    )
    .await
    .map_err(|e| format!("{e:?}"))?;
    let (stdout, _stderr) = success_streams(&result)?;
    assert!(
        stdout.contains("hello"),
        "captured stdout must reach the model, got: {stdout:?}"
    );
    Ok(())
}

/// A table must render as plain space-separated columns, never as box glyphs:
/// the handler turns nushell's table renderer off before the command runs.
#[tokio::test]
#[ignore]
async fn nu_renders_tables_without_box_glyphs() -> Result<()> {
    let cancel = CancelTx::new("test", 8);
    let result = NuTool::execute(
        &serde_json::json!({"command": "[{name: alpha, size: 1}, {name: beta, size: 2}]"}),
        Path::new("/tmp"),
        &cancel,
    )
    .await
    .map_err(|e| format!("{e:?}"))?;
    let (stdout, _stderr) = success_streams(&result)?;
    for glyph in ['│', '╭', '─'] {
        assert!(
            !stdout.contains(glyph),
            "table output must carry no box glyph {glyph:?}, got: {stdout:?}"
        );
    }
    assert!(
        stdout.contains("alpha") && stdout.contains("beta"),
        "table rows must survive, got: {stdout:?}"
    );
    Ok(())
}

#[tokio::test]
#[ignore]
async fn nu_captures_stdout_and_stderr() -> Result<()> {
    // -- Setup & Fixtures
    let cancel = CancelTx::new("test", 8);

    // -- Exec
    // The command exits non-zero (`error make`), so the captured streams
    // travel as plain text lines on the failure payload.
    let err = NuTool::execute(
        &serde_json::json!({"command": "print \"out\"; error make {msg: \"err\"}"}),
        Path::new("/tmp"),
        &cancel,
    )
    .await
    .err()
    .ok_or("non-zero exit must map to Err")?;

    // -- Check
    let lines = payload_lines(&err)?;
    assert_eq!(
        lines.len(),
        3,
        "stdout, stderr and the exit line must reach the model, got: {lines:?}"
    );
    assert!(
        lines[0].contains("out"),
        "stdout must be the first line, got: {lines:?}"
    );
    assert!(
        lines[1].contains("err"),
        "stderr must follow stdout, got: {lines:?}"
    );
    assert!(
        lines[2].starts_with("Exit code: "),
        "the exit line must come last, got: {lines:?}"
    );
    Ok(())
}

/// A zero exit answers with one JSON block holding both streams and the zero
/// exit, so the recorded result is structured data and the face is derived from
/// it. JSON-looking output the command printed stays literal text inside
/// `stdout`, and no exit line is added: exit 0 is the only shape that reaches
/// this arm.
#[tokio::test]
#[ignore]
async fn nu_success_emits_one_json_block() -> Result<()> {
    // -- Setup & Fixtures
    let cancel = CancelTx::new("test", 8);

    // -- Exec
    let result = NuTool::execute(
        &serde_json::json!({"command": "print -e \"err-line\"; print '{\"a\": 1}'"}),
        Path::new("/tmp"),
        &cancel,
    )
    .await
    .map_err(|e| format!("{e:?}"))?;

    // -- Check
    let payload = result
        .as_json()
        .ok_or("a zero exit must answer with one JSON block")?;
    assert_eq!(
        payload["exit_code"].as_i64(),
        Some(0),
        "zero exit: {payload}"
    );
    assert_eq!(
        payload["stdout"].as_str(),
        Some("{\"a\": 1}\n"),
        "stdout holds what the command printed, JSON text and all"
    );
    assert_eq!(
        payload["stderr"].as_str(),
        Some("err-line\n"),
        "stderr holds what the command wrote to it"
    );
    Ok(())
}

/// The exit-0 face is the streams alone: stdout first, stderr after it when the
/// command wrote one, and never an exit line.
#[test]
fn nu_model_face_table() -> Result<()> {
    // -- Setup & Fixtures
    let cases = vec![
        (
            "both streams",
            "out-line\n",
            "err-line\n",
            "out-line\n\nerr-line\n",
        ),
        ("stderr empty", "out-line\n", "", "out-line\n"),
        ("both empty", "", "", ""),
    ];

    // -- Exec & Check
    for (name, stdout, stderr, expected) in cases {
        let content = success_content(stdout, stderr);
        let face = NuTool::model_face(&content);
        assert_eq!(face, expected, "case '{name}': face");
        assert!(
            !face.contains("Exit code:"),
            "case '{name}': a zero exit carries no exit line, got: {face:?}"
        );
    }
    Ok(())
}

/// A shape the handler never produces falls back to the block face: the check is
/// a parse of the whole payload, never a string search.
#[test]
fn nu_model_face_falls_back_for_a_foreign_shape() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, Vec<ToolResultContent>)> = vec![
        ("plain text", vec![ToolResultContent::text("plain text")]),
        (
            "a stream that is not a string",
            vec![ToolResultContent::json(
                serde_json::json!({"stdout": 1, "stderr": "", "exit_code": 0}),
            )],
        ),
        (
            "a non-zero exit in the success payload",
            vec![ToolResultContent::json(serde_json::json!({
                "stdout": "out-line\n",
                "stderr": "",
                "exit_code": 3
            }))],
        ),
        (
            "a missing field",
            vec![ToolResultContent::json(
                serde_json::json!({"stdout": "out-line\n"}),
            )],
        ),
    ];

    // -- Exec & Check
    for (name, content) in cases {
        let face = NuTool::model_face(&content);
        assert_eq!(
            face,
            crate::tools::limits::blocks_face(&content).unwrap_or_default(),
            "case '{name}': an unknown shape must fall back to the block face"
        );
    }
    Ok(())
}

#[tokio::test]
async fn nu_invalid_command_table() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, serde_json::Value)> = vec![
        ("missing command", serde_json::json!({})),
        ("non-string command", serde_json::json!({"command": 42})),
    ];

    // -- Exec & Check
    let cancel = CancelTx::new("test", 8);
    for (name, args) in cases {
        let err = NuTool::execute(&args, Path::new("/tmp"), &cancel)
            .await
            .err()
            .ok_or("an invalid command argument must fail")?;
        assert_eq!(err.kind, ToolErrorKind::InvalidArgs, "case '{name}': kind");
    }
    Ok(())
}

/// A non-zero nu exit must keep the failed disposition and hand the model
/// plain text: kind `Other`, the exit sentence byte-identical, and a payload
/// that is one string per output line — stdout (even when empty), stderr when
/// the command wrote one, and the exit line last. The producer owns the failure
/// state, so no consumer sniffs the text.
#[tokio::test]
#[ignore]
async fn nu_nonzero_exit_preserved() -> Result<()> {
    // -- Setup & Fixtures
    let cancel = CancelTx::new("test", 8);

    // -- Exec
    let err = NuTool::execute(
        &serde_json::json!({"command": "exit 3"}),
        Path::new("/tmp"),
        &cancel,
    )
    .await
    .err()
    .ok_or("non-zero exit must map to Err")?;

    // -- Check
    assert_eq!(err.kind, ToolErrorKind::Other, "failure kind: {err:?}");
    assert_eq!(err.message, "command exited with code 3");
    let lines = payload_lines(&err)?;
    assert_eq!(
        lines,
        ["", "Exit code: 3"],
        "an empty stdout keeps its slot; empty stderr adds no line"
    );
    Ok(())
}

#[tokio::test]
#[ignore]
async fn nu_empty_output_handled() -> Result<()> {
    let cancel = CancelTx::new("test", 8);
    let result = NuTool::execute(
        &serde_json::json!({"command": "null"}),
        Path::new("/tmp"),
        &cancel,
    )
    .await
    .map_err(|e| format!("{e:?}"))?;
    // An empty result is one JSON block holding two empty streams, and its face
    // is empty: rig rejects an empty block list but accepts an empty string.
    let (stdout, stderr) = success_streams(&result)?;
    assert_eq!((stdout.as_str(), stderr.as_str()), ("", ""));
    assert_eq!(
        NuTool::model_face(result.as_content()),
        "",
        "an empty result carries an empty face"
    );
    Ok(())
}

#[tokio::test]
#[ignore]
async fn nu_handles_large_output_without_deadlock() -> Result<()> {
    let cancel = CancelTx::new("test", 8);
    // Generate ~100KB of output — exceeds typical 64KB pipe buffer
    let result = NuTool::execute(
        &serde_json::json!({"command": "1..10000 | each { |_| 'xxxxxxxxxxxxxxxxxxxx' } | str join (char newline)"}),
        Path::new("/tmp"),
        &cancel,
    )
    .await
    .map_err(|e| format!("{e:?}"))?;
    let (stdout, _stderr) = success_streams(&result)?;
    assert!(
        stdout.len() > 64_000,
        "expected >64KB output, got {} bytes",
        stdout.len()
    );
    Ok(())
}

#[tokio::test]
#[ignore]
async fn nu_timeout_kills_process_and_returns_error() -> Result<()> {
    let cancel = CancelTx::new("test", 8);
    let start = std::time::Instant::now();
    let result = NuTool::execute(
        &serde_json::json!({"command": "sleep 2sec", "timeout_seconds": 1}),
        Path::new("/tmp"),
        &cancel,
    )
    .await;
    let elapsed = start.elapsed();
    assert!(elapsed < Duration::from_secs(5));
    assert!(result.is_err());
    let err = result.err().ok_or("a timeout must return an error")?;
    assert!(err.message.contains("timed out"));
    // The wall clock stopped the call before it produced a result: the error
    // carries the not-run kind, so the live row finishes ⊘ like the replayed.
    assert_eq!(err.kind, ToolErrorKind::Cancelled, "timeout kind: {err:?}");
    assert!(
        err.details.is_none(),
        "a timeout carries no output payload: {err:?}"
    );
    Ok(())
}

/// The tool child must run below the agent: `nu` reports its own niceness, and
/// the process-group wrapper (`nice`) execs it in place, so the report is the
/// demotion the policy applied. `nice -n` adds to the invoking niceness, so the
/// child sits `CHILD_NICENESS` above this process's own niceness.
///
/// The OS caps niceness (20 on macOS, 19 on other unix targets). When the
/// requested demotion would cross that cap the child clamps, so the property is
/// untestable on this host and the test skips.
#[cfg(unix)]
#[tokio::test]
#[ignore]
async fn nu_spawn_sets_niceness_10() -> Result<()> {
    let parent_niceness = match parent_niceness() {
        Some(niceness) => niceness,
        None => {
            eprintln!("skipping: this process's niceness cannot be read");
            return Ok(());
        }
    };
    let demotion = crate::child_priority::CHILD_NICENESS;
    let os_max_niceness = if cfg!(target_os = "macos") { 20 } else { 19 };
    if parent_niceness + demotion > os_max_niceness {
        eprintln!(
            "skipping: niceness {parent_niceness} + {demotion} exceeds the OS cap \
             {os_max_niceness}"
        );
        return Ok(());
    }
    let cancel = CancelTx::new("test", 8);
    let result = NuTool::execute(
        &serde_json::json!({"command": "^ps -o ni= -p $nu.pid | str trim"}),
        Path::new("/tmp"),
        &cancel,
    )
    .await
    .map_err(|e| format!("{e:?}"))?;
    let (stdout, _stderr) = success_streams(&result)?;
    let expected = (parent_niceness + demotion).to_string();
    assert_eq!(
        stdout.trim(),
        expected,
        "the nu child must run {demotion} below the invoking niceness {parent_niceness}, got: {stdout:?}"
    );
    Ok(())
}

#[tokio::test]
#[ignore]
async fn nu_cancellation_kills_process_quickly() -> Result<()> {
    let cancel = CancelTx::new("test", 8);
    let cancel2 = cancel.clone();
    let handle = tokio::spawn(async move {
        // Publish once the tool has subscribed to the cancel channel: a
        // broadcast send succeeds only when a receiver is live. Bounded so a
        // missed subscription cannot hang the test.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        loop {
            if cancel2.send(CancelEvent::Requested).await.is_ok() {
                break;
            }
            if tokio::time::Instant::now() >= deadline {
                break;
            }
            tokio::task::yield_now().await;
        }
    });
    let start = std::time::Instant::now();
    let result = NuTool::execute(
        &serde_json::json!({"command": "sleep 2sec"}),
        Path::new("/tmp"),
        &cancel,
    )
    .await;
    handle.await?;
    let elapsed = start.elapsed();
    assert!(elapsed < Duration::from_secs(5));
    let err = result.err().ok_or("a cancel must return an error")?;
    assert!(err.message.contains("cancelled"));
    // The turn's cancel stopped the call before it produced a result: the same
    // not-run kind the timeout arm carries, so both rehydrate and render ⊘.
    assert_eq!(err.kind, ToolErrorKind::Cancelled, "cancel kind: {err:?}");
    Ok(())
}

// region:    --- Test Support

/// The failure payload's text lines, in order. Every element must be a string,
/// so a JSON envelope fails here instead of reaching the model.
fn payload_lines(record: &ErrorRecord) -> Result<Vec<String>> {
    let details = record
        .details
        .as_ref()
        .ok_or("failure must carry a payload")?;
    let elements = details
        .as_array()
        .ok_or_else(|| format!("payload must be an array of strings, got: {details}"))?;
    let mut lines = Vec::with_capacity(elements.len());
    for element in elements {
        let line = element
            .as_str()
            .ok_or_else(|| format!("payload element must be a string, got: {element}"))?;
        lines.push(line.to_string());
    }
    Ok(lines)
}

/// The zero-exit payload's two streams, read from its one JSON block. A text
/// answer or a several-block answer fails the test that asks.
fn success_streams(result: &ToolOutput) -> Result<(String, String)> {
    let payload = result
        .as_json()
        .ok_or("a zero exit must answer with one JSON block")?;
    assert_eq!(
        payload["exit_code"].as_i64(),
        Some(0),
        "a zero exit must report exit_code 0, got: {payload}"
    );
    let stdout = payload["stdout"]
        .as_str()
        .ok_or_else(|| format!("payload must carry a string stdout, got: {payload}"))?;
    let stderr = payload["stderr"]
        .as_str()
        .ok_or_else(|| format!("payload must carry a string stderr, got: {payload}"))?;
    Ok((stdout.to_string(), stderr.to_string()))
}

/// This process's niceness, or `None` when `ps` cannot report it.
#[cfg(unix)]
fn parent_niceness() -> Option<i32> {
    let pid = std::process::id().to_string();
    let output = std::process::Command::new("ps")
        .args(["-o", "ni=", "-p", &pid])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}

/// The one JSON block the exit-0 arm answers with, built from the two streams
/// the handler captured.
fn success_content(stdout: &str, stderr: &str) -> Vec<ToolResultContent> {
    vec![ToolResultContent::json(serde_json::json!({
        "stdout": stdout,
        "stderr": stderr,
        "exit_code": 0
    }))]
}

// endregion: --- Test Support
