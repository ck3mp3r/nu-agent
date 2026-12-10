//! The tool view seam: one implementation for every tool call.
//!
//! A tool is identity, input and output. What that looks like on screen is this
//! crate's business: the `ToolView` impl on `ToolCall` builds the call line, the
//! result body and the pre-run card from the call and the tool's result. The
//! dispatch is the kind match inside those methods, so a tool that draws is one
//! more arm there and never teaches a downstream call site a new branch.

use agnt_kernel::{BuiltinKind, ToolCall, ToolKind, ToolStatus};

use crate::call_line;
use crate::tool_args::{nu_command_from_args, parse_json_string_field, summarize_tool_arguments};
use crate::transcript::ir::{ContentKind, Display, DisplaySection, DisplayStats};

// region:    --- Types

/// The rows a surface draws for a tool call.
///
/// A tool is identity, input and output. The drawer is the only layer that knows
/// how to turn those into rows, so the drawing lives here as an extension of the
/// call: every surface prints `call.call_line()`, and no surface matches a kind,
/// a name, or a string.
///
/// Dispatch is static: the concrete type is [`ToolCall`], known at every call
/// site, so nothing goes through a vtable. The kind itself is derived on use —
/// the call's name is the identity and a stored copy could drift from it.
pub trait ToolView {
    /// The single row a surface draws for the call: the drawer's own prefix and
    /// the call's own text. The prefix is a per-tool decision — a `nu` call's
    /// row is its clock, every other tool takes the arrow — so no surface adds
    /// or strips a glyph of its own.
    fn call_line(&self) -> String;

    /// The call's text, without the drawer's prefix. Every surface that shows a
    /// call without drawing a prefix of its own — a terminal row that prints its
    /// own marker, a client that titles the call — reads this instead of
    /// stripping a glyph back off a rendered line.
    fn call_text(&self) -> String;

    /// The tool's display identity: `name(key=value, …)`, derived from the
    /// call's own arguments. The record carries the call, never this string, so
    /// every surface that names a tool names it the same way.
    fn display_name(&self) -> String;

    /// The compact identity rail for a call that carries content under it, when
    /// the content takes the rail's place.
    ///
    /// `carries_content` says the entry has a card or a completion body to draw
    /// next: `result.or(preview)`, the one slot the surface holds. For a call
    /// whose rail would only be the raw-arguments summary, that content is what
    /// the arguments were going to say, so the rail becomes the tool's name
    /// alone and `Some(name)` is answered. A call with a tailored line of its
    /// own — `edit` names its path, `nu` its command — keeps that line, and a
    /// call with no content keeps it too: both answer `None`, and the surface
    /// draws [`ToolView::call_line`].
    fn identity_rail(&self, carries_content: bool) -> Option<String>;

    /// The body a surface draws for the tool's result: `content` is the result
    /// text the record carries, the one content face there is, and `status` is
    /// the call's disposition. A tool whose result is JSON — its kind says so —
    /// has that text parsed here, because the drawer knows the shape by knowing
    /// the tool; no producer classified the text to tell it. `None` when the tool
    /// draws no result body, and for a call that failed or produced no result: a
    /// failure's text is the producer's sentence, never a result to draw.
    fn result_body(&self, _content: Option<&str>, _status: ToolStatus) -> Option<Display> {
        None
    }

    /// The card a surface draws before the call runs. `content` is the one datum
    /// only the producer can supply (an edit's proposed diff); everything else
    /// comes from the call's own arguments. `None` when the tool draws no card.
    fn preview_body(&self, _content: Option<&str>) -> Option<Display> {
        None
    }
}

// endregion: --- Types

// region:    --- Impls

impl ToolView for ToolCall {
    /// The prefix is this drawer's per-tool decision, and the one `match` that
    /// makes it: a `nu` call's row is its own clock (the command renders in the
    /// preview block, so the row carries the time it may run for), and every
    /// other tool takes the arrow before its text. A `nu` call that names no
    /// command has no clock to draw and takes the arrowed summary too. The only
    /// thing compared is the call's own kind and whether its arguments name a
    /// command — never a name's text, never a rendered line.
    fn call_line(&self) -> String {
        match self.kind() {
            ToolKind::Builtin(BuiltinKind::Nu)
                if nu_command_from_args(&self.arguments).is_some() =>
            {
                self.call_text()
            }
            ToolKind::Builtin(_) | ToolKind::Other => format!("→ {}", self.call_text()),
        }
    }

    /// A tailored text for the builtins that have one; every other builtin and
    /// every tool from an open set — a closure or MCP tool — takes the generic
    /// JSON summary.
    fn call_text(&self) -> String {
        let arguments = self.arguments.as_str();
        match self.kind() {
            ToolKind::Builtin(BuiltinKind::Read) => call_line::read(arguments),
            ToolKind::Builtin(BuiltinKind::Edit) => call_line::edit(arguments),
            ToolKind::Builtin(BuiltinKind::Glob) => call_line::glob(arguments),
            ToolKind::Builtin(BuiltinKind::Grep) => call_line::grep(arguments),
            ToolKind::Builtin(BuiltinKind::Http) => call_line::http(arguments),
            ToolKind::Builtin(BuiltinKind::Nu) => call_line::nu(arguments),
            ToolKind::Builtin(_) | ToolKind::Other => summarize_tool_arguments(arguments),
        }
    }

    /// The tool's display identity: the name, and the arguments it was called
    /// with as `key=value` pairs in key order. Arguments that are not a JSON
    /// object, and an object with nothing to show, leave the bare name.
    fn display_name(&self) -> String {
        let Ok(arguments) = serde_json::from_str::<serde_json::Value>(&self.arguments) else {
            return self.name.0.clone();
        };
        let Some(object) = arguments.as_object() else {
            return self.name.0.clone();
        };
        let mut entries: Vec<(String, String)> = Vec::new();
        for (key, value) in object {
            if value.is_null() {
                continue;
            }
            entries.push((key.clone(), format_arg_value(value)));
        }
        if entries.is_empty() {
            return self.name.0.clone();
        }
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        let arguments = entries
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("{}({arguments})", self.name.0)
    }

    /// The compact identity rail: the tool's own name, and only for the calls
    /// whose rail is otherwise the generic arguments summary. The tailored
    /// builtins keep their lines — the path or command they name is already the
    /// identity a reader needs — and a call with no content keeps them too.
    fn identity_rail(&self, carries_content: bool) -> Option<String> {
        let tailored = matches!(
            self.kind(),
            ToolKind::Builtin(
                BuiltinKind::Read
                    | BuiltinKind::Edit
                    | BuiltinKind::Glob
                    | BuiltinKind::Grep
                    | BuiltinKind::Http
                    | BuiltinKind::Nu
            )
        );
        (carries_content && !tailored).then(|| self.name.0.clone())
    }

    fn result_body(&self, content: Option<&str>, status: ToolStatus) -> Option<Display> {
        match self.kind() {
            ToolKind::Builtin(BuiltinKind::Edit) => edit_body(self, content, status),
            // A plugin tool answers `{ result, display }`; `display` is the
            // preformatted text its own command rendered.
            ToolKind::Other => verbatim_body(content),
            ToolKind::Builtin(_) => None,
        }
    }

    fn preview_body(&self, content: Option<&str>) -> Option<Display> {
        match self.kind() {
            ToolKind::Builtin(BuiltinKind::Nu) => nu_card(content),
            ToolKind::Builtin(BuiltinKind::Edit) => edit_card(self, content),
            // A plugin tool's card is the terminal text its `preview` command
            // rendered; a call without one keeps the call rail, as an MCP or
            // closure tool does.
            ToolKind::Other => verbatim_card(content),
            ToolKind::Builtin(_) => None,
        }
    }
}

// endregion: --- Impls

// region:    --- Support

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
fn edit_body(call: &ToolCall, content: Option<&str>, status: ToolStatus) -> Option<Display> {
    if status != ToolStatus::Success {
        return None;
    }
    if let Some(legacy) = legacy_edit_card(call, content?) {
        return Some(legacy);
    }
    let path = parse_json_string_field(&call.arguments, "path")?;
    let diff = content?.to_string();
    let stats = counted_stats(&diff);
    Some(diff_display(path, diff, Some(stats)))
}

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
        .or_else(|| parse_json_string_field(&call.arguments, "path"))?;
    let stats = result.get("stats").and_then(parse_stats);
    Some(diff_display(path, diff.to_string(), stats))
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

/// The pre-run card of an `edit`: the producer's proposed diff, over the path
/// the call names.
fn edit_card(call: &ToolCall, content: Option<&str>) -> Option<Display> {
    let path = parse_json_string_field(&call.arguments, "path")?;
    Some(diff_display(path, content?.to_string(), None))
}

/// The pre-run card of a `nu` call: the command the producer extracted from the
/// call's arguments at gate time. The content is the producer's — the drawer
/// renders it, and never reads the call's arguments for it.
fn nu_card(content: Option<&str>) -> Option<Display> {
    Some(Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Code {
                language: "nu".to_string(),
            },
            content: content?.to_string(),
            stats: None,
        }],
    })
}

/// The completion body of a plugin tool: the `display` field of the
/// `{ result, display }` record its command answered. The tool's result is its
/// own JSON, so the drawer parses it — the tool kind says the text is JSON, and
/// no producer had to sniff it. A result that is not a JSON object, or carries
/// no string `display`, draws no body: `display`'s presence is the whole
/// visual-versus-silent signal.
fn verbatim_body(content: Option<&str>) -> Option<Display> {
    let result: serde_json::Value = serde_json::from_str(content?).ok()?;
    let display = result.get("display")?.as_str()?;
    Some(verbatim_display(display))
}

/// The pre-run card of a plugin tool: the terminal text its `preview` command
/// rendered. The producer supplies the whole card, so a call without one draws
/// the rail.
fn verbatim_card(content: Option<&str>) -> Option<Display> {
    Some(verbatim_display(content?))
}

/// One verbatim section: preformatted terminal text the producer already
/// rendered. The drawer adds no language and no highlight; the section's kind
/// says how to paint it.
fn verbatim_display(text: &str) -> Display {
    Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Verbatim,
            content: text.to_string(),
            stats: None,
        }],
    }
}

/// One diff section over `path`, with the stats row the drawer derived.
fn diff_display(path: String, diff: String, stats: Option<DisplayStats>) -> Display {
    Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Diff {
                language: "diff".to_string(),
                path,
            },
            content: diff,
            stats,
        }],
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

/// One argument value, as the display name shows it. A string is written as
/// itself, a scalar as its JSON text, and a composite as compact JSON; any
/// value longer than 60 characters is cut there and marked with an ellipsis.
fn format_arg_value(value: &serde_json::Value) -> String {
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

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../test/tool_view.rs"]
mod tool_view_test;

// endregion: --- Tests
