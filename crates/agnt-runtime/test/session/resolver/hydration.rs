use super::*;
use crate::types::ImageMediaType;

// --- hydrate_transcript_records tests ---

/// Messages decode into one row each, in their original order.
#[test]
fn hydrate_store_entries_preserves_message_order() -> Result<()> {
    // -- Setup & Fixtures
    let entries = vec![
        Message::User {
            content: vec![UserContent::Text(Text::new("First"))],
        },
        Message::Assistant(AssistantMessage::new(vec![AssistantContent::Text(
            Text::new("Second"),
        )])),
        Message::User {
            content: vec![UserContent::Text(Text::new("Third"))],
        },
    ];

    // -- Exec
    let records = hydrate(&entries);

    // -- Check
    assert_eq!(row_kinds(&records), vec!["user", "assistant", "user"]);
    let texts: Vec<&str> = prompts(&records)
        .iter()
        .map(|prompt| prompt.text.as_str())
        .collect();
    assert_eq!(texts, vec!["First", "Third"]);
    assert_eq!(assistant_texts(&records), vec!["Second"]);
    Ok(())
}

/// A stored user message that holds an image part skips that part and draws the
/// text part beside it.
#[test]
fn hydrate_store_entries_skip_a_user_image_part() -> Result<()> {
    // -- Setup & Fixtures
    let entries = vec![Message::User {
        content: vec![
            UserContent::text("look at this"),
            UserContent::image_raw(vec![1, 2, 3], Some(ImageMediaType::PNG), None),
        ],
    }];

    // -- Exec
    let records = hydrate(&entries);

    // -- Check
    assert_eq!(row_kinds(&records), vec!["user"]);
    let texts: Vec<&str> = prompts(&records)
        .iter()
        .map(|prompt| prompt.text.as_str())
        .collect();
    assert_eq!(texts, vec!["look at this"]);
    Ok(())
}

/// A summary entry the store authored replays as a compaction completion
/// carrying the raw summary: no headline, no wrapper tags.
#[test]
fn hydrate_store_entries_render_an_authored_summary_as_compaction() -> Result<()> {
    // -- Setup & Fixtures
    let entries = vec![
        StoredEntry {
            message: Message::User {
                content: vec![UserContent::Text(Text::new(wrapped_summary("rolled up")))],
            },
            author: Some(summary_author()),
            turn_seq: None,
        },
        StoredEntry::from(Message::Assistant(AssistantMessage::new(vec![
            AssistantContent::Text(Text::new("Response after compaction")),
        ]))),
    ];

    // -- Exec
    let records = hydrate_entries(&entries);

    // -- Check
    assert_eq!(row_kinds(&records), vec!["compaction", "assistant"]);
    assert_eq!(compaction_summaries(&records), vec!["rolled up"]);
    Ok(())
}

/// A summary entry whose author the store lost still replays as a compaction
/// completion: the wrapper shape alone identifies it.
#[test]
fn hydrate_store_entries_render_an_authorless_summary_as_compaction() -> Result<()> {
    // -- Setup & Fixtures
    let entries = vec![StoredEntry::from(Message::User {
        content: vec![UserContent::Text(Text::new(wrapped_summary("rolled up")))],
    })];

    // -- Exec
    let records = hydrate_entries(&entries);

    // -- Check
    assert_eq!(row_kinds(&records), vec!["compaction"]);
    assert_eq!(compaction_summaries(&records), vec!["rolled up"]);
    Ok(())
}

/// The tracked sections rig-memory appends after the closing tag belong to the
/// model-facing wrapper, not to the displayed summary.
#[test]
fn hydrate_store_entries_strip_the_trailing_tracked_sections() -> Result<()> {
    // -- Setup & Fixtures
    let text = format!(
        "{}\n\n<files_read>\n/src/lib.rs\n</files_read>",
        wrapped_summary("rolled up")
    );
    let entries = vec![StoredEntry {
        message: Message::User {
            content: vec![UserContent::Text(Text::new(text))],
        },
        author: Some(summary_author()),
        turn_seq: None,
    }];

    // -- Exec
    let records = hydrate_entries(&entries);

    // -- Check
    assert_eq!(compaction_summaries(&records), vec!["rolled up"]);
    Ok(())
}

/// A message that mentions the headline outside the wrapper's first line stays
/// the user's own text, verbatim.
#[test]
fn hydrate_store_entries_keep_a_mid_text_headline_as_user() -> Result<()> {
    // -- Setup & Fixtures
    let text = format!("Intro line\n{}", wrapped_summary("rolled up"));
    let entries = vec![StoredEntry::from(Message::User {
        content: vec![UserContent::Text(Text::new(text.clone()))],
    })];

    // -- Exec
    let records = hydrate_entries(&entries);

    // -- Check
    assert_eq!(row_kinds(&records), vec!["user"]);
    assert_eq!(prompts(&records)[0].text, text);
    Ok(())
}

/// A conversation compacted more than once keeps each summary, in order, as its
/// own compaction completion.
#[test]
fn hydrate_store_entries_render_each_summary_as_its_own_compaction() -> Result<()> {
    // -- Setup & Fixtures
    let entries = vec![
        StoredEntry {
            message: Message::User {
                content: vec![UserContent::Text(Text::new(wrapped_summary(
                    "first roll-up",
                )))],
            },
            author: Some(summary_author()),
            turn_seq: None,
        },
        StoredEntry::from(Message::User {
            content: vec![UserContent::Text(Text::new("a prompt"))],
        }),
        StoredEntry {
            message: Message::User {
                content: vec![UserContent::Text(Text::new(wrapped_summary(
                    "second roll-up",
                )))],
            },
            author: Some(summary_author()),
            turn_seq: None,
        },
    ];

    // -- Exec
    let records = hydrate_entries(&entries);

    // -- Check
    assert_eq!(
        row_kinds(&records),
        vec!["compaction", "user", "compaction"]
    );
    assert_eq!(
        compaction_summaries(&records),
        vec!["first roll-up", "second roll-up"]
    );
    Ok(())
}

/// WHEN the store carries the frame rig-memory 0.47 writes, THE decode SHALL
/// carry the summary alone into the compaction completion: no opening headline,
/// no `<summary>` lines.
#[test]
fn hydrate_store_entries_strip_the_rig_0_47_frame() -> Result<()> {
    // -- Setup & Fixtures
    let summary = "## Goal\nShip the resolver fix";
    let entries = vec![StoredEntry {
        message: Message::User {
            content: vec![UserContent::Text(Text::new(rig_frame(summary)))],
        },
        author: Some(summary_author()),
        turn_seq: None,
    }];

    // -- Exec
    let records = hydrate_entries(&entries);

    // -- Check
    assert_eq!(compaction_summaries(&records), vec![summary]);
    Ok(())
}

/// WHEN the frame carries file lists and no summary text, THE decode SHALL carry
/// the stored frame whole, so the row never renders empty.
#[test]
fn hydrate_store_entries_keep_the_frame_when_the_summary_is_empty() -> Result<()> {
    // -- Setup & Fixtures
    let text = rig_frame("\n\n<read-files>\n/src/lib.rs\n</read-files>");
    let entries = vec![StoredEntry {
        message: Message::User {
            content: vec![UserContent::Text(Text::new(text.clone()))],
        },
        author: Some(summary_author()),
        turn_seq: None,
    }];

    // -- Exec
    let records = hydrate_entries(&entries);

    // -- Check
    assert_eq!(compaction_summaries(&records), vec![text.as_str()]);
    Ok(())
}

/// WHEN the store's entry carries a tool result, THE decode SHALL carry its text
/// on the call's completion — the one content face the drawer derives the body
/// from, exactly as the live path does.
#[test]
fn hydrate_store_entries_carry_the_tool_result_text() -> Result<()> {
    // -- Setup & Fixtures: one answered call whose result text the store kept.
    let entries = tool_call_entries("call-1", "the file's text", false)?;

    // -- Exec
    let records = hydrate(&entries);

    // -- Check: one call, and its result rides the completion.
    assert_eq!(row_kinds(&records), vec!["tool"]);
    let outcome = outcomes(&records)
        .first()
        .copied()
        .ok_or("one completion")?;
    assert_eq!(
        outcome.text(),
        "the file's text",
        "the stored result is the one content face"
    );
    assert_eq!(outcome.status(), ToolStatus::Success, "the stored verdict");
    Ok(())
}

// -- Test Support

/// WHEN the store holds gate narration for a call, THE decode SHALL emit it as
/// facts between the call's start and its completion.
#[test]
fn hydrate_store_entries_join_the_gate_facts_by_call() -> Result<()> {
    // -- Setup & Fixtures: one answered call the store gated.
    let entries: Vec<_> = tool_call_entries("call-1", "the file's text", false)?
        .into_iter()
        .map(StoredEntry::from)
        .collect();
    let gate = agnt_kernel::PermissionRecord::Requested {
        request_id: agnt_kernel::RequestId::from_minted("perm-0000000000000009"),
        call: agnt_kernel::ToolCall::new(
            "read_file",
            agnt_kernel::ToolSource::Builtin,
            r#"{"path":"/tmp/a.txt"}"#,
        ),
        rule_identity: "tool:read_file".to_string(),
        scope: "tool".to_string(),
        pattern: "read_file".to_string(),
        target_field: None,
        mode: None,
        summary: "{}".to_string(),
        shows_preview: true,
        preview: None,
    };
    let mut gates = std::collections::HashMap::new();
    gates.insert("call-1".to_string(), gate.clone());

    // -- Exec
    let records = hydrate_entries_with_gates(&entries, &gates);

    // -- Check: the gate rides between the pair, as the live gate publishes it.
    assert_eq!(
        log_kinds(&records),
        vec!["tool_started", "gate", "tool_completed", "turn"],
        "a gated call replays the gate between its pair"
    );
    let joined = records
        .iter()
        .find_map(|record| match record {
            SessionRecord::Permission(joined) => Some(joined),
            _ => None,
        })
        .ok_or("the log carries the call's gate facts")?;
    assert_eq!(joined, &gate, "the join attaches the call's gate facts");
    Ok(())
}

/// The wrapper rig-memory writes around the summary a compaction splices in.
fn wrapped_summary(summary: &str) -> String {
    format!(
        "The conversation before this point was compacted into this summary:\n\n\
         <summary>\n{summary}\n</summary>"
    )
}

/// The frame rig-memory 0.47 writes around the summary a compaction splices in:
/// its `OPENS` and `CLOSES` text (rig-memory-0.47.0 src/compaction.rs:37-40).
fn rig_frame(summary: &str) -> String {
    format!(
        "The conversation history before this point was compacted into the following summary:\n\n\
         <summary>\n{summary}\n</summary>"
    )
}
