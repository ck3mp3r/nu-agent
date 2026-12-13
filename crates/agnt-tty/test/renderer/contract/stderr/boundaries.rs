//! The log's turn and peer-task boundaries.
//!
//! The drawer derives both from lifecycle variants the lane already delivers: the
//! turn opens at `TurnStarted` and closes at the landed turn-end row, and a peer
//! task's section closes at its terminal. Nothing here parses free text — every
//! row matches an enum variant the record carries.

use super::*;

use agnt_kernel::bus::LifecycleEvent;

use crate::renderer::RenderInput;

// region:    --- Tests

/// WHEN the lane delivers `TurnStarted` for a peer task, THEN the block opens with
/// the prompt's own row and the boundary naming that task follows it.
#[test]
fn turn_started_names_the_task_under_the_prompt_row() -> TestResult<()> {
    // -- Exec
    let out = draw_lifecycle(loud(Verbosity::Normal, true), &[turn_started(Some("t-7"))])?;
    let rows: Vec<&str> = out.lines().collect();

    // -- Check
    assert_eq!(
        rows.first().copied(),
        Some("[user] summarise the release notes"),
        "the prompt opens the block: {rows:?}"
    );
    let boundary = rows.get(1).ok_or("the boundary row")?;
    assert!(
        boundary.contains("turn started") && boundary.contains("t-7"),
        "the boundary names the task under the prompt: {rows:?}"
    );
    Ok(())
}

/// WHEN the turn belongs to no peer task, THEN the boundary prints without an
/// attribution rather than inventing one.
#[test]
fn turn_started_without_a_task_names_none() -> TestResult<()> {
    // -- Exec
    let out = draw_lifecycle(loud(Verbosity::Normal, true), &[turn_started(None)])?;

    // -- Check
    assert!(out.contains("turn started"), "the boundary prints: {out:?}");
    assert!(
        !out.contains("task="),
        "no task is named when the record names none: {out:?}"
    );
    Ok(())
}

/// WHEN the lane delivers a peer task's terminal, THEN the section closes with a
/// row naming the task and its outcome.
#[test]
fn task_terminals_close_the_section() -> TestResult<()> {
    // -- Setup & Fixtures: one completed task and one that failed.
    let completed = LifecycleEvent::TaskCompleted {
        task_id: "t-1".to_string(),
        output: "the answer, already streamed".to_string(),
    };
    let failed = LifecycleEvent::TaskFailed {
        task_id: "t-2".to_string(),
        error: "provider refused the call".to_string(),
    };

    // -- Exec
    let out = draw_lifecycle(loud(Verbosity::Normal, true), &[completed, failed])?;
    let rows: Vec<&str> = out.lines().collect();

    // -- Check: one row per terminal, each naming its own task and outcome.
    assert_eq!(rows.len(), 2, "one terminator per task: {rows:?}");
    let done = rows.first().ok_or("the completed row")?;
    assert!(
        done.contains("task completed") && done.contains("t-1"),
        "the completed row names its task: {done:?}"
    );
    assert!(
        !done.contains("the answer, already streamed"),
        "a completed terminal does not reprint the answer: {done:?}"
    );
    let failed_row = rows.get(1).ok_or("the failed row")?;
    assert!(
        failed_row.contains("task failed") && failed_row.contains("t-2"),
        "the failed row names its task: {failed_row:?}"
    );
    assert!(
        failed_row.contains("provider refused the call"),
        "the failure carries its reason: {failed_row:?}"
    );
    Ok(())
}

/// WHEN the lane delivers `TurnCompleted`, THEN it draws no row of its own: the
/// landed turn-end row already closes the block, unchanged.
#[test]
fn turn_completed_leaves_the_landed_turn_end_row_alone() -> TestResult<()> {
    // -- Setup & Fixtures
    let completed = LifecycleEvent::TurnCompleted {
        task_id: Some("t-7".to_string()),
        duration_ms: 1234,
    };

    // -- Exec
    let out = draw_lifecycle(loud(Verbosity::Normal, true), &[completed])?;

    // -- Check
    assert!(
        out.is_empty(),
        "the turn-end row comes from the turn record, not the spine row: {out:?}"
    );
    Ok(())
}

/// WHEN the log runs at every verbosity, THEN the boundaries stream anyway: they
/// are lifecycle rows, not body content. `-q` silences them with everything else.
#[test]
fn boundaries_ride_the_lifecycle_lane_at_every_verbosity() -> TestResult<()> {
    // -- Setup & Fixtures
    let events = [
        turn_started(Some("t-3")),
        LifecycleEvent::TaskCompleted {
            task_id: "t-3".to_string(),
            output: "done".to_string(),
        },
    ];

    // -- Exec & Check: the bodies gate is closed, and every level still prints both.
    for verbosity in [Verbosity::Normal, Verbosity::Verbose, Verbosity::Trace] {
        let out = draw_lifecycle(loud(verbosity, false), &events)?;
        assert!(
            out.contains("turn started") && out.contains("task completed"),
            "the boundaries stream at {verbosity:?} with the bodies gated: {out:?}"
        );
    }
    let quiet = draw_lifecycle(
        UiPolicy {
            quiet: true,
            verbosity: Verbosity::Quiet,
            tier: ContentTier::Bodies,
        },
        &events,
    )?;
    assert!(quiet.is_empty(), "quiet silences the boundaries: {quiet:?}");
    Ok(())
}

/// WHEN a peer task runs end to end, THEN its block reads open → rows → close,
/// with no permission noise between the calls.
#[test]
fn a_peer_task_block_reads_open_rows_close() -> TestResult<()> {
    // -- Setup & Fixtures: the rows one served task publishes, in order.
    let mut bytes = Vec::<u8>::new();
    let call = ToolCall::new(
        "read",
        agnt_runtime::tools::handler::ToolSource::Builtin,
        r#"{"path":"t.rs"}"#,
    );
    let allow = SessionRecord::Permission(PermissionRecord::AutoResolved {
        rule_identity: "tool:read".to_string(),
        action: agnt_kernel::AutoResolution::Allow,
        reason: None,
        call_id: None,
        shows_preview: false,
        preview: None,
    });
    let turn_end = SessionRecord::Turn(TurnRecord::Completed { duration_ms: 12 });
    let terminal = LifecycleEvent::TaskCompleted {
        task_id: "t-9".to_string(),
        output: "done".to_string(),
    };

    // -- Exec
    {
        let mut renderer = StderrUiRenderer::new(
            &mut bytes,
            loud(Verbosity::Normal, true),
            false,
            mocha_theme(),
        );
        renderer.draw(RenderInput::Lifecycle(&turn_started(Some("t-9"))));
        renderer.draw(RenderInput::Record(&SessionRecord::Tool(
            ToolRecord::Started { call: call.clone() },
        )));
        renderer.draw(RenderInput::Record(&allow));
        renderer.draw(RenderInput::Record(&SessionRecord::Tool(
            ToolRecord::Completed {
                call,
                outcome: ToolOutcome::Success {
                    text: "file contents".to_string(),
                },
                elapsed_millis: Some(3),
            },
        )));
        renderer.draw(RenderInput::Record(&turn_end));
        renderer.draw(RenderInput::Lifecycle(&terminal));
        renderer.flush();
    }

    // -- Check: the boundaries bracket the task's own rows, the prompt row opens
    // the block.
    let out = String::from_utf8(bytes)?;
    let rows: Vec<&str> = out.lines().collect();
    let prompt = rows.first().ok_or("the prompt row")?;
    let boundary = rows.get(1).ok_or("the turn-open row")?;
    let last = rows.last().ok_or("the task-terminal row")?;
    assert!(
        prompt.starts_with("[user] "),
        "the block opens on the prompt: {prompt:?}"
    );
    assert!(
        boundary.contains("turn started") && boundary.contains("t-9"),
        "the attribution follows the prompt: {boundary:?}"
    );
    assert!(
        last.contains("task completed") && last.contains("t-9"),
        "the block closes on the task: {last:?}"
    );
    assert!(
        !out.contains("permission auto-resolved"),
        "no permission noise between the calls: {rows:?}"
    );
    assert!(
        rows.iter().any(|row| row.contains("✓ completed (tools=")),
        "the landed turn-end row still closes the turn: {rows:?}"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

type TestResult<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A run with no suppression and the bodies gate set by the caller.
fn loud(verbosity: Verbosity, bodies: bool) -> UiPolicy {
    UiPolicy {
        quiet: false,
        verbosity,
        tier: tier_of(bodies),
    }
}

/// The turn-open record for a peer task, or for no task at all.
fn turn_started(task_id: Option<&str>) -> LifecycleEvent {
    LifecycleEvent::TurnStarted {
        prompt: "summarise the release notes".to_string(),
        task_id: task_id.map(str::to_string),
    }
}

/// Draw `events` as lifecycle data through a plain renderer and answer its
/// output.
fn draw_lifecycle(ui_policy: UiPolicy, events: &[LifecycleEvent]) -> TestResult<String> {
    let mut bytes = Vec::<u8>::new();
    {
        let mut renderer = StderrUiRenderer::new(&mut bytes, ui_policy, false, mocha_theme());
        for event in events {
            renderer.draw(RenderInput::Lifecycle(event));
        }
        renderer.flush();
    }
    Ok(String::from_utf8(bytes)?)
}

// endregion: --- Test Support
