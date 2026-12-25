//! The herdr reports the plugin's handlers issue: the herdr binary is a stub
//! that records the argv of every call, so each test reads the command line the
//! plugin built. Rex writes to `/dev/tty`, which a test process has no claim on,
//! so its side is pinned where the marker guard makes it a no-op and where the
//! herdr argv shows what the handlers do not send.

use serde_json::json;

use crate::plugin::events::{LifecycleContext, LifecycleEvent, LifecycleHandler};

use super::super::support::Result;
use super::fixtures::{Session, handler, missing_binary, pane_marker, rex_absent, turn, words};

// region:    --- Constants

/// The floor of a nanosecond-scale sequence: herdr already accepted epoch
/// nanosecond sequences for the source, so a report below this is stale.
const NS_FLOOR: i64 = 1_000_000_000_000_000_000;

// endregion: --- Constants

// region:    --- Tests

/// WHEN a turn starts, THEN THE handler SHALL report the working state and the
/// flattened prompt to herdr, the argv the Nushell plugin issues.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_terminal_report_turn_started_reports_to_herdr() -> Result<()> {
    // -- Setup & Fixtures
    let session = Session::with_stub(Some("pane-7"))?;
    let handlers = session.handlers()?;
    let context = turn("  remember    the\tmilk\nplease  ");

    // -- Exec
    handlers
        .dispatch(LifecycleEvent::TurnStarted, &context)
        .await;

    // -- Check
    let report = session.report()?;
    let argv = words(&report);
    assert_eq!(
        argv.get(..10),
        Some(
            [
                "pane",
                "report-agent",
                "pane-7",
                "--source",
                "nu-agent",
                "--agent",
                "nu-a",
                "--state",
                "working",
                "--seq",
            ]
            .as_slice()
        ),
        "the report must name the pane, the source, the agent and the state"
    );
    let seq = argv
        .get(10)
        .ok_or_else(|| format!("the report must carry its sequence, got {argv:?}"))?;
    assert!(
        seq.parse::<i64>().is_ok(),
        "the sequence must be an integer, got {seq}"
    );
    assert_eq!(
        argv.get(11..),
        Some(["--message", "remember the milk please"].as_slice()),
        "the message must be the prompt flattened onto one line"
    );
    Ok(())
}

/// WHEN the prompt runs past the herdr limit, THEN THE message SHALL be the first
/// 79 characters of the flattened text.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_terminal_report_message_stops_at_79_characters() -> Result<()> {
    // -- Setup & Fixtures
    let session = Session::with_stub(Some("pane-7"))?;
    let handlers = session.handlers()?;
    let context = turn(&"x".repeat(120));

    // -- Exec
    handlers
        .dispatch(LifecycleEvent::TurnStarted, &context)
        .await;

    // -- Check
    let report = session.report()?;
    assert_eq!(
        report.last().map(String::as_str),
        Some("x".repeat(79).as_str()),
        "the message must stop at 79 characters, got {report:?}"
    );
    Ok(())
}

/// WHEN the agent stops, THEN THE handler SHALL release the pane under the label
/// carrying the agent the session ran as.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_terminal_report_agent_stopped_releases_the_pane() -> Result<()> {
    // -- Setup & Fixtures
    let session = Session::with_stub(Some("pane-7"))?;
    let handlers = session.handlers()?;
    let context = LifecycleContext {
        agent: Some("developer".to_string()),
        ..LifecycleContext::default()
    };

    // -- Exec
    handlers
        .dispatch(LifecycleEvent::AgentStopped, &context)
        .await;

    // -- Check
    let report = session.report()?;
    assert_eq!(
        words(&report),
        [
            "pane",
            "release-agent",
            "pane-7",
            "--source",
            "nu-agent",
            "--agent",
            "nu-a: developer",
        ],
        "the release must name the pane and the label of the agent that ran"
    );
    Ok(())
}

/// WHEN a permission request arrives, THEN THE herdr report SHALL carry the
/// blocked state and no message: the prompt travels to Rex alone.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_terminal_report_permission_requested_reports_blocked() -> Result<()> {
    // -- Setup & Fixtures
    let session = Session::with_stub(Some("pane-7"))?;
    let handlers = session.handlers()?;
    let context = turn("run the tests");

    // -- Exec
    handlers
        .dispatch(LifecycleEvent::PermissionRequested, &context)
        .await;

    // -- Check
    let report = session.report()?;
    let argv = words(&report);
    assert_eq!(
        argv.get(..9),
        Some(
            [
                "pane",
                "report-agent",
                "pane-7",
                "--source",
                "nu-agent",
                "--agent",
                "nu-a",
                "--state",
                "blocked",
            ]
            .as_slice()
        ),
        "the report must carry the blocked state"
    );
    assert_eq!(
        argv.len(),
        11,
        "the prompt must not reach herdr on a permission request, got {argv:?}"
    );
    Ok(())
}

/// WHEN a permission request resolves without asking, THEN THE herdr report SHALL
/// carry the working state and no message, whatever the payload says.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_terminal_report_auto_resolved_reports_working() -> Result<()> {
    // -- Setup & Fixtures
    let session = Session::with_stub(Some("pane-7"))?;
    let handlers = session.handlers()?;
    let context = LifecycleContext {
        payload: json!({ "action": "allow_rule" }),
        ..LifecycleContext::default()
    };

    // -- Exec
    handlers
        .dispatch(LifecycleEvent::PermissionAutoResolved, &context)
        .await;

    // -- Check
    let report = session.report()?;
    let argv = words(&report);
    assert_eq!(
        argv.get(7..10),
        Some(["--state", "working", "--seq"].as_slice()),
        "the report must carry the working state"
    );
    assert_eq!(
        argv.len(),
        11,
        "the auto-resolved sentence belongs to Rex alone, got {argv:?}"
    );
    Ok(())
}

/// WHEN an ignored decision fires, THEN THE empty handler SHALL run no report at
/// all: the markers are set, so a call would have reached the stub.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_terminal_report_ignored_decision_reports_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let session = Session::with_stub(Some("pane-7"))?;
    let handlers = session.handlers()?;
    let context = turn("run the tests");

    // -- Exec
    handlers
        .dispatch(LifecycleEvent::PermissionDecisionIgnored, &context)
        .await;

    // -- Check
    assert!(
        session.reported_nothing()?,
        "an ignored decision must reach neither herdr nor Rex"
    );
    Ok(())
}

/// WHEN a pane marker is absent, THEN THE guard SHALL exit before the binary
/// runs, so the stub records nothing.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_terminal_report_absent_marker_reports_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let session = Session::with_stub(None)?;
    let handlers = session.handlers()?;
    let context = turn("run the tests");

    // -- Exec
    handlers
        .dispatch(LifecycleEvent::TurnStarted, &context)
        .await;

    // -- Check
    assert!(
        session.reported_nothing()?,
        "a host that names no pane must receive no report"
    );
    Ok(())
}

/// WHEN the herdr binary is missing, THEN THE handler SHALL still answer: a turn
/// never depends on the terminal understanding the report.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_terminal_report_missing_binary_leaves_the_turn_intact() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let _pane = pane_marker("pane-7");
    let _bin = missing_binary(&temp);
    let _rex = rex_absent();
    let handler = handler(&temp)?;
    let context = turn("run the tests");

    // -- Exec
    let answer = handler.notify(LifecycleEvent::TurnStarted, &context).await;

    // -- Check
    assert!(
        answer.is_ok(),
        "a missing herdr must not turn into a handler failure, got {answer:?}"
    );
    Ok(())
}

/// WHEN two handlers run in one process, THEN THE reports SHALL carry a
/// nanosecond-scale sequence, the second higher than the first: herdr ignores a
/// report whose sequence is not higher than the last it accepted from the source.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_terminal_report_seq_is_ns_scale_and_increases() -> Result<()> {
    // -- Setup & Fixtures
    let session = Session::with_stub(Some("pane-7"))?;
    let handlers = session.handlers()?;
    let context = turn("run the tests");

    // -- Exec
    handlers
        .dispatch(LifecycleEvent::TurnStarted, &context)
        .await;
    handlers
        .dispatch(LifecycleEvent::TurnCompleted, &context)
        .await;

    // -- Check
    let reports = session.reports()?;
    let seqs = reports
        .iter()
        .map(|report| seq_of(report))
        .collect::<Result<Vec<i64>>>()?;
    assert_eq!(
        seqs.len(),
        2,
        "each event must report once, got {reports:?}"
    );
    for seq in &seqs {
        assert!(
            *seq > NS_FLOOR,
            "the sequence must be on the nanosecond scale, got {seq}"
        );
    }
    assert!(
        seqs[1] > seqs[0],
        "the second report must carry a higher sequence, got {seqs:?}"
    );
    Ok(())
}

/// WHEN the herdr stub drops a non-increasing sequence, THEN THE plugin's
/// reports over several evals in one process SHALL hold no dropped report.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_terminal_report_herdr_stub_rejects_no_report() -> Result<()> {
    // -- Setup & Fixtures
    let session = Session::with_monotonic_stub(Some("pane-7"))?;
    let handlers = session.handlers()?;
    let context = turn("run the tests");

    // -- Exec
    handlers
        .dispatch(LifecycleEvent::TurnStarted, &context)
        .await;
    handlers
        .dispatch(LifecycleEvent::PermissionRequested, &context)
        .await;
    handlers
        .dispatch(LifecycleEvent::TurnCompleted, &context)
        .await;

    // -- Check
    let reports = session.reports()?;
    assert_eq!(
        reports.len(),
        3,
        "herdr must accept every report, got {reports:?}"
    );
    let log = session.log_text()?;
    assert!(
        !log.contains("DROPPED"),
        "herdr must drop no report, got {log:?}"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Support

/// The sequence a recorded herdr call carries, the word after its `--seq` flag.
#[cfg(unix)]
fn seq_of(argv: &[String]) -> Result<i64> {
    let at = argv
        .iter()
        .position(|word| word == "--seq")
        .ok_or_else(|| format!("the call must carry a sequence, got {argv:?}"))?;
    let word = argv
        .get(at + 1)
        .ok_or_else(|| format!("the `--seq` flag must carry a value, got {argv:?}"))?;
    word.parse::<i64>()
        .map_err(|err| format!("the sequence must be an integer, got {word}: {err}").into())
}

// endregion: --- Support
