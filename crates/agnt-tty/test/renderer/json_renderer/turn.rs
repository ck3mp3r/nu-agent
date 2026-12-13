//! The boot, turn, and task-terminal fixtures.

use super::*;

use agnt_kernel::bus::LifecycleEvent;
use agnt_kernel::{SessionRecord, ToolRecord, TurnRecord};

/// WHEN the surface draws the boot datum, THEN the line names the agent and
/// carries the address it answers on.
#[test]
fn json_renderer_draws_the_boot_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"info","event":"boot","agent":"planner","#,
        r#""task_id":null,"tool":null,"outcome":null,"duration_ms":null,"tokens":null,"#,
        r#""summary":null,"content":"http://127.0.0.1:7788"}"#
    );

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
    }

    // -- Check
    assert_eq!(output(bytes)?, format!("{expected}\n"));
    Ok(())
}

/// WHEN the operator passed `-q`, THEN the boot datum draws no line: the log
/// answers to the same override every other line does.
#[test]
fn json_renderer_boot_is_silent_under_quiet() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut quiet = policy(true);
        quiet.quiet = true;
        let mut renderer = renderer(&mut bytes, quiet);
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
    }

    // -- Check
    assert_eq!(output(bytes)?, "");
    Ok(())
}

/// WHEN the turn spine starts a turn for a peer task, THEN the line carries the
/// task and the prompt's head.
#[test]
fn json_renderer_draws_the_turn_started_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"info","event":"turn_started","agent":"planner","#,
        r#""task_id":"task-1","tool":null,"outcome":null,"duration_ms":null,"tokens":null,"#,
        r#""summary":null,"content":"explain the plan"}"#
    );
    let event = LifecycleEvent::TurnStarted {
        prompt: "explain the plan".to_string(),
        task_id: Some("task-1".to_string()),
    };

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(RenderInput::Lifecycle(&event));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN the turn completes, THEN the line carries the turn's own measure and the
/// task the turn answered; the fold keeps no id past that boundary.
#[test]
fn json_renderer_draws_the_turn_completed_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"info","event":"turn_completed","agent":"planner","#,
        r#""task_id":"task-1","tool":null,"outcome":null,"duration_ms":3212,"tokens":null,"#,
        r#""summary":null,"content":null}"#
    );
    let started = LifecycleEvent::TurnStarted {
        prompt: "explain the plan".to_string(),
        task_id: Some("task-1".to_string()),
    };
    let completed = SessionRecord::Turn(TurnRecord::Completed { duration_ms: 3212 });
    let after = SessionRecord::Tool(ToolRecord::Started {
        call: tool_call("edit"),
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(RenderInput::Lifecycle(&started));
        renderer.draw(RenderInput::Record(&completed));
        renderer.draw(RenderInput::Record(&after));
    }

    // -- Check
    let out = output(bytes)?;
    assert_eq!(
        out.lines().nth(2).ok_or("should have a turn line")?,
        expected
    );
    assert_eq!(
        last_line(&out)?,
        concat!(
            r#"{"ts":1734100000000,"level":"info","event":"tool_started","agent":"planner","#,
            r#""task_id":null,"tool":"edit","outcome":null,"duration_ms":null,"tokens":null,"#,
            r#""summary":"{}","content":null}"#
        ),
        "the id the turn answered leaves with the turn"
    );
    Ok(())
}

/// WHEN a peer task ends with its output, THEN the line names the task and
/// carries the output's head.
#[test]
fn json_renderer_draws_the_task_completed_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"info","event":"task_completed","agent":"planner","#,
        r#""task_id":"task-2","tool":null,"outcome":"success","duration_ms":null,"tokens":null,"#,
        r#""summary":null,"content":"done"}"#
    );
    let event = LifecycleEvent::TaskCompleted {
        task_id: "task-2".to_string(),
        output: "done".to_string(),
    };

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(RenderInput::Lifecycle(&event));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN a peer task fails, THEN the line's level is the error and the reason is
/// the event's content.
#[test]
fn json_renderer_draws_the_task_failed_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"error","event":"task_failed","agent":"planner","#,
        r#""task_id":"task-3","tool":null,"outcome":"failed","duration_ms":null,"tokens":null,"#,
        r#""summary":null,"content":"provider refused"}"#
    );
    let event = LifecycleEvent::TaskFailed {
        task_id: "task-3".to_string(),
        error: "provider refused".to_string(),
    };

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(RenderInput::Lifecycle(&event));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}
