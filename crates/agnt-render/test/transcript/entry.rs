//! Transcript entry tests: the tool entry's payload and the user turn's surface.

use super::{BannerEntry, MessageEntry, NoticeEntry, TaskEntry, ToolEntry, TranscriptEntry};
use crate::transcript::ir::{MessageRole, NoticeKind, RowSurface, ToolName};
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

/// The `nu` rail's timing line is a settle-time fact: a call that carries a
/// measure prints the measured time alone, and one that carries none — the call
/// still running, or a replayed session — prints the bound it was given. A `nu`
/// call that names no command, and every other tool, has no timing line here.
#[test]
fn test_entry_nu_summary_prints_the_measure_or_the_bound() -> Result<()> {
    // -- Setup & Fixtures: one `nu` entry per measure the drawer can see.
    let nu = |arguments: &str, elapsed_millis: Option<u64>| ToolEntry {
        call: ToolCall::new(ToolName("nu".to_string()), ToolSource::Builtin, arguments),
        preview: None,
        result: None,
        status: ItemStatus::Done,
        elapsed_millis,
    };
    let cases = [
        (
            nu(r#"{"command":"ls","timeout_seconds":30}"#, Some(1_200)),
            Some("⏱ 1.2s".to_string()),
            "a settled call prints the producer's measure alone",
        ),
        (
            nu(r#"{"command":"ls","timeout_seconds":30}"#, None),
            Some("⏱ 30s".to_string()),
            "a call with no measure prints the bound it was given",
        ),
        (
            nu(r#"{"command":"ls"}"#, Some(2_500)),
            Some("⏱ 2.5s".to_string()),
            "a call naming no bound still prints its own measure",
        ),
        (
            nu(r#"{"command":"ls"}"#, None),
            Some("⏱ 120s".to_string()),
            "the shared default bounds a call that names none",
        ),
        (
            nu(r#"{"script":"ls"}"#, Some(1_200)),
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
    };
    assert_eq!(read.nu_summary(), None);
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
