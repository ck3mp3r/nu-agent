//! The tool-call and assistant-message fixtures.

use super::*;

use agnt_kernel::bus::NarrationEvent;
use agnt_kernel::{
    ErrorRecord, InferenceRecord, SessionRecord, ToolErrorKind, ToolOutcome, ToolRecord, Usage,
};

/// WHEN a call is dispatched, THEN the line names the tool and the task the turn
/// answers, and carries no outcome yet.
#[test]
fn json_renderer_draws_the_tool_started_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"info","event":"tool_started","agent":"planner","#,
        r#""task_id":"task-1","tool":"edit","outcome":null,"duration_ms":null,"tokens":null,"#,
        r#""summary":"{}","content":null}"#
    );
    let started = RenderInput::Lifecycle(&agnt_kernel::bus::LifecycleEvent::TurnStarted {
        prompt: "explain the plan".to_string(),
        task_id: Some("task-1".to_string()),
    });
    let call = SessionRecord::Tool(ToolRecord::Started {
        call: tool_call("edit"),
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(started);
        renderer.draw(RenderInput::Record(&call));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN a call settles, THEN the line carries the disposition, the measure, and
/// the result's body.
#[test]
fn json_renderer_draws_the_tool_completed_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"info","event":"tool_completed","agent":"planner","#,
        r#""task_id":null,"tool":"edit","outcome":"success","duration_ms":3212,"tokens":null,"#,
        r#""summary":"ok","content":"ok"}"#
    );
    let settled = SessionRecord::Tool(ToolRecord::Completed {
        call: tool_call("edit"),
        outcome: ToolOutcome::Success {
            text: "ok".to_string(),
        },
        elapsed_millis: Some(3212),
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(RenderInput::Record(&settled));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN the tier that opens the result body is closed, THEN the settled line
/// carries no payload: below that tier a tool line is fields alone.
#[test]
fn json_renderer_tool_content_follows_the_bodies_gate() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"info","event":"tool_completed","agent":"planner","#,
        r#""task_id":null,"tool":"edit","outcome":"success","duration_ms":null,"tokens":null,"#,
        r#""summary":"ok","content":null}"#
    );
    let settled = SessionRecord::Tool(ToolRecord::Completed {
        call: tool_call("edit"),
        outcome: ToolOutcome::Success {
            text: "ok".to_string(),
        },
        elapsed_millis: None,
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(false));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(RenderInput::Record(&settled));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN a call fails, THEN the line's level is the failure and the outcome is the
/// disposition the record carried.
#[test]
fn json_renderer_draws_the_failed_tool_completed_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"error","event":"tool_completed","agent":"planner","#,
        r#""task_id":null,"tool":"grep","outcome":"failed","duration_ms":null,"tokens":null,"#,
        r#""summary":"boom","content":"boom"}"#
    );
    let settled = SessionRecord::Tool(ToolRecord::Completed {
        call: tool_call("grep"),
        outcome: ToolOutcome::Failed {
            text: "boom".to_string(),
            error: ErrorRecord::new(ToolErrorKind::Other, "boom"),
        },
        elapsed_millis: None,
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(RenderInput::Record(&settled));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN a call produced no result, THEN the line's level is the warning and the
/// outcome names the cancellation.
#[test]
fn json_renderer_draws_the_cancelled_tool_completed_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"warn","event":"tool_completed","agent":"planner","#,
        r#""task_id":null,"tool":"grep","outcome":"cancelled","duration_ms":null,"tokens":null,"#,
        r#""summary":"stopped","content":"stopped"}"#
    );
    let settled = SessionRecord::Tool(ToolRecord::Completed {
        call: tool_call("grep"),
        outcome: ToolOutcome::Cancelled {
            text: "stopped".to_string(),
            error: ErrorRecord::new(ToolErrorKind::Cancelled, "stopped"),
        },
        elapsed_millis: None,
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(RenderInput::Record(&settled));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN a call completes, THEN one line carries the answer's text whole, and the
/// call's own totals are not the line's: they ride the turn's own line.
#[test]
fn json_renderer_draws_the_assistant_message_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"info","event":"assistant_message","agent":"planner","#,
        r#""task_id":null,"tool":null,"outcome":null,"duration_ms":null,"#,
        r#""tokens":null,"#,
        r#""summary":null,"content":"the answer"}"#
    );
    let chunk = NarrationEvent::InferenceChunk {
        inference: agnt_kernel::InferenceId::mint(),
        delta: "the answer".to_string(),
        aggregated: "the answer".to_string(),
    };
    let completed = SessionRecord::Inference(InferenceRecord::Completed {
        usage: Usage {
            input_tokens: 412,
            output_tokens: 1088,
            total_tokens: Some(1500),
            reasoning_tokens: Some(220),
            cost: None,
            cost_complete: false,
        },
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(RenderInput::Narration(&chunk));
        renderer.draw(RenderInput::Record(&completed));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN the wire reported no total and no reasoning count, THEN the turn's token
/// object keeps those keys `null`: an absent count is never an invented zero.
#[test]
fn json_renderer_tokens_absent_stays_null() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"info","event":"turn_completed","agent":null,"#,
        r#""task_id":null,"tool":null,"outcome":null,"duration_ms":0,"#,
        r#""tokens":{"input":2,"output":1,"total":null,"thinking":null},"#,
        r#""summary":null,"content":null}"#
    );
    let completed = SessionRecord::Inference(InferenceRecord::Completed {
        usage: Usage {
            input_tokens: 2,
            output_tokens: 1,
            total_tokens: None,
            reasoning_tokens: None,
            cost: None,
            cost_complete: false,
        },
    });
    let turn_end = SessionRecord::Turn(TurnRecord::Completed { duration_ms: 0 });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw(RenderInput::Record(&completed));
        renderer.draw(RenderInput::Record(&turn_end));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}
