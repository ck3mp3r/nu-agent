use super::*;

/// Plain user, assistant, and system messages decode to one row each, preserving
/// order.
#[test]
fn test_convert_simple_messages() -> Result<()> {
    // -- Case 1: user text
    let messages = vec![Message::User {
        content: vec![UserContent::Text(Text::new("Hello, world!"))],
    }];
    let records = convert_rig_messages_to_records(&messages);
    assert_eq!(row_kinds(&records), vec!["user"]);
    assert_eq!(prompts(&records)[0].text, "Hello, world!");

    // -- Case 2: assistant text
    let messages = vec![Message::Assistant(AssistantMessage::new(vec![
        AssistantContent::Text(Text::new("I can help you with that.")),
    ]))];
    let records = convert_rig_messages_to_records(&messages);
    assert_eq!(row_kinds(&records), vec!["assistant"]);
    assert_eq!(assistant_texts(&records), vec!["I can help you with that."]);

    // -- Case 3: system message
    let messages = vec![Message::System {
        content: "Context compacted: 10 messages summarized".to_string(),
    }];
    let records = convert_rig_messages_to_records(&messages);
    assert_eq!(row_kinds(&records), vec!["system"]);
    let SessionRecord::Notice(notice) = records.first().ok_or("one notice")? else {
        return Err("a system line decodes as a notice".into());
    };
    assert_eq!(
        notice.kind,
        NoticeKind::System,
        "a persisted system line is transcript content, not a footer warning"
    );
    assert_eq!(notice.text, "Context compacted: 10 messages summarized");

    // -- Case 4: multiple messages keep their order
    let messages = vec![
        Message::User {
            content: vec![UserContent::Text(Text::new("What's the weather?"))],
        },
        Message::Assistant(AssistantMessage::new(vec![AssistantContent::Text(
            Text::new("I'll check that for you."),
        )])),
        Message::System {
            content: "Compaction summary".to_string(),
        },
    ];
    let records = convert_rig_messages_to_records(&messages);
    assert_eq!(row_kinds(&records), vec!["user", "assistant", "system"]);
    Ok(())
}

/// A tool call decodes to the call's start and its completion, whose text is the
/// result the store recorded — never a derived call line — while the call keeps
/// the full raw arguments.
#[test]
fn test_convert_tool_call() -> Result<()> {
    // -- Case 1: a basic tool call
    let messages = vec![Message::Assistant(AssistantMessage::new(vec![
        AssistantContent::ToolCall(ToolCall::new(
            CallId::from_wire("call_123"),
            ToolFunction::new(
                ToolName::new("read_file")?,
                json!({"path": "/tmp/test.txt"}),
            ),
        )),
    ]))];
    let records = convert_rig_messages_to_records(&messages);
    assert_eq!(row_kinds(&records), vec!["tool"]);
    let call = started_call(&records)?;
    assert_eq!(call.name.0, "read_file");
    assert_eq!(
        call.arguments, r#"{"path":"/tmp/test.txt"}"#,
        "the record carries the call's raw arguments"
    );
    // A call with no stored result carries no content face: the replay rule
    // makes it a failed completion, exactly as the live replay did.
    let outcome = outcomes(&records)
        .first()
        .copied()
        .ok_or("one completion")?;
    assert_eq!(outcome.text(), "");
    assert_eq!(outcome.status(), ToolStatus::Failed);

    // -- Case 2: the arguments keep the full JSON the model produced
    let messages = vec![Message::Assistant(AssistantMessage::new(vec![
        AssistantContent::ToolCall(ToolCall::new(
            CallId::from_wire("call_abc"),
            ToolFunction::new(
                ToolName::new("k8s__list_pods")?,
                json!({"namespace": "prod"}),
            ),
        )),
    ]))];
    let records = convert_rig_messages_to_records(&messages);
    let call = started_call(&records)?;
    assert_eq!(call.name.0, "k8s__list_pods");
    assert!(call.arguments.contains("namespace"));
    assert!(call.arguments.contains("prod"));

    // -- Case 3: long arguments are kept whole in the record
    let long_content = "x".repeat(150);
    let messages = vec![Message::Assistant(AssistantMessage::new(vec![
        AssistantContent::ToolCall(ToolCall::new(
            CallId::from_wire("call_long"),
            ToolFunction::new(
                ToolName::new("write_file")?,
                json!({"content": long_content}),
            ),
        )),
    ]))];
    let records = convert_rig_messages_to_records(&messages);
    let call = started_call(&records)?;
    assert!(call.arguments.contains(&long_content));
    let outcome = outcomes(&records)
        .first()
        .copied()
        .ok_or("one completion")?;
    assert_eq!(
        outcome.text(),
        "",
        "the row carries result data only; the call line is derived"
    );

    Ok(())
}

/// Mixed assistant content produces one row per content block.
#[test]
fn test_convert_mixed_assistant_content() -> Result<()> {
    let messages = vec![Message::Assistant(AssistantMessage::new(vec![
        AssistantContent::Text(Text::new("Let me help you.")),
        AssistantContent::ToolCall(ToolCall::new(
            CallId::from_wire("call_weather"),
            ToolFunction::new(ToolName::new("get_weather")?, json!({"location": "NYC"})),
        )),
    ]))];

    let records = convert_rig_messages_to_records(&messages);

    assert_eq!(row_kinds(&records), vec!["assistant", "tool"]);
    assert_eq!(assistant_texts(&records), vec!["Let me help you."]);
    assert_eq!(started_call(&records)?.name.0, "get_weather");

    Ok(())
}

/// Tool results and empty assistant text produce no row.
#[test]
fn test_convert_skips_tool_results_and_empty_text() -> Result<()> {
    // -- Case 1: a tool result rides its call's completion, never a row of its own
    let messages = vec![Message::User {
        content: vec![UserContent::ToolResult(ToolResult {
            call: CallId::from_wire("call_123"),
            name: ToolName::new("read_file")?,
            content: vec![ToolResultContent::Text(Text::new("File contents here"))],
            is_error: false,
        })],
    }];
    assert_eq!(convert_rig_messages_to_records(&messages).len(), 0);

    // -- Case 2: empty assistant text is skipped
    let messages = vec![Message::Assistant(AssistantMessage::new(vec![
        AssistantContent::Text(Text::new("")),
    ]))];
    assert_eq!(convert_rig_messages_to_records(&messages).len(), 0);

    Ok(())
}

/// The call the log's one start record carries.
fn started_call(records: &[SessionRecord]) -> Result<&agnt_kernel::ToolCall> {
    records
        .iter()
        .find_map(|record| match record {
            SessionRecord::Tool(ToolRecord::Started { call }) => Some(call),
            _ => None,
        })
        .ok_or_else(|| "the log must start the call".into())
}
