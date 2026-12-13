//! The permission, compaction, notice, and line-shape fixtures.

use super::*;

use agnt_kernel::bus::{LifecycleEvent, NarrationEvent};
use agnt_kernel::{
    CompactionRecord, CompactionSource, NoticeKind, PermissionRecord, RequestId, SessionRecord,
    ToolOutcome, ToolRecord, TurnRecord,
};

/// WHEN a policy refuses a call, THEN the line states the refusal and its reason:
/// the one fact the call's own settled line cannot carry.
#[test]
fn json_renderer_draws_the_permission_denied_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"warn","event":"permission_denied","agent":"planner","#,
        r#""task_id":null,"tool":null,"outcome":"denied","duration_ms":null,"tokens":null,"#,
        r#""summary":null,"content":"rule matched"}"#
    );
    let record = SessionRecord::Permission(PermissionRecord::AutoResolved {
        rule_identity: "fs.write".to_string(),
        action: agnt_kernel::AutoResolution::Deny,
        reason: Some("rule matched".to_string()),
        call_id: None,
        shows_preview: false,
        preview: None,
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(RenderInput::Record(&record));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN a policy allows a call, THEN no line is drawn: the call's own settled
/// line already states it.
#[test]
fn json_renderer_auto_allowed_call_draws_no_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let record = SessionRecord::Permission(PermissionRecord::AutoResolved {
        rule_identity: "fs.read".to_string(),
        action: agnt_kernel::AutoResolution::Allow,
        reason: None,
        call_id: None,
        shows_preview: false,
        preview: None,
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw(RenderInput::Record(&record));
    }

    // -- Check
    assert_eq!(output(bytes)?, "");
    Ok(())
}

/// WHEN a card times out, THEN the line states the refusal the timeout means.
#[test]
fn json_renderer_draws_the_permission_timeout_as_a_denial() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"warn","event":"permission_denied","agent":null,"#,
        r#""task_id":null,"tool":null,"outcome":"denied","duration_ms":null,"tokens":null,"#,
        r#""summary":null,"content":null}"#
    );
    let record = SessionRecord::Permission(PermissionRecord::TimedOut {
        request_id: RequestId::mint(),
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw(RenderInput::Record(&record));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN a sweep completes, THEN the line carries the summary the sweep wrote.
#[test]
fn json_renderer_draws_the_compaction_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"info","event":"compaction","agent":"planner","#,
        r#""task_id":null,"tool":null,"outcome":null,"duration_ms":null,"tokens":null,"#,
        r#""summary":null,"content":"the region, summarised"}"#
    );
    let record = SessionRecord::Compaction(CompactionRecord::Completed {
        source: Some(CompactionSource::Auto),
        summary: "the region, summarised".to_string(),
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(RenderInput::Record(&record));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN a sweep fails, THEN the failure is the line's level and its message the
/// event's content.
#[test]
fn json_renderer_draws_the_failed_compaction_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"error","event":"compaction","agent":"planner","#,
        r#""task_id":null,"tool":null,"outcome":null,"duration_ms":null,"tokens":null,"#,
        r#""summary":null,"content":"no provider"}"#
    );
    let record = SessionRecord::Compaction(CompactionRecord::Failed {
        source: CompactionSource::Manual,
        message: "no provider".to_string(),
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(RenderInput::Record(&record));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN a warning is narrated at the level the text surface draws it, THEN the
/// line carries it at the warn level.
#[test]
fn json_renderer_draws_the_warning_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"warn","event":"warning","agent":null,"#,
        r#""task_id":null,"tool":null,"outcome":null,"duration_ms":null,"tokens":null,"#,
        r#""summary":null,"content":"watch out"}"#
    );
    let event = NarrationEvent::SystemMessage {
        kind: NoticeKind::Warning,
        text: "watch out".to_string(),
    };

    // -- Exec
    {
        let mut very_verbose = policy(true);
        very_verbose.verbosity = Verbosity::VeryVerbose;
        let mut renderer = renderer(&mut bytes, very_verbose);
        renderer.draw(RenderInput::Narration(&event));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN the verbosity is below the text surface's warning floor, THEN no line is
/// drawn: the JSON set follows the same gate.
#[test]
fn json_renderer_warning_needs_the_verbosity() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let event = NarrationEvent::SystemMessage {
        kind: NoticeKind::Warning,
        text: "watch out".to_string(),
    };

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw(RenderInput::Narration(&event));
    }

    // -- Check
    assert_eq!(output(bytes)?, "");
    Ok(())
}

/// WHEN the turn reports an error, THEN the line is drawn at the error level even
/// under `-q`: the reason a run stopped is never suppressed.
#[test]
fn json_renderer_draws_the_error_line_under_quiet() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let expected = concat!(
        r#"{"ts":1734100000000,"level":"error","event":"error","agent":null,"#,
        r#""task_id":null,"tool":null,"outcome":null,"duration_ms":null,"tokens":null,"#,
        r#""summary":null,"content":"the provider is down"}"#
    );
    let event = NarrationEvent::SystemMessage {
        kind: NoticeKind::TurnError,
        text: "the provider is down".to_string(),
    };

    // -- Exec
    {
        let mut quiet = policy(true);
        quiet.quiet = true;
        quiet.verbosity = Verbosity::Quiet;
        let mut renderer = renderer(&mut bytes, quiet);
        renderer.draw(RenderInput::Narration(&event));
    }

    // -- Check
    assert_eq!(last_line(&output(bytes)?)?, expected);
    Ok(())
}

/// WHEN a whole turn is drawn, THEN every drawn datum emits exactly one line and
/// every line carries the schema's key set in schema order.
#[test]
fn json_renderer_draws_one_object_per_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let started = LifecycleEvent::TurnStarted {
        prompt: "explain the plan".to_string(),
        task_id: Some("task-1".to_string()),
    };
    let tool_started = SessionRecord::Tool(ToolRecord::Started {
        call: tool_call("edit"),
    });
    let tool_settled = SessionRecord::Tool(ToolRecord::Completed {
        call: tool_call("edit"),
        outcome: ToolOutcome::Success {
            text: "ok".to_string(),
        },
        elapsed_millis: Some(5),
    });
    let completed = SessionRecord::Turn(TurnRecord::Completed { duration_ms: 9 });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(true));
        renderer.draw_ready("planner", "http://127.0.0.1:7788");
        renderer.draw(RenderInput::Lifecycle(&started));
        renderer.draw(RenderInput::Record(&tool_started));
        renderer.draw(RenderInput::Record(&tool_settled));
        renderer.draw(RenderInput::Record(&completed));
    }

    // -- Check
    let out = output(bytes)?;
    assert_eq!(out.lines().count(), 5, "one line per drawn datum: {out}");
    for line in out.lines() {
        let parsed: serde_json::Value = serde_json::from_str(line)?;
        let object = parsed.as_object().ok_or("every line should be an object")?;
        assert_eq!(
            object.keys().collect::<Vec<_>>(),
            [
                "ts",
                "level",
                "event",
                "agent",
                "task_id",
                "tool",
                "outcome",
                "duration_ms",
                "tokens",
                "summary",
                "content"
            ],
            "the schema's key set, in schema order: {line}"
        );
    }
    Ok(())
}

/// WHEN the assistant block settles, THEN the line carries the response text
/// whole, at every tier: this is the one bucket no verbosity withholds.
#[test]
fn json_renderer_carries_the_whole_assistant_text_at_every_tier() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let answer = "x".repeat(500);
    let chunk = NarrationEvent::InferenceChunk {
        inference: agnt_kernel::InferenceId::mint(),
        delta: answer.clone(),
        aggregated: answer.clone(),
    };
    let completed = SessionRecord::Inference(agnt_kernel::InferenceRecord::Completed {
        usage: agnt_kernel::Usage {
            input_tokens: 2,
            output_tokens: 500,
            total_tokens: Some(502),
            reasoning_tokens: None,
            cost: None,
            cost_complete: false,
        },
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy(false));
        renderer.draw(RenderInput::Narration(&chunk));
        renderer.draw(RenderInput::Record(&completed));
    }

    // -- Check
    let out = output(bytes)?;
    let parsed: serde_json::Value = serde_json::from_str(out.trim_end())?;
    let content = parsed["content"]
        .as_str()
        .ok_or("the assistant line should carry its text")?;
    assert_eq!(
        content, answer,
        "the whole text, at the ordinary verbosity and with the bodies gate shut"
    );
    Ok(())
}
