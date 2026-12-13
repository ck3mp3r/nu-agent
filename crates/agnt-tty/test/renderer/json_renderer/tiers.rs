//! The tier matrix on the JSON surface: each rung against each kind of content.

use super::*;

use agnt_kernel::bus::NarrationEvent;
use agnt_kernel::{InferenceRecord, SessionRecord, ToolOutcome, ToolRecord, TurnRecord, Usage};

/// WHEN the tier carries the signals alone, THEN no tool line is drawn: the call
/// rows belong to the rung above, and the answer is not a call.
#[test]
fn json_tier_signals_draws_no_tool_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let started = SessionRecord::Tool(ToolRecord::Started {
        call: tool_call("edit"),
    });
    let settled = SessionRecord::Tool(ToolRecord::Completed {
        call: tool_call("edit"),
        outcome: ToolOutcome::Success {
            text: "the result body".to_string(),
        },
        elapsed_millis: Some(5),
    });
    let turn_end = SessionRecord::Turn(TurnRecord::Completed { duration_ms: 9 });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy_at(ContentTier::Signals));
        renderer.draw(RenderInput::Record(&started));
        renderer.draw(RenderInput::Record(&settled));
        renderer.draw(RenderInput::Record(&turn_end));
    }

    // -- Check
    let out = output(bytes)?;
    assert!(!out.contains("tool_started"), "no call row: {out}");
    assert!(!out.contains("tool_completed"), "no settled row: {out}");
    assert_eq!(out.lines().count(), 1, "the turn line alone: {out}");
    Ok(())
}

/// WHEN the tier carries the calls, THEN the settled line states the tool and its
/// outcome and carries no payload: the body opens a rung higher.
#[test]
fn json_tier_calls_draws_the_call_line_without_payload() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let settled = SessionRecord::Tool(ToolRecord::Completed {
        call: tool_call("edit"),
        outcome: ToolOutcome::Success {
            text: "the result body".to_string(),
        },
        elapsed_millis: Some(5),
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy_at(ContentTier::Calls));
        renderer.draw(RenderInput::Record(&settled));
    }

    // -- Check
    let out = output(bytes)?;
    assert!(out.contains(r#""event":"tool_completed""#), "got {out}");
    assert!(out.contains(r#""tool":"edit""#), "names the call: {out}");
    assert!(out.contains(r#""outcome":"success""#), "states it: {out}");
    assert!(
        out.contains(r#""summary":"the result body""#),
        "the payload's head rides the summary: {out}"
    );
    assert!(
        out.contains(r#""content":null"#),
        "the whole body waits for the rung above: {out}"
    );
    Ok(())
}

/// WHEN the tier carries the bodies, THEN the settled line carries the result
/// body whole.
#[test]
fn json_tier_bodies_carries_the_result_body() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let settled = SessionRecord::Tool(ToolRecord::Completed {
        call: tool_call("edit"),
        outcome: ToolOutcome::Success {
            text: "the result body".to_string(),
        },
        elapsed_millis: Some(5),
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy_at(ContentTier::Bodies));
        renderer.draw(RenderInput::Record(&settled));
    }

    // -- Check
    let out = output(bytes)?;
    assert!(
        out.contains(r#""content":"the result body""#),
        "the body, whole: {out}"
    );
    Ok(())
}

/// WHEN a turn completes at the first rung that carries the calls, THEN its line
/// carries one summed token object, not one per call.
#[test]
fn json_tier_calls_sums_the_turn_tokens() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let first = SessionRecord::Inference(InferenceRecord::Completed {
        usage: usage(2, 1, Some(3), None),
    });
    let second = SessionRecord::Inference(InferenceRecord::Completed {
        usage: usage(4, 2, Some(6), Some(1)),
    });
    let turn_end = SessionRecord::Turn(TurnRecord::Completed { duration_ms: 0 });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy_at(ContentTier::Calls));
        renderer.draw(RenderInput::Record(&first));
        renderer.draw(RenderInput::Record(&second));
        renderer.draw(RenderInput::Record(&turn_end));
    }

    // -- Check
    let out = output(bytes)?;
    assert_eq!(
        out.matches(r#""tokens":{"#).count(),
        1,
        "one token object per turn: {out}"
    );
    assert!(
        last_line(&out)?.contains(r#""tokens":{"input":6,"output":3,"total":9,"thinking":1}"#),
        "the turn's sum, not a call's: {out}"
    );
    Ok(())
}

/// WHEN the tier carries the signals alone, THEN the turn line states the turn
/// without a token object: the totals belong to the rung above.
#[test]
fn json_tier_signals_carries_no_tokens() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let completed = SessionRecord::Inference(InferenceRecord::Completed {
        usage: usage(2, 1, Some(3), None),
    });
    let turn_end = SessionRecord::Turn(TurnRecord::Completed { duration_ms: 0 });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy_at(ContentTier::Signals));
        renderer.draw(RenderInput::Record(&completed));
        renderer.draw(RenderInput::Record(&turn_end));
    }

    // -- Check
    assert!(
        last_line(&output(bytes)?)?.contains(r#""tokens":null"#),
        "no totals at the signals rung"
    );
    Ok(())
}

/// WHEN the answer completes at the signals rung, THEN its line still carries the
/// text whole: the answer is bucket-A, not a rung.
#[test]
fn json_tier_signals_carries_the_whole_answer() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let answer = "y".repeat(500);
    let chunk = NarrationEvent::InferenceChunk {
        inference: agnt_kernel::InferenceId::mint(),
        delta: answer.clone(),
        aggregated: answer.clone(),
    };
    let completed = SessionRecord::Inference(InferenceRecord::Completed {
        usage: usage(2, 500, Some(502), None),
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy_at(ContentTier::Signals));
        renderer.draw(RenderInput::Narration(&chunk));
        renderer.draw(RenderInput::Record(&completed));
    }

    // -- Check
    let out = output(bytes)?;
    let parsed: serde_json::Value = serde_json::from_str(out.trim_end())?;
    assert_eq!(
        parsed["content"]
            .as_str()
            .ok_or("should carry the answer")?,
        answer,
        "the whole answer, at the lowest rung"
    );
    Ok(())
}

/// WHEN the payload is longer than the summary bound, THEN the summary carries its
/// head and never the whole dump: the body waits for the rung above.
#[test]
fn json_summary_carries_the_payload_head() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let long = "z".repeat(500);
    let settled = SessionRecord::Tool(ToolRecord::Completed {
        call: tool_call("read"),
        outcome: ToolOutcome::Success { text: long },
        elapsed_millis: Some(5),
    });

    // -- Exec
    {
        let mut renderer = renderer(&mut bytes, policy_at(ContentTier::Calls));
        renderer.draw(RenderInput::Record(&settled));
    }

    // -- Check
    let out = output(bytes)?;
    let parsed: serde_json::Value = serde_json::from_str(out.trim_end())?;
    let summary = parsed["summary"]
        .as_str()
        .ok_or("the summary should carry the head")?;
    assert_eq!(summary.chars().count(), 200, "the summary's bound: {out}");
    assert!(
        parsed["content"].is_null(),
        "the whole body waits for the bodies rung: {out}"
    );
    Ok(())
}

// region:    --- Test Support

/// One call's usage, at the counts the fixture needs.
fn usage(input: u64, output: u64, total: Option<u64>, thinking: Option<u64>) -> Usage {
    Usage {
        input_tokens: input,
        output_tokens: output,
        total_tokens: total,
        reasoning_tokens: thinking,
        cost: None,
        cost_complete: false,
    }
}

// endregion: --- Test Support
