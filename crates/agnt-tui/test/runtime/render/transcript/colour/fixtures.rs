//! The session the colour oracle draws, and the roles it paints.
//!
//! One record of every kind whose rows carry a role the two surfaces resolve:
//! a compaction block on the compaction lane, a system notice on the notice
//! lane, an assistant turn whose markdown carries the inline roles and a code
//! fence, the user's prompt on the user lane, and an edit whose diff carries the
//! hunk header, the file headers, and the muted line-number gutter.

use agnt_kernel::{
    CompactionRecord, CompactionSource, InferenceId, InferenceRecord, NoticeKind, NoticeRecord,
    PromptRecord, PromptStamps, SessionId, SessionLifecycle, SessionRecord, ToolCall, ToolOutcome,
    ToolRecord, ToolSource, Usage,
};

// region:    --- Session

/// The session both surfaces draw at the oracle's width.
pub(super) fn fixture() -> Vec<SessionRecord> {
    let mut records = vec![session_started()];
    records.push(SessionRecord::Compaction(CompactionRecord::Started {
        source: CompactionSource::Auto,
    }));
    records.push(SessionRecord::Notice(NoticeRecord {
        kind: NoticeKind::System,
        text: NOTICE.to_string(),
    }));
    records.extend(assistant_turn());
    records.push(prompt_record());
    records.extend(edit_call());
    records
}

/// The session boundary a fresh start publishes: the pane paints its boot chrome
/// from it, and the drawer folds no row of it into the compared rows.
fn session_started() -> SessionRecord {
    SessionRecord::Session(SessionLifecycle::Started {
        session_id: SessionId::new("session-1"),
        hydrated: false,
    })
}

/// The assistant turn: one reply whose markdown carries the inline roles and a
/// code fence.
fn assistant_turn() -> Vec<SessionRecord> {
    let inference = InferenceId::mint();
    vec![
        SessionRecord::Inference(InferenceRecord::Started { inference }),
        SessionRecord::Inference(InferenceRecord::Chunk {
            inference,
            delta: REPLY.to_string(),
            aggregated: REPLY.to_string(),
        }),
        SessionRecord::Inference(InferenceRecord::Completed {
            usage: Usage {
                input_tokens: 12,
                output_tokens: 8,
                total_tokens: Some(20),
                reasoning_tokens: None,
                cost: None,
                cost_complete: false,
            },
        }),
    ]
}

/// The prompt the user submitted: the user lane's own row and its footer.
fn prompt_record() -> SessionRecord {
    SessionRecord::Prompt(PromptRecord {
        text: PROMPT.to_string(),
        stamps: PromptStamps {
            millis: None,
            model: Some("openai/gpt-5".to_string()),
            agent: Some("default".to_string()),
        },
        task_id: None,
    })
}

/// The edit call: gated with its preview and then completed with the diff it
/// made, so the card bodies the diff rows.
fn edit_call() -> Vec<SessionRecord> {
    let call = ToolCall::new(
        "edit",
        ToolSource::Builtin,
        r#"{"path":"src/planner.rs"}"#.to_string(),
    );
    vec![
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        SessionRecord::Tool(ToolRecord::Completed {
            call,
            outcome: ToolOutcome::Success {
                text: EDIT_DIFF.to_string(),
            },
            elapsed_millis: Some(40),
        }),
    ]
}

// endregion: --- Session

// region:    --- Text

/// The notice the system lane speaks.
pub(super) const NOTICE: &str = "the system notice speaks";

/// The prompt the user submitted.
pub(super) const PROMPT: &str = "what changed in the drawer?";

/// The assistant's reply: one line per markdown role the transcript paints.
pub(super) const REPLY: &str = r#"# a heading line

loud **bold** and *italic* and ***both*** and `inline` code.

- a listed item

> a quoted aside

a [link](https://example.test) here.

```rust
let names: Vec<u8> = tally(7); // a comment
```
"#;

/// The diff the edit made: one hunk, narrow enough for the oracle's width.
pub(super) const EDIT_DIFF: &str =
    "--- a/src/planner.rs\n+++ b/src/planner.rs\n@@ -1 +1 @@\n-old line\n+new line\n";

// endregion: --- Text

// region:    --- Probes

/// One role the fixture paints, named by the text that carries it on both
/// surfaces.
pub(super) struct Probe {
    /// The role, as the report names it.
    pub(super) role: &'static str,
    /// The text the role paints: unique in the fixture's frame.
    pub(super) needle: &'static str,
}

/// Every role the fixture carries a probe for, one needle each.
///
/// The list pins the roles a session's own content reaches: the prose lanes, the
/// tool and compaction call rows, the diff's frame, and the markdown elements the
/// assistant's reply spells out. A role that paints no content span of its own —
/// the lane markers and the status glyph, whose glyphs the clock moves — is out of
/// reach here and stays pinned by each surface's own table; so is `Banner`, which
/// no session record paints in either transcript stream.
pub(super) const PROBES: [Probe; 20] = [
    Probe {
        role: "Normal on the system lane",
        needle: NOTICE,
    },
    Probe {
        role: "Normal on the user lane",
        needle: PROMPT,
    },
    Probe {
        role: "Normal on the assistant lane",
        needle: "here.",
    },
    Probe {
        role: "Emphasis on the compaction lane",
        needle: "Compaction",
    },
    Probe {
        role: "Muted on the compaction lane",
        needle: "auto",
    },
    Probe {
        role: "Emphasis on the tool lane",
        needle: "edit",
    },
    Probe {
        role: "Muted on the tool lane",
        needle: "→ src/planner.rs",
    },
    Probe {
        role: "Muted, the diff line-number gutter",
        needle: "-   1",
    },
    Probe {
        role: "Meta, a diff file header",
        needle: "--- a/",
    },
    Probe {
        role: "DiffHunk",
        needle: "@@",
    },
    Probe {
        role: "MdHeading",
        needle: "a heading line",
    },
    Probe {
        role: "MdBold",
        needle: "bold",
    },
    Probe {
        role: "MdItalic",
        needle: "italic",
    },
    Probe {
        role: "MdBoldItalic",
        needle: "both",
    },
    Probe {
        role: "MdInlineCode",
        needle: "inline",
    },
    Probe {
        role: "MdQuote",
        needle: "a quoted aside",
    },
    Probe {
        role: "MdLink",
        needle: "link",
    },
    Probe {
        role: "MdLinkUrl",
        needle: "example.test",
    },
    Probe {
        role: "MdListMarker",
        needle: "\u{2022} ",
    },
    Probe {
        role: "MdCodeKeyword",
        needle: "let",
    },
];

// endregion: --- Probes

// region:    --- Marker probes

/// One lane marker the fixture paints, named by the glyph both surfaces paint for
/// it and the column its lane reserves ahead of the glyph.
pub(super) struct MarkerProbe {
    /// The lane, as the report names it.
    pub(super) role: &'static str,
    /// The marker glyph.
    pub(super) marker: &'static str,
    /// The column the glyph sits at: the lane's cursor slot stands ahead of it.
    pub(super) column: usize,
}

/// Every lane marker the fixture paints a glyph for: the user rail, the tool and
/// compaction marks, and the notice lane's dot.
///
/// A lane that blanks its marker — the assistant's — paints no glyph for the
/// instrument to address, and the banner lane paints no row in either transcript
/// stream at all. Both answers are named instead by the inventory in this crate's
/// catalog tests, which no record is needed for.
pub(super) const MARKER_PROBES: [MarkerProbe; 4] = [
    MarkerProbe {
        role: "the user rail",
        marker: "╎",
        column: 0,
    },
    MarkerProbe {
        role: "the tool lane marker",
        marker: "⚙",
        column: 2,
    },
    MarkerProbe {
        role: "the compaction lane marker",
        marker: "≡",
        column: 2,
    },
    MarkerProbe {
        role: "the notice lane marker",
        marker: "·",
        column: 2,
    },
];

// endregion: --- Marker probes
