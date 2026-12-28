//! The tool view's pure support transforms: a display built from a call and the
//! one datum its producer supplied, and the segments a rail is composed from.
//!
//! Nothing here reads a call's fields: a transform either takes the arguments
//! text the call hands it or receives the value a [`ToolView`](super::ToolView)
//! method derived. The row and card vocabulary lives in
//! [`super`](crate::tool_view).

use agnt_kernel::builtin::{BuiltinKind, ToolKind};
use agnt_kernel::{ToolCall, ToolStatus};

use crate::transcript::ir::{ContentLine, Display, DisplayStats, Span, StyleHint};

use super::ToolView;

// region:    --- Functions

/// Whether the call draws a tailored line of its own: the builtins whose rail
/// names the path, pattern, url or command the call works on, rather than the
/// generic arguments summary.
pub(super) fn is_tailored(kind: ToolKind) -> bool {
    matches!(
        kind,
        ToolKind::Builtin(
            BuiltinKind::Read
                | BuiltinKind::Edit
                | BuiltinKind::Glob
                | BuiltinKind::Grep
                | BuiltinKind::Http
                | BuiltinKind::Nu
        )
    )
}

/// The completion body of an `edit`: the unified diff it made, with its stats
/// row.
///
/// Only a `Success` draws one. A failed or cancelled call's text is the
/// producer's sentence, not a diff, so drawing it would put prose inside a diff
/// block under a false `files=1` row — the body answers `None` and the surface
/// keeps the sentence on its own row.
///
/// A session stored before the face change carries the tool's whole JSON answer
/// as its outcome text, so that shape is read first: the recorded card, with the
/// path and the counters it was drawn with, replays unchanged. Otherwise the
/// face IS the diff — the path comes from the call's own arguments, and the
/// counters are counted from the text, because no producer stated them.
pub(super) fn edit_body(
    call: &ToolCall,
    content: Option<&str>,
    status: ToolStatus,
) -> Option<Display> {
    if status != ToolStatus::Success {
        return None;
    }
    if let Some(legacy) = legacy_edit_card(call, content?) {
        return Some(legacy);
    }
    let path = call.argument_text("path")?;
    let diff = content?.to_string();
    let stats = counted_stats(&diff);
    Some(Display::diff(path, diff, Some(stats)))
}

/// The pre-run card of an `edit`: the producer's proposed diff, over the path
/// the call names.
pub(super) fn edit_card(call: &ToolCall, content: Option<&str>) -> Option<Display> {
    let path = call.argument_text("path")?;
    Some(Display::diff(path, content?.to_string(), None))
}

/// The pre-run card of a `nu` call: the command the producer extracted from the
/// call's arguments at gate time. The content is the producer's — the drawer
/// renders it, and never reads the call's arguments for it.
pub(super) fn nu_card(content: Option<&str>) -> Option<Display> {
    Some(Display::code("nu", content?.to_string()))
}

/// The completion body of a plugin tool: the `display` field of the
/// `{ result, display }` record its command answered. The tool's result is its
/// own JSON, so the drawer parses it — the tool kind says the text is JSON, and
/// no producer had to sniff it. A result that is not a JSON object, or carries
/// no string `display`, draws no body: `display`'s presence is the whole
/// visual-versus-silent signal.
pub(super) fn verbatim_body(content: Option<&str>) -> Option<Display> {
    let result: serde_json::Value = serde_json::from_str(content?).ok()?;
    let display = result.get("display")?.as_str()?;
    Some(Display::verbatim(display.to_string()))
}

/// The pre-run card of a plugin tool: the terminal text its `preview` command
/// rendered. The producer supplies the whole card, so a call without one draws
/// the rail.
pub(super) fn verbatim_card(content: Option<&str>) -> Option<Display> {
    Some(Display::verbatim(content?.to_string()))
}

/// One argument value, as the display name shows it. A string is written as
/// itself, a scalar as its JSON text, and a composite as compact JSON; any
/// value longer than 60 characters is cut there and marked with an ellipsis.
pub(super) fn format_arg_value(value: &serde_json::Value) -> String {
    const MAX_LEN: usize = 60;
    let rendered = match value {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Bool(flag) => flag.to_string(),
        serde_json::Value::Number(number) => number.to_string(),
        serde_json::Value::Object(_) | serde_json::Value::Array(_) => {
            serde_json::to_string(value).unwrap_or_else(|_| "{}".to_string())
        }
        serde_json::Value::Null => String::new(),
    };
    if rendered.chars().count() > MAX_LEN {
        let mut cut = rendered.chars().take(MAX_LEN).collect::<String>();
        cut.push('…');
        return cut;
    }
    rendered
}

// endregion: --- Functions

// region:    --- Rows

/// Push the row's measure as one muted segment, spaced from what stands before
/// it.
pub(super) fn push_measure(spans: &mut Vec<Span>, measure: Option<&str>) {
    if let Some(measure) = measure {
        spans.push(Span::new(format!(" {measure}"), StyleHint::Muted));
    }
}

/// The name line of a call whose rail stands alone: the name, and the measure
/// beside it as one `· `-separated segment when the call carries one.
pub(super) fn name_line(name: &str, measure: Option<&str>) -> ContentLine {
    let mut spans = vec![Span::new(name.to_string(), StyleHint::Emphasis)];
    if let Some(measure) = measure {
        spans.push(Span::new(format!(" · {measure}"), StyleHint::Muted));
    }
    ContentLine::from_spans(spans)
}

/// The payload line of a call that splits: the drawer's arrow and the call's own
/// text, muted, under the name.
pub(super) fn payload_line(prefix: &str, summary: &str) -> ContentLine {
    ContentLine::from_spans(vec![
        Span::new(prefix.to_string(), StyleHint::Muted),
        Span::new(format!(" {summary}"), StyleHint::Muted),
    ])
}

// endregion: --- Rows

// region:    --- Support

/// The card a stored session recorded before the face change: the `edit`
/// answer's own JSON, with the path and the stats it carried. A text that is
/// not that shape — or carries no string `diff` — is not a recorded card.
fn legacy_edit_card(call: &ToolCall, content: &str) -> Option<Display> {
    let result: serde_json::Value = serde_json::from_str(content).ok()?;
    let diff = result.get("diff").and_then(|value| value.as_str())?;
    let path = result
        .get("path")
        .and_then(|value| value.as_str())
        .map(str::to_string)
        .or_else(|| call.argument_text("path"))?;
    let stats = result.get("stats").and_then(parse_stats);
    Some(Display::diff(path, diff.to_string(), stats))
}

/// The counters a plain diff face implies: one file, and the lines it adds and
/// removes. A unified diff's `+++` and `---` rows name the file, so they are not
/// counted. Nothing else about a face is known — no truncation, no omission —
/// and those fields stay unset.
fn counted_stats(diff: &str) -> DisplayStats {
    let mut insertions = 0;
    let mut deletions = 0;
    for line in diff.lines() {
        if line.starts_with("+++") || line.starts_with("---") {
            continue;
        }
        if line.starts_with('+') {
            insertions += 1;
        } else if line.starts_with('-') {
            deletions += 1;
        }
    }
    DisplayStats {
        files_changed: Some(1),
        insertions: Some(insertions),
        deletions: Some(deletions),
        ..DisplayStats::default()
    }
}

/// The counters a result payload reports, when it reports any.
fn parse_stats(stats: &serde_json::Value) -> Option<DisplayStats> {
    let stats = stats.as_object()?;
    let read = |key: &str| {
        stats
            .get(key)
            .and_then(serde_json::Value::as_u64)
            .map(|v| v as usize)
    };
    Some(DisplayStats {
        files_changed: read("files_changed"),
        insertions: read("insertions"),
        deletions: read("deletions"),
        diff_truncated: stats
            .get("diff_truncated")
            .and_then(serde_json::Value::as_bool),
        omitted_files: read("omitted_files"),
        omitted_hunks: read("omitted_hunks"),
    })
}

// endregion: --- Support
