use crate::tools::handler::ErrorRecord;
use crate::tools::handler::ToolErrorKind;
use crate::tools::handler::builtin_tool::BuiltinTool;
use crate::tools::handler::nu::NuTool;
use crate::types::ToolResultContent;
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
    let stdout = result
        .as_text()
        .ok_or("a success answer must be one text block")?;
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
    let stdout = result
        .as_text()
        .ok_or("a success answer must be one text block")?;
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

/// A zero exit with output on both streams answers with one text block per
/// stream: stdout first, stderr second.
#[tokio::test]
#[ignore]
async fn nu_success_emits_stdout_and_stderr_blocks() -> Result<()> {
    let cancel = CancelTx::new("test", 8);
    let result = NuTool::execute(
        &serde_json::json!({"command": "print -e \"err-line\"; print \"out-line\""}),
        Path::new("/tmp"),
        &cancel,
    )
    .await
    .map_err(|e| format!("{e:?}"))?;
    let blocks = result.as_content();
    assert_eq!(blocks.len(), 2, "one block per stream, got: {blocks:?}");
    let texts = blocks
        .iter()
        .map(|block| match block {
            ToolResultContent::Text(text) => Some(text.text.as_str()),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()
        .ok_or("both blocks must be text")?;
    assert_eq!(texts[0], "out-line\n", "first block carries stdout");
    assert_eq!(texts[1], "err-line\n", "second block carries stderr");
    Ok(())
}

/// The success face carries no structured block: JSON-looking output stays
/// literal text, and no exit-code block is appended.
#[tokio::test]
#[ignore]
async fn nu_success_blocks_are_all_text() -> Result<()> {
    let cancel = CancelTx::new("test", 8);
    let result = NuTool::execute(
        &serde_json::json!({"command": "print -e \"warn\"; print ('{a: 1} | to json')"}),
        Path::new("/tmp"),
        &cancel,
    )
    .await
    .map_err(|e| format!("{e:?}"))?;
    let blocks = result.as_content();
    assert_eq!(blocks.len(), 2, "one block per stream, got: {blocks:?}");
    assert!(
        blocks
            .iter()
            .all(|block| matches!(block, ToolResultContent::Text(_))),
        "every success block must be text, got: {blocks:?}"
    );
    assert!(
        blocks
            .iter()
            .filter_map(ToolResultContent::as_text)
            .all(|text| !text.contains("Exit code:")),
        "a zero exit appends no exit-code block, got: {blocks:?}"
    );
    Ok(())
}

#[tokio::test]
async fn nu_invalid_command_table() {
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
            .unwrap_err();
        assert_eq!(err.kind, ToolErrorKind::InvalidArgs, "case '{name}': kind");
    }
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
    // An empty result is one empty text block: rig rejects an empty block
    // list but accepts an empty string.
    assert_eq!(result.as_text(), Some(""));
    assert_eq!(result.as_content().len(), 1, "one block for empty output");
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
    let stdout = result
        .as_text()
        .ok_or("a success answer must be one text block")?;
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
/// demotion the policy applied.
#[cfg(unix)]
#[tokio::test]
#[ignore]
async fn nu_spawn_sets_niceness_10() -> Result<()> {
    let cancel = CancelTx::new("test", 8);
    let result = NuTool::execute(
        &serde_json::json!({"command": "^ps -o ni= -p $nu.pid | str trim"}),
        Path::new("/tmp"),
        &cancel,
    )
    .await
    .map_err(|e| format!("{e:?}"))?;
    let stdout = result
        .as_text()
        .ok_or("a success answer must be one text block")?;
    assert_eq!(
        stdout.trim(),
        "10",
        "the nu child must run at niceness 10, got: {stdout:?}"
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

// endregion: --- Test Support
