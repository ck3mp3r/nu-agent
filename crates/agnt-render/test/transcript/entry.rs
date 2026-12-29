//! Transcript entry tests: the tool entry's payload and the user turn's surface.

use super::{
    BannerEntry, MessageEntry, NoticeEntry, ReasoningEntry, TaskEntry, ToolEntry, TranscriptEntry,
};
use crate::transcript::ir::{
    ContentKind, Display, DisplaySection, MessageRole, NoticeKind, RowSurface, StyleHint, ToolName,
};
use crate::transcript::renderer::ItemStatus;
use agnt_kernel::{BuiltinKind, ToolCall, ToolKind, ToolSource};

pub(crate) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A tool entry carries its typed call, the preview and result displays, and
/// its status; the entry itself reports them unchanged. What kind of call it is
/// stays the call's own derivation: the entry stores no copy.
#[test]
fn test_entry_tool_entry_carries_call_preview_result_and_status() -> Result<()> {
    // -- Setup & Fixtures
    let call = ToolCall::new(
        ToolName("edit".to_string()),
        ToolSource::Closure,
        r#"{"path":"a.rs"}"#,
    );
    let entry = TranscriptEntry::Tool(ToolEntry {
        call: call.clone(),
        preview: None,
        result: None,
        status: ItemStatus::InProgress,
        elapsed_millis: None,
        requested_seconds: None,
    });

    // -- Exec & Check
    let TranscriptEntry::Tool(tool) = entry else {
        return Err("entry must be a tool entry".into());
    };
    assert_eq!(
        tool.call.kind(),
        ToolKind::Builtin(BuiltinKind::Edit),
        "the call classifies itself, on use"
    );
    assert_eq!(tool.call, call);
    assert!(tool.preview.is_none());
    assert!(tool.result.is_none());
    assert_eq!(tool.status, ItemStatus::InProgress);
    Ok(())
}

/// The message, task, notice, and banner entries carry their payload unchanged.
#[test]
fn test_entry_message_task_notice_banner_payloads() -> Result<()> {
    // -- Setup & Fixtures
    let message = TranscriptEntry::Message(MessageEntry {
        role: MessageRole::User,
        markdown: "hello".to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    });
    let task = TranscriptEntry::Task(TaskEntry {
        name: "Compaction".to_string(),
        summary: "auto".to_string(),
        status: ItemStatus::Done,
    });
    let notice = TranscriptEntry::Notice(NoticeEntry {
        kind: NoticeKind::System,
        text: "a system line".to_string(),
    });
    let banner = TranscriptEntry::Banner(BannerEntry {
        text: "logo".to_string(),
    });

    // -- Exec & Check
    let TranscriptEntry::Message(message) = message else {
        return Err("entry must be a message entry".into());
    };
    assert_eq!(message.role, MessageRole::User);
    assert_eq!(message.markdown, "hello");

    let TranscriptEntry::Task(task) = task else {
        return Err("entry must be a task entry".into());
    };
    assert_eq!(task.name, "Compaction");
    assert_eq!(task.summary, "auto");
    assert_eq!(task.status, ItemStatus::Done);

    let TranscriptEntry::Notice(notice) = notice else {
        return Err("entry must be a notice entry".into());
    };
    assert_eq!(notice.kind, NoticeKind::System);
    assert_eq!(notice.text, "a system line");

    let TranscriptEntry::Banner(banner) = banner else {
        return Err("entry must be a banner entry".into());
    };
    assert_eq!(banner.text, "logo");
    Ok(())
}

/// The `nu` rail's timing line reads three ways: a call the producer measured
/// prints `⏱ {measured}`, a call still running live prints the hourglass — the
/// exact two-codepoint sequence U+231B HOURGLASS and U+FE0E, the
/// text-presentation selector — with the bound it was given, and a call that
/// carries neither, a settled call with no measure or a replayed session, prints
/// no timing at all. A `nu` call that names no command, and every other tool, has
/// no timing line here.
#[test]
fn test_entry_nu_summary_prints_the_measure_or_the_bound() -> Result<()> {
    // -- Setup & Fixtures: one `nu` entry per timing the drawer can see.
    let nu = |arguments: &str, elapsed_millis: Option<u64>, requested: Option<u64>| ToolEntry {
        call: ToolCall::new(ToolName("nu".to_string()), ToolSource::Builtin, arguments),
        preview: None,
        result: None,
        status: ItemStatus::Done,
        elapsed_millis,
        requested_seconds: requested,
    };
    let cases = [
        (
            nu(
                r#"{"command":"ls","timeout_seconds":30}"#,
                Some(1_200),
                None,
            ),
            Some("⏱ 1.2s".to_string()),
            "a settled call prints the producer's measure alone",
        ),
        (
            nu(
                r#"{"command":"ls","timeout_seconds":30}"#,
                Some(1_200),
                Some(30),
            ),
            Some("⏱ 1.2s".to_string()),
            "the measure outranks the bound once the call settled",
        ),
        (
            nu(r#"{"command":"ls","timeout_seconds":30}"#, None, Some(30)),
            Some("\u{231b}\u{fe0e} 30s".to_string()),
            "a call still running live prints the bound it was given",
        ),
        (
            nu(r#"{"command":"ls"}"#, None, Some(120)),
            Some("\u{231b}\u{fe0e} 120s".to_string()),
            "a running call naming no bound prints the shared default",
        ),
        (
            nu(r#"{"command":"ls","timeout_seconds":30}"#, None, None),
            None,
            "a call with no measure and no bound prints no timing",
        ),
        (
            nu(r#"{"command":"ls"}"#, Some(2_500), None),
            Some("⏱ 2.5s".to_string()),
            "a call naming no bound still prints its own measure",
        ),
        (
            nu(r#"{"script":"ls"}"#, Some(1_200), Some(30)),
            None,
            "a call naming no command keeps the arrowed summary",
        ),
    ];

    // -- Exec & Check
    for (entry, expected, case) in cases {
        assert_eq!(entry.nu_summary(), expected, "{case}");
    }

    // -- Exec & Check: another tool's entry derives no `nu` timing line.
    let read = ToolEntry {
        call: ToolCall::new(
            ToolName("read".to_string()),
            ToolSource::Unknown,
            r#"{"path":"a.rs"}"#,
        ),
        preview: None,
        result: None,
        status: ItemStatus::Done,
        elapsed_millis: Some(1_200),
        requested_seconds: None,
    };
    assert_eq!(read.nu_summary(), None);
    Ok(())
}

/// WHEN the `nu` rail prints the bound a running call was given, THEN the
/// hourglass SHALL be the exact two-codepoint sequence U+231B HOURGLASS and
/// U+FE0E, the text-presentation selector: the bare hourglass draws coloured in
/// an emoji-capable terminal.
#[test]
fn test_entry_nu_summary_hourglass_is_the_text_presentation_sequence() -> Result<()> {
    // -- Setup & Fixtures
    let entry = ToolEntry {
        call: ToolCall::new(
            ToolName("nu".to_string()),
            ToolSource::Builtin,
            r#"{"command":"ls"}"#,
        ),
        preview: None,
        result: None,
        status: ItemStatus::InProgress,
        elapsed_millis: None,
        requested_seconds: Some(120),
    };

    // -- Exec
    let summary = entry
        .nu_summary()
        .ok_or("a running `nu` call prints the bound it was given")?;

    // -- Check
    let glyph = summary.chars().take(2).collect::<Vec<_>>();
    assert_eq!(
        glyph,
        ['\u{231b}', '\u{fe0e}'],
        "the hourglass is U+231B followed by U+FE0E, got {summary:?}"
    );
    assert_eq!(summary, "\u{231b}\u{fe0e} 120s");
    Ok(())
}

/// Every row a surface draws for a tool call: a call that draws a tailored line
/// of its own, and a call with no body under its rail, split in two — the name,
/// with the producer's measure behind the bullet only when the call was
/// measured, and the arrowed payload beneath it — while an identity rail, a `nu`
/// rail naming a command, and an anonymous call keep one row.
#[test]
fn test_entry_call_rows_split_the_no_preview_rail() -> Result<()> {
    // -- Setup & Fixtures
    let entry = |name: &str,
                 source: ToolSource,
                 arguments: &str,
                 result: Option<Display>,
                 elapsed_millis| ToolEntry {
        call: ToolCall::new(ToolName(name.to_string()), source, arguments),
        preview: None,
        result,
        status: ItemStatus::Done,
        elapsed_millis,
        requested_seconds: None,
    };
    let rows = |entry: &ToolEntry| -> Vec<String> {
        entry
            .call_rows()
            .iter()
            .map(|line| line.spans.iter().map(|span| span.text.as_str()).collect())
            .collect()
    };
    let display = || Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Code {
                language: "text".to_string(),
            },
            content: "rendered".to_string(),
            stats: None,
        }],
    };

    // -- Exec & Check: a measured call with no body carries the measure on the
    // name row and the arrowed payload on the row under it.
    let measured = entry(
        "tasks_send",
        ToolSource::Unknown,
        r#"{"target":"coder"}"#,
        None,
        Some(3),
    );
    assert_eq!(
        rows(&measured),
        ["tasks_send · ⏱ 3ms", r#"→ {"target":"coder"}"#],
        "a measured call with no body splits into the name row and the payload row"
    );
    let measured_rows = measured.call_rows();
    let measure = measured_rows
        .first()
        .and_then(|line| line.spans.last())
        .ok_or("the measure is a span")?;
    assert_eq!(
        measure.text, " · ⏱ 3ms",
        "the measure rides the name row as one `· `-separated segment"
    );
    assert_eq!(
        measure.hint,
        StyleHint::Muted,
        "the measure segment is muted"
    );

    // -- Exec & Check: an unmeasured call still splits, and the name row carries
    // no dangling separator.
    let running = entry(
        "tasks_send",
        ToolSource::Unknown,
        r#"{"target":"coder"}"#,
        None,
        None,
    );
    assert_eq!(
        rows(&running),
        ["tasks_send", r#"→ {"target":"coder"}"#],
        "an unmeasured call with no body splits with the name alone"
    );

    // -- Exec & Check: a `nu` call naming no command takes the arrow and splits
    // the same way, and never carries a measure.
    let nameless_command = entry(
        "nu",
        ToolSource::Builtin,
        r#"{"script":"ls"}"#,
        None,
        Some(1_200),
    );
    assert_eq!(
        rows(&nameless_command),
        ["nu", r#"→ {"script":"ls"}"#],
        "a `nu` call naming no command splits into the name row and the payload row"
    );

    // -- Exec & Check: a call with content keeps the identity rail, and the
    // measure rides behind it as one muted span.
    let identity = entry(
        "render_mermaid",
        ToolSource::Unknown,
        r#"{"content":"graph TD"}"#,
        Some(display()),
        Some(1_240),
    );
    assert_eq!(
        rows(&identity),
        ["render_mermaid · ⏱ 1.2s"],
        "the identity rail is one row, with the measure behind the bullet"
    );
    let identity_rows = identity.call_rows();
    let tail = identity_rows
        .first()
        .and_then(|line| line.spans.last())
        .ok_or("the tail is a span")?;
    assert_eq!(
        tail.hint,
        StyleHint::Muted,
        "the measure tail is one muted segment"
    );

    // -- Exec & Check: a builtin with a body of its own splits the same way —
    // the tailored line is its name and measure, and the payload sits under it.
    let with_body = entry(
        "read",
        ToolSource::Builtin,
        r#"{"path":"a.rs"}"#,
        Some(display()),
        Some(1_200),
    );
    assert_eq!(
        rows(&with_body),
        ["read · ⏱ 1.2s", "→ a.rs"],
        "a tailored call carrying a body splits over it"
    );

    // -- Exec & Check: the `nu` rail naming a command keeps one row and exactly
    // one measure segment, in its own summary.
    let nu = entry(
        "nu",
        ToolSource::Builtin,
        r#"{"command":"ls","timeout_seconds":30}"#,
        None,
        Some(1_200),
    );
    let nu_rows = rows(&nu);
    let nu_text = nu_rows.join("");
    assert_eq!(
        nu_rows,
        ["nu · ⏱ 1.2s"],
        "the `nu` rail naming a command keeps one row"
    );
    assert_eq!(
        nu_text.matches('⏱').count(),
        1,
        "the `nu` rail must carry exactly one measure segment: {nu_text:?}"
    );

    // -- Exec & Check: an unmeasured `nu` rail naming a command is its name row
    // alone — no timer, no separator, no timer stand-in.
    let nu_unmeasured = entry(
        "nu",
        ToolSource::Builtin,
        r#"{"command":"ls","timeout_seconds":30}"#,
        None,
        None,
    );
    let unmeasured_rows = rows(&nu_unmeasured);
    assert_eq!(
        unmeasured_rows,
        ["nu"],
        "an unmeasured `nu` rail is the name row alone"
    );
    assert_eq!(
        unmeasured_rows.join("").matches('⏱').count(),
        0,
        "an unmeasured `nu` rail carries no timer: {unmeasured_rows:?}"
    );

    // -- Exec & Check: an anonymous call has no identity to pair the payload
    // with, so it keeps the one muted summary row.
    let anonymous = entry(
        "",
        ToolSource::Unknown,
        r#"{"target":"coder"}"#,
        None,
        Some(3),
    );
    assert_eq!(
        rows(&anonymous),
        [r#"→ ⏱ 3ms {"target":"coder"}"#],
        "an anonymous call keeps its muted summary alone"
    );
    Ok(())
}

/// WHEN a reasoning rail settles with a producer measure, THEN its one-liner
/// SHALL carry the `⏱` clock glyph inside the muted summary; a redacted rail
/// SHALL keep the withheld placeholder, and an unmeasured rail SHALL keep the
/// name alone.
#[test]
fn test_entry_reasoning_call_row_carries_the_clock_glyph() -> Result<()> {
    // -- Setup & Fixtures
    let entry = |thinking: Option<&str>, redacted, elapsed_millis| ReasoningEntry {
        status: ItemStatus::Done,
        thinking: thinking.map(str::to_string),
        redacted,
        elapsed_millis,
    };
    let measured = entry(Some("a thought"), false, Some(1_200));
    let withheld = entry(None, true, Some(700));
    let unmeasured = entry(Some("a thought"), false, None);
    let text = |entry: &ReasoningEntry| -> String {
        entry
            .call_row()
            .spans
            .iter()
            .map(|span| span.text.as_str())
            .collect()
    };

    // -- Exec & Check: the measured rail carries the glyph in its muted summary.
    let line = measured.call_row();
    assert_eq!(text(&measured), "Thinking · ⏱ 1.2s");
    let summary = line.spans.last().ok_or("the summary is a span")?;
    assert_eq!(
        summary.hint,
        StyleHint::Muted,
        "the measure sits in one muted segment"
    );

    // -- Exec & Check: a redacted rail keeps the placeholder and no glyph.
    let withheld_text = text(&withheld);
    assert_eq!(withheld_text, "Thinking · thinking withheld");
    assert!(
        !withheld_text.contains('⏱'),
        "a withheld rail carries no measure: {withheld_text:?}"
    );

    // -- Exec & Check: a rail with no measure draws the name alone.
    assert_eq!(text(&unmeasured), "Thinking");
    Ok(())
}

/// The footer facts are slots: an entry carries exactly the facts its producer
/// holds, so no fact at all means no footer, and any one real fact means one.
#[test]
fn test_entry_message_has_footer_follows_the_facts() -> Result<()> {
    // -- Setup & Fixtures
    let entry = |timestamp_millis, model: Option<&str>, agent: Option<&str>| MessageEntry {
        role: MessageRole::User,
        markdown: "hi".to_string(),
        timestamp_millis,
        model: model.map(str::to_string),
        agent: agent.map(str::to_string),
    };
    let cases = [
        (entry(None, None, None), false),
        (entry(Some(1_700_000_000_000), None, None), true),
        (entry(None, Some("openai/gpt-5"), None), true),
        (entry(None, None, Some("coder")), true),
        (
            entry(Some(1_700_000_000_000), Some("openai/gpt-5"), Some("coder")),
            true,
        ),
        // A slot holding an empty identity is unknown, not a segment.
        (entry(None, Some(""), None), false),
    ];

    // -- Exec & Check
    for (entry, expected) in cases {
        assert_eq!(entry.has_footer(), expected, "has_footer of {entry:?}");
    }
    Ok(())
}

/// WHEN an assistant turn carries facts, THEN it SHALL carry no footer: the
/// composition describes the prompt that was sent, not the reply.
#[test]
fn test_entry_message_assistant_carries_no_footer() -> Result<()> {
    // -- Setup & Fixtures
    let mut entry = MessageEntry {
        role: MessageRole::User,
        markdown: "hi".to_string(),
        timestamp_millis: Some(1_700_000_000_000),
        model: Some("openai/gpt-5".to_string()),
        agent: Some("coder".to_string()),
    };
    assert!(entry.has_footer(), "the fixture carries every fact");

    // -- Exec
    entry.role = MessageRole::Assistant;

    // -- Check
    assert!(
        !entry.has_footer(),
        "the reply owns no footer for the prompt's facts"
    );
    Ok(())
}

/// WHEN a user turn projects its rows, THEN every row SHALL name the user
/// surface; assistant prose SHALL name none. The entry owns the surface its role
/// paints, so no surface assigns it of its own.
#[test]
fn test_entry_message_lines_name_the_user_surface() -> Result<()> {
    // -- Setup & Fixtures
    let message = |role| MessageEntry {
        role,
        markdown: "two lines\n\nof prose".to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    };

    // -- Exec
    let user = message(MessageRole::User).lines(Some(80));
    let assistant = message(MessageRole::Assistant).lines(Some(80));

    // -- Check
    assert!(!user.is_empty(), "the turn projects rows");
    for row in &user {
        assert_eq!(row.surface, Some(RowSurface::User), "{row:?}");
    }
    for row in &assistant {
        assert_eq!(row.surface, None, "{row:?}");
    }
    Ok(())
}
