use super::*;
use agnt_render::tool_view::ToolView;
use agnt_render::transcript::entry::TranscriptEntry;

/// Coordinator hydration skips blank rows, shows a persisted system line as
/// the notice it is, lands one entry per stored call, and uses the tool's
/// tailored call line.
#[test]
fn coordinator_hydration_and_tool_rows() -> Result<()> {
    // -- Setup & Fixtures
    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));

    // -- Exec
    coordinator.hydrate_transcript_from_records(reload_log([
        reloaded_prompt("line1\n\nline2"),
        reloaded_assistant("\n\nreply\n"),
        reloaded_notice("system fallback"),
        reloaded_turn_end(),
    ]));

    // -- Check: blank lines are preserved; a persisted system line replays as a
    // system notice.
    let lines = coordinator.state().transcript.entries().to_vec();
    assert_eq!(
        lines
            .iter()
            .map(|entry| (entry_to_role(entry), entry_text(entry)))
            .collect::<Vec<_>>(),
        vec![
            (TranscriptRole::User, "line1\n\nline2".to_string()),
            (TranscriptRole::Assistant, "reply".to_string()),
            (TranscriptRole::System, "system fallback".to_string()),
        ]
    );

    // -- Setup & Fixtures: a finished tool call.
    let mut tool = RuntimeCoordinator::new(120, 30, Some(true));

    // -- Exec
    tool.hydrate_transcript_from_records(reload_log([
        reloaded_tool(
            "k8s__list_pods",
            r#"{"namespace":"prod"}"#,
            ToolOutcome::Success {
                text: r#"[{"name":"api-0"}]"#.to_string(),
            },
        ),
        reloaded_turn_end(),
    ]));

    // -- Check: one Tool entry matching the live shape.
    assert_eq!(tool.state().transcript.len(), 1);
    let tool_entries = tool.state().transcript.entries();
    let tool_entry = tool_entries.first().ok_or("should have tool entry")?;
    assert!(matches!(tool_entry, TranscriptEntry::Tool(_)));
    let TranscriptEntry::Tool(tool) = tool_entry else {
        return Err("expected Tool variant".into());
    };
    assert!(tool.call.call_line().contains("namespace"));
    assert_eq!(tool_status_of(tool_entry), Some(ItemStatus::Done));

    // -- Setup & Fixtures: a nu tool call.
    let mut nu = RuntimeCoordinator::new(120, 30, Some(true));

    // -- Exec
    nu.hydrate_transcript_from_records(reload_log([
        reloaded_tool(
            "nu",
            r#"{"command":"ls | select name type size"}"#,
            ToolOutcome::Success {
                text: String::new(),
            },
        ),
        reloaded_turn_end(),
    ]));

    // -- Check: the replayed nu call carries no call text of its own — the
    // session is replayed, so it reads no timing it never measured.
    let nu_entries = nu.state().transcript.entries();
    let entry = nu_entries.first().ok_or("should have tool entry")?;
    let TranscriptEntry::Tool(tool) = entry else {
        return Err("expected Tool variant".into());
    };
    assert_eq!(tool.call.call_line(), "");

    // -- Setup & Fixtures: an edit tool call.
    let mut edit = RuntimeCoordinator::new(120, 30, Some(true));

    // -- Exec
    edit.hydrate_transcript_from_records(reload_log([
        reloaded_tool(
            "edit",
            r#"{"path":"a.rs","operation":{"type":"create","content":"x"}}"#,
            ToolOutcome::Success {
                text: String::new(),
            },
        ),
        reloaded_turn_end(),
    ]));

    // -- Check: the edit tool's tailored inline call line.
    let edit_entries = edit.state().transcript.entries();
    let entry = edit_entries.first().ok_or("should have tool entry")?;
    let TranscriptEntry::Tool(tool) = entry else {
        return Err("expected Tool variant".into());
    };
    assert_eq!(tool.call.call_line(), "→ a.rs (diff)");

    Ok(())
}

/// Coordinator hydration projects user and assistant markdown, keeps
/// unsupported markdown readable, handles malformed markdown without dropping
/// the message, and reprojects on resize.
#[tokio::test]
async fn coordinator_hydration_markdown_projection() -> Result<()> {
    // -- Setup & Fixtures
    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));

    // -- Exec
    coordinator.hydrate_transcript_from_records(reload_log([
        reloaded_prompt("# user stays literal"),
        reloaded_assistant("# heading\n\n`x`"),
        reloaded_turn_end(),
    ]));

    // -- Check: user text is literal; assistant markdown projects.
    let raw_lines: Vec<(TranscriptRole, String)> = coordinator
        .state()
        .transcript
        .entries()
        .iter()
        .map(|entry| (entry_to_role(entry), entry_text(entry)))
        .collect();
    assert!(
        raw_lines
            .iter()
            .any(|(r, t)| *r == TranscriptRole::User && t.contains("user stays literal"))
    );
    let assistant_projected: Vec<String> = raw_lines
        .iter()
        .filter(|(r, _)| *r == TranscriptRole::Assistant)
        .flat_map(|(_, md)| crate::markdown::render_markdown_lines(md, None))
        .map(|line| {
            line.spans
                .iter()
                .map(|s| s.text.as_str())
                .collect::<String>()
        })
        .collect();
    assert!(assistant_projected.iter().any(|l| l.contains("heading")));
    assert!(assistant_projected.iter().any(|l| l.contains("x")));

    // -- Setup & Fixtures: unsupported markdown.
    let mut unsupported = RuntimeCoordinator::new(120, 30, Some(true));
    let markdown = markdown_fixture("unsupported_fallback.md");

    // -- Exec
    unsupported.hydrate_transcript_from_records(reload_log([
        reloaded_assistant(markdown.as_str()),
        reloaded_turn_end(),
    ]));

    // -- Check: tables render with separators; alt text is readable.
    let projected_lines: Vec<String> = unsupported
        .state()
        .transcript
        .entries()
        .iter()
        .filter(|b| {
            matches!(
                b,
                TranscriptEntry::Message(message) if message.role == MessageRole::Assistant
            )
        })
        .flat_map(|b| crate::markdown::render_markdown_lines(&entry_text(b), None))
        .map(|l| l.spans.iter().map(|s| s.text.as_str()).collect::<String>())
        .collect();
    assert!(
        projected_lines
            .iter()
            .any(|line| line.contains("col") && line.contains("val"))
    );
    assert!(
        projected_lines
            .iter()
            .any(|line| line.contains("a") && line.contains("b"))
    );
    assert!(projected_lines.iter().any(|line| line.contains("│")));
    assert!(
        projected_lines
            .iter()
            .any(|line| line.contains("alt (image: https://img.example/x.png)"))
    );

    // -- Setup & Fixtures: malformed markdown.
    let mut malformed = RuntimeCoordinator::new(120, 30, Some(true));
    let markdown = markdown_fixture("malformed.md");

    // -- Exec
    malformed.hydrate_transcript_from_records(reload_log([
        reloaded_assistant(markdown.as_str()),
        reloaded_turn_end(),
    ]));

    // -- Check: the message is not dropped.
    let malformed_blocks = malformed.state().transcript.entries();
    let assistant_entries = malformed_blocks
        .iter()
        .filter(|b| {
            matches!(
                b,
                TranscriptEntry::Message(message) if message.role == MessageRole::Assistant
            )
        })
        .collect::<Vec<_>>();
    assert!(!assistant_entries.is_empty());
    let projected_text: String = assistant_entries
        .iter()
        .flat_map(|b| crate::markdown::render_markdown_lines(&entry_text(b), None))
        .flat_map(|l| l.spans.into_iter())
        .map(|s| s.text)
        .collect();
    assert!(projected_text.contains("fn main() {"));

    // -- Setup & Fixtures: a memoized projection across repeated messages.
    let mut memoized = RuntimeCoordinator::new(120, 30, Some(true));
    let markdown = markdown_fixture("fenced_code_blocks.md");

    // -- Exec
    memoized.fold_narration(&inference_chunk(markdown.clone(), markdown.clone()));
    memoized.fold_narration(&inference_chunk(markdown.clone(), markdown.clone()));

    // -- Check: the second message replaces the first.
    assert_eq!(
        memoized
            .state()
            .transcript
            .entries()
            .iter()
            .filter(|b| matches!(
                b,
                TranscriptEntry::Message(message) if message.role == MessageRole::Assistant
            ))
            .count(),
        1
    );

    // -- Setup & Fixtures: resize reprojection.
    let mut driver = RenderLoopDriver::new(120, 30);
    let markdown = markdown_fixture("fenced_code_blocks.md");
    driver
        .coordinator_mut()
        .fold_narration(&inference_chunk(markdown.clone(), markdown.clone()));

    // -- Exec
    for (columns, rows) in [(100, 28), (140, 42), (80, 24)] {
        driver
            .advance(&[DriveEvent::Key(TerminalEvent::Resize(
                crate::interaction::input::TerminalResize { columns, rows },
            ))])
            .await?;
    }

    // -- Check: the resize path completes without error.
    Ok(())
}

/// An assistant message event sanitizes pseudo tags and control tags at
/// projection time.
#[test]
fn assistant_message_event_sanitizes_pseudo_and_control_tags() -> Result<()> {
    // -- Setup & Fixtures
    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));
    let text = "prefix\n[code:json]\n{\"ok\":true}\n[/code]\n<system-reminder>hidden</system-reminder>\nsuffix";

    // -- Exec
    coordinator.fold_narration(&inference_chunk(text.to_string(), text.to_string()));

    // -- Check
    let projected_lines: Vec<String> = coordinator
        .state()
        .transcript
        .entries()
        .iter()
        .filter(|b| {
            matches!(
                b,
                TranscriptEntry::Message(message) if message.role == MessageRole::Assistant
            )
        })
        .flat_map(|b| crate::markdown::render_markdown_lines(&entry_text(b), None))
        .map(|l| l.spans.iter().map(|s| s.text.as_str()).collect::<String>())
        .collect();
    assert!(projected_lines.iter().any(|l| l.contains("prefix")));
    assert!(
        projected_lines
            .iter()
            .any(|line| line.contains("{\"ok\":true}"))
    );
    assert!(projected_lines.iter().any(|l| l.contains("suffix")));
    assert!(!projected_lines.iter().any(|line| line.contains("[code:")));
    assert!(!projected_lines.iter().any(|line| line.contains("[/code]")));
    assert!(
        !projected_lines
            .iter()
            .any(|line| line.contains("<system-reminder>"))
    );
    assert!(!projected_lines.iter().any(|line| line.contains("hidden")));
    Ok(())
}

/// A reloaded log lands ONE entry per stored call: each row's completion body
/// comes from its own result data, and no row invents a card — the card's
/// content is the producer's, and the reloaded log carries no gate record.
#[test]
fn hydration_lands_one_entry_per_call_without_derived_cards() -> Result<()> {
    // -- Setup & Fixtures
    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));

    // -- Exec
    coordinator.hydrate_transcript_from_records(reload_log([
        reloaded_tool(
            "nu",
            r#"{"command":"ls"}"#,
            ToolOutcome::Success {
                text: "out".to_string(),
            },
        ),
        reloaded_tool(
            "read_file",
            r#"{"path":"a.txt"}"#,
            ToolOutcome::Success {
                text: "a.txt".to_string(),
            },
        ),
        reloaded_tool(
            "edit",
            r#"{"path":"b.rs"}"#,
            ToolOutcome::Success {
                text: r#"{"path":"b.rs","diff":"--- a\n+++ b\n"}"#.to_string(),
            },
        ),
        reloaded_turn_end(),
    ]));

    // -- Check: three tool entries, one per stored call.
    let entries = coordinator.state().transcript.entries();
    assert_eq!(entries.len(), 3, "one entry per stored call");
    let TranscriptEntry::Tool(nu) = &entries[0] else {
        return Err("expected Tool entry".into());
    };
    let TranscriptEntry::Tool(generic) = &entries[1] else {
        return Err("expected Tool entry".into());
    };
    let TranscriptEntry::Tool(edit) = &entries[2] else {
        return Err("expected Tool entry".into());
    };
    assert!(
        nu.preview.is_none(),
        "a hydrated row carries no card: the reloaded log keeps no gate record"
    );
    assert!(generic.preview.is_none(), "a generic tool draws no card");
    assert!(
        generic.result.is_none(),
        "a generic tool draws no completion body"
    );
    assert!(
        edit.preview.is_none(),
        "a log without gate facts derives no card"
    );
    assert!(
        edit.result.is_some(),
        "a call riding a result yields the result body"
    );
    Ok(())
}

/// Hydration does not duplicate lines on a single call, and an empty record log
/// leaves the empty-session behavior unchanged.
#[test]
fn coordinator_hydration_regression() -> Result<()> {
    // -- Setup & Fixtures
    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));

    // -- Exec
    coordinator.hydrate_transcript_from_records(reload_log([
        reloaded_prompt("dup-check"),
        reloaded_assistant("dup-check-reply"),
        reloaded_turn_end(),
    ]));

    // -- Check: no duplicate lines.
    let user_count = coordinator
        .state()
        .transcript
        .entries()
        .iter()
        .filter(|entry| entry_text(entry) == "dup-check")
        .count();
    let assistant_count = coordinator
        .state()
        .transcript
        .entries()
        .iter()
        .filter(|entry| entry_text(entry) == "dup-check-reply")
        .count();
    assert_eq!(user_count, 1);
    assert_eq!(assistant_count, 1);

    // -- Setup & Fixtures: an empty log.
    let mut empty = RuntimeCoordinator::new(120, 30, Some(true));

    // -- Exec
    empty.hydrate_transcript_from_records(Vec::<SessionRecord>::new());

    // -- Check: the empty-session behavior is unchanged.
    let state = empty.state();
    assert!(state.transcript.entries().is_empty());
    assert_eq!(state.phase, UiPhase::Idle);
    assert!(!state.input_locked);
    Ok(())
}
