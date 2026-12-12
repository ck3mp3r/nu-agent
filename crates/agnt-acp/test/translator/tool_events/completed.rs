//! Tool-call translation: `ToolCompleted` status, message fallback, and diff display.

use agent_client_protocol::schema::v1::{
    ContentBlock, SessionUpdate, ToolCallContent, ToolCallStatus,
};
use agnt_kernel::{ErrorRecord, SessionRecord, ToolCall, ToolErrorKind, ToolOutcome, ToolRecord};
use agnt_render::transcript::ir::ToolName;

use super::support::*;
use crate::translator::TranslateInput;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------------------
// ToolCompleted
// ---------------------------------------------------------------------------

#[test]
fn test_translator_tool_completed_success_produces_completed_update() -> Result<()> {
    // -- Setup & Fixtures
    let event = tool_completed("read", "{\"path\":\"src/lib.rs\"}", true);

    // -- Exec
    let update = translator()
        .translate(TranslateInput::Record(&event))
        .ok_or("tool completed must translate")?;

    // -- Check
    let SessionUpdate::ToolCallUpdate(update) = update else {
        return Err(format!("expected tool_call_update, got: {update:?}").into());
    };
    assert_eq!(update.fields.status, Some(ToolCallStatus::Completed));
    Ok(())
}

#[test]
fn test_translator_tool_completed_failure_produces_failed_update() -> Result<()> {
    // -- Setup & Fixtures
    let event = tool_completed("read", "{\"path\":\"src/lib.rs\"}", false);

    // -- Exec
    let update = translator()
        .translate(TranslateInput::Record(&event))
        .ok_or("tool completed must translate")?;

    // -- Check
    let SessionUpdate::ToolCallUpdate(update) = update else {
        return Err(format!("expected tool_call_update, got: {update:?}").into());
    };
    assert_eq!(update.fields.status, Some(ToolCallStatus::Failed));
    Ok(())
}

#[test]
fn test_translator_tool_completed_message_becomes_content_when_no_display() -> Result<()> {
    // -- Setup & Fixtures
    let event = SessionRecord::Tool(ToolRecord::Completed {
        call: ToolCall::new(
            ToolName("edit".to_string()),
            agnt_runtime::tools::handler::ToolSource::Builtin,
            "{}",
        ),
        outcome: ToolOutcome::Cancelled {
            text: String::new(),
            error: ErrorRecord {
                kind: ToolErrorKind::PermissionDenied,
                message: "Permission denied by user".to_string(),
                details: None,
            },
        },
        elapsed_millis: Some(4),
    });

    // -- Exec
    let update = translator()
        .translate(TranslateInput::Record(&event))
        .ok_or("tool completed must translate")?;

    // -- Check
    let SessionUpdate::ToolCallUpdate(update) = update else {
        return Err(format!("expected tool_call_update, got: {update:?}").into());
    };
    let content = update.fields.content.ok_or("message must become content")?;
    assert_eq!(content.len(), 1);
    let ToolCallContent::Content(block) = &content[0] else {
        return Err(format!("expected content block, got: {:?}", content[0]).into());
    };
    let ContentBlock::Text(text) = &block.content else {
        return Err(format!("expected text block, got: {:?}", block.content).into());
    };
    assert_eq!(text.text, "Permission denied by user");
    Ok(())
}

#[test]
fn test_translator_tool_completed_failed_message_becomes_content_when_no_display() -> Result<()> {
    // -- Setup & Fixtures: a failed call whose tool draws no body, carrying the
    // sentence its error record states.
    let event = SessionRecord::Tool(ToolRecord::Completed {
        call: ToolCall::new(
            ToolName("read".to_string()),
            agnt_runtime::tools::handler::ToolSource::Builtin,
            "{}",
        ),
        outcome: ToolOutcome::Failed {
            text: String::new(),
            error: ErrorRecord {
                kind: ToolErrorKind::Other,
                message: "the plugin did not evaluate: boom".to_string(),
                details: None,
            },
        },
        elapsed_millis: Some(4),
    });

    // -- Exec
    let update = translator()
        .translate(TranslateInput::Record(&event))
        .ok_or("tool completed must translate")?;

    // -- Check: the failed status travels, and the sentence rides a content block.
    let SessionUpdate::ToolCallUpdate(update) = update else {
        return Err(format!("expected tool_call_update, got: {update:?}").into());
    };
    assert_eq!(update.fields.status, Some(ToolCallStatus::Failed));
    let content = update.fields.content.ok_or("message must become content")?;
    assert_eq!(content.len(), 1);
    let ToolCallContent::Content(block) = &content[0] else {
        return Err(format!("expected content block, got: {:?}", content[0]).into());
    };
    let ContentBlock::Text(text) = &block.content else {
        return Err(format!("expected text block, got: {:?}", block.content).into());
    };
    assert_eq!(text.text, "the plugin did not evaluate: boom");
    Ok(())
}

/// WHEN the translator folds a failed `edit`, THEN the call settles
/// `ToolCallStatus::Failed` and carries the failure sentence as its text: the
/// drawer builds no diff card for a failed edit, so the prose rides the message
/// instead of a bogus empty diff.
#[test]
fn test_translator_tool_completed_failed_edit_carries_the_sentence() -> Result<()> {
    // -- Setup & Fixtures: the failure sentence is both the outcome text and the
    // record's message, which is what the live fold produces.
    let sentence = "edit no change: search string not found in 'src/file.txt'";
    let event = SessionRecord::Tool(ToolRecord::Completed {
        call: ToolCall::new(
            ToolName("edit".to_string()),
            agnt_runtime::tools::handler::ToolSource::Builtin,
            "{\"path\":\"src/file.txt\"}",
        ),
        outcome: ToolOutcome::Failed {
            text: sentence.to_string(),
            error: ErrorRecord {
                kind: ToolErrorKind::InvalidArgs,
                message: sentence.to_string(),
                details: None,
            },
        },
        elapsed_millis: Some(4),
    });

    // -- Exec
    let update = translator()
        .translate(TranslateInput::Record(&event))
        .ok_or("tool completed must translate")?;

    // -- Check
    let SessionUpdate::ToolCallUpdate(update) = update else {
        return Err(format!("expected tool_call_update, got: {update:?}").into());
    };
    assert_eq!(update.fields.status, Some(ToolCallStatus::Failed));
    let content = update.fields.content.ok_or("message must become content")?;
    assert_eq!(content.len(), 1, "no card and the sentence: {content:?}");
    let ToolCallContent::Content(block) = &content[0] else {
        return Err(format!("a failed edit draws no diff card, got: {:?}", content[0]).into());
    };
    let ContentBlock::Text(text) = &block.content else {
        return Err(format!("expected text block, got: {:?}", block.content).into());
    };
    assert_eq!(text.text, sentence);
    Ok(())
}

#[test]
fn test_translator_tool_completed_diff_display_becomes_diff_content() -> Result<()> {
    // -- Setup & Fixtures
    let diff =
        "--- a/src/file.txt\n+++ b/src/file.txt\n@@ -1,3 +1,3 @@\n alpha\n-beta\n+omega\n gamma\n";
    let event = SessionRecord::Tool(ToolRecord::Completed {
        call: ToolCall::new(
            ToolName("edit".to_string()),
            agnt_runtime::tools::handler::ToolSource::Builtin,
            "{}",
        ),
        outcome: ToolOutcome::Success {
            text: format!(
                "{{\"path\":\"src/file.txt\",\"diff\":\"{}\"}}",
                diff.replace('\n', "\\n")
            ),
        },
        elapsed_millis: Some(4),
    });

    // -- Exec
    let update = translator()
        .translate(TranslateInput::Record(&event))
        .ok_or("tool completed must translate")?;

    // -- Check
    let SessionUpdate::ToolCallUpdate(update) = update else {
        return Err(format!("expected tool_call_update, got: {update:?}").into());
    };
    let content = update.fields.content.ok_or("display must become content")?;
    assert_eq!(content.len(), 1);
    let ToolCallContent::Diff(diff) = &content[0] else {
        return Err(format!("expected diff content, got: {:?}", content[0]).into());
    };
    assert_eq!(diff.path.to_string_lossy(), "src/file.txt");
    assert_eq!(diff.old_text.as_deref(), Some("alpha\nbeta\ngamma\n"));
    assert_eq!(diff.new_text, "alpha\nomega\ngamma\n");
    Ok(())
}

#[test]
fn test_translator_tool_completed_diff_without_old_side_has_no_old_text() -> Result<()> {
    // -- Setup & Fixtures
    let diff = "--- a/src/new.txt\n+++ b/src/new.txt\n@@ -0,0 +1,1 @@\n+first line\n";
    let event = SessionRecord::Tool(ToolRecord::Completed {
        call: ToolCall::new(
            ToolName("edit".to_string()),
            agnt_runtime::tools::handler::ToolSource::Builtin,
            "{}",
        ),
        outcome: ToolOutcome::Success {
            text: format!(
                "{{\"path\":\"src/new.txt\",\"diff\":\"{}\"}}",
                diff.replace('\n', "\\n")
            ),
        },
        elapsed_millis: Some(4),
    });

    // -- Exec
    let update = translator()
        .translate(TranslateInput::Record(&event))
        .ok_or("tool completed must translate")?;

    // -- Check
    let SessionUpdate::ToolCallUpdate(update) = update else {
        return Err(format!("expected tool_call_update, got: {update:?}").into());
    };
    let content = update.fields.content.ok_or("display must become content")?;
    let ToolCallContent::Diff(diff) = &content[0] else {
        return Err(format!("expected diff content, got: {:?}", content[0]).into());
    };
    assert_eq!(diff.old_text, None);
    assert_eq!(diff.new_text, "first line\n");
    Ok(())
}
