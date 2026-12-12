//! Transcript entry tests: the tool entry's payload and the entry padding.

use super::{BannerEntry, MessageEntry, NoticeEntry, TaskEntry, ToolEntry, TranscriptEntry};
use crate::transcript::ir::{
    ContentKind, Display, DisplaySection, MessageRole, NoticeKind, ToolName,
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

/// Component-owned padding: prose, notices, and banners are flush — the pair
/// table carries their spacing. A tool entry whose display paints a code or
/// diff surface closes with one blank row below its band. The padding is the
/// entry's own property, derived from its payload — never a renderer heuristic.
#[test]
fn test_entry_padding_belongs_to_the_entry() -> Result<()> {
    // -- Setup & Fixtures
    let call = ToolCall::new(ToolName("read".to_string()), ToolSource::Unknown, "");
    let cases = [
        (
            TranscriptEntry::Message(MessageEntry {
                role: MessageRole::User,
                markdown: "hi".to_string(),
                timestamp_millis: None,
                model: None,
                agent: None,
            }),
            (0usize, 0usize),
        ),
        (
            TranscriptEntry::Message(MessageEntry {
                role: MessageRole::Assistant,
                markdown: "hi".to_string(),
                timestamp_millis: None,
                model: None,
                agent: None,
            }),
            (0, 0),
        ),
        (
            TranscriptEntry::Tool(ToolEntry {
                call,
                preview: None,
                result: None,
                status: ItemStatus::Done,
                elapsed_millis: None,
            }),
            (0, 0),
        ),
        (
            TranscriptEntry::Tool(ToolEntry {
                call: ToolCall::new(ToolName("nu".to_string()), ToolSource::Unknown, ""),
                preview: None,
                result: Some(Display {
                    title: None,
                    sections: vec![DisplaySection {
                        label: None,
                        kind: ContentKind::Code {
                            language: "nu".to_string(),
                        },
                        content: "ls".to_string(),
                        stats: None,
                    }],
                }),
                status: ItemStatus::Done,
                elapsed_millis: None,
            }),
            (0, 0),
        ),
        (
            TranscriptEntry::Tool(ToolEntry {
                call: ToolCall::new(ToolName("nu".to_string()), ToolSource::Unknown, ""),
                preview: Some(Display {
                    title: None,
                    sections: vec![DisplaySection {
                        label: None,
                        kind: ContentKind::Code {
                            language: "nu".to_string(),
                        },
                        content: "ls".to_string(),
                        stats: None,
                    }],
                }),
                result: None,
                status: ItemStatus::InProgress,
                elapsed_millis: None,
            }),
            (0, 1),
        ),
        (
            TranscriptEntry::Tool(ToolEntry {
                call: ToolCall::new(ToolName("edit".to_string()), ToolSource::Unknown, ""),
                preview: None,
                result: Some(Display {
                    title: None,
                    sections: vec![DisplaySection {
                        label: None,
                        kind: ContentKind::Diff {
                            language: "diff".to_string(),
                            path: "a.rs".to_string(),
                        },
                        content: "@@ -1 +1 @@".to_string(),
                        stats: None,
                    }],
                }),
                status: ItemStatus::Done,
                elapsed_millis: None,
            }),
            (0, 1),
        ),
        (
            TranscriptEntry::Notice(NoticeEntry {
                kind: NoticeKind::System,
                text: "note".to_string(),
            }),
            (0, 0),
        ),
        (
            TranscriptEntry::Banner(BannerEntry {
                text: "logo".to_string(),
            }),
            (0, 0),
        ),
    ];

    // -- Exec & Check
    for (entry, expected) in cases {
        assert_eq!(entry.padding(), expected, "padding of {entry:?}");
    }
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
        role: MessageRole::Assistant,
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
    ];

    // -- Exec & Check
    for (entry, expected) in cases {
        assert_eq!(entry.has_footer(), expected, "has_footer of {entry:?}");
    }
    Ok(())
}
