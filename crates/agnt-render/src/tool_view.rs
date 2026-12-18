//! The tool view seam: one implementation for every tool call.
//!
//! A tool is identity, input and output. What that looks like on screen is this
//! crate's business: the `ToolView` impl on `ToolCall` builds the call line, the
//! result body and the pre-run card from the call and the tool's result, and
//! reads the call's raw arguments for the per-tool texts those rows carry. The
//! dispatch is the kind match inside those methods, so a tool that draws is one
//! more arm there and never teaches a downstream call site a new branch.
//!
//! `ToolCall` belongs to `agnt_kernel`, so an inherent impl cannot be written
//! for it: this local trait implemented for the foreign type is the orphan-legal
//! seam, and it is the only one. Every text the drawer derives from the call's
//! arguments is a method here, because a companion trait beside it would be a
//! second way in to the same data.

use agnt_kernel::builtin::NU_DEFAULT_TIMEOUT_SECONDS;
use agnt_kernel::{BuiltinKind, ToolCall, ToolKind, ToolStatus};
use serde_json::Value as JsonValue;

use crate::transcript::ir::{ContentLine, Display, Span, StyleHint};

mod support;

use support::{edit_body, edit_card, format_arg_value, nu_card, verbatim_body, verbatim_card};

// region:    --- Types

/// The rows a surface draws for a tool call.
///
/// A tool is identity, input and output. The drawer is the only layer that knows
/// how to turn those into rows, so the drawing lives here as an extension of the
/// call: a surface prints `entry.call_row()` — composed from [`ToolView::call_row`]
/// — and no surface matches a kind, a name, or a string.
///
/// Dispatch is static: the concrete type is [`ToolCall`], known at every call
/// site, so nothing goes through a vtable. The kind itself is derived on use —
/// the call's name is the identity and a stored copy could drift from it.
///
/// The argument texts at the end of this trait are that same seam: a call's raw
/// arguments are the one datum every derived text reads, and they are read here,
/// where the rows are drawn, rather than in a companion seam beside it.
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

    /// The one row a surface draws for the call: the tool's own name and
    /// `summary`, or the compact identity rail when the content under it takes
    /// the rail's place.
    ///
    /// `summary` is the caller's, because only the holder of the call's measure
    /// can answer the timing line: a `nu` call that settled with a measure reads
    /// its own time, and every other call reads the line it draws. An anonymous
    /// call — one whose name is empty — has no identity to pair with, so its
    /// summary stands alone, muted. The composition is here and nowhere else, so
    /// no surface re-derives the row per kind.
    fn call_row(&self, carries_content: bool, summary: &str) -> ContentLine;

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

    /// The call's raw arguments, exactly as the producer recorded them.
    fn raw_arguments(&self) -> &str;

    /// The named field, when the arguments carry it as a string. Arguments that
    /// are not JSON, a missing field, and a value of another type all answer
    /// `None`.
    fn argument_text(&self, field: &str) -> Option<String> {
        let json = serde_json::from_str::<JsonValue>(self.raw_arguments()).ok()?;
        Some(json.get(field)?.as_str()?.to_string())
    }

    /// The named field, when the arguments carry it as an unsigned integer that
    /// fits in `usize`.
    fn argument_number(&self, field: &str) -> Option<usize> {
        let json = serde_json::from_str::<JsonValue>(self.raw_arguments()).ok()?;
        let value = json.get(field)?.as_u64()?;
        usize::try_from(value).ok()
    }

    /// The generic summary of the arguments: whitespace collapsed, a comma
    /// taking exactly one trailing space, and anything past 120 characters cut
    /// there and marked with an ellipsis. It carries no arrow — the drawer's
    /// `call_line` decides the prefix per tool.
    fn arguments_summary(&self) -> String {
        const MAX_LEN: usize = 120;
        let compact = self
            .raw_arguments()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let spaced = compact.replace(", ", ",").replace(",", ", ");
        if spaced.chars().count() <= MAX_LEN {
            return spaced;
        }

        let mut truncated = spaced.chars().take(MAX_LEN).collect::<String>();
        truncated.push('…');
        truncated
    }

    /// The raw `nu` command the arguments name, in its `{"command": "..."}`
    /// shape. `None` when the JSON is invalid, the key is missing, or the value
    /// is not a non-empty string. CRLF line endings are normalized to LF so the
    /// command renders one row per line.
    fn nu_command(&self) -> Option<String> {
        let json = serde_json::from_str::<JsonValue>(self.raw_arguments()).ok()?;
        let command = json.get("command")?.as_str()?;
        if command.is_empty() {
            return None;
        }
        Some(command.replace("\r\n", "\n").replace('\r', "\n"))
    }

    /// The bound a `nu` call gave itself, in seconds: the call's own
    /// `timeout_seconds`, or the shared default.
    ///
    /// `None` when the call names no command: that call has no clock to bound,
    /// so its rail keeps the generic arguments summary.
    fn nu_bound(&self) -> Option<usize> {
        self.nu_command()?;
        Some(
            self.argument_number("timeout_seconds")
                .unwrap_or(NU_DEFAULT_TIMEOUT_SECONDS as usize),
        )
    }

    /// `{path}`, or `{path}:{first}-{last}` when the call names a window. Line
    /// numbers are 1-based, so the window is inclusive: the last line is the
    /// offset plus the limit, less one. A limit of zero, or an offset with no
    /// limit, names the offset alone.
    fn read_text(&self) -> String {
        let Some(path) = self.argument_text("path") else {
            return self.arguments_summary();
        };
        match (
            self.argument_number("offset"),
            self.argument_number("limit"),
        ) {
            (Some(offset), Some(limit)) if limit >= 1 => {
                format!("{path}:{offset}-{}", offset.saturating_add(limit - 1))
            }
            (Some(offset), _) => format!("{path}:{offset}"),
            (None, _) => path,
        }
    }

    /// `{path} (diff)`: an edit always changes the file it names.
    fn edit_text(&self) -> String {
        let Some(path) = self.argument_text("path") else {
            return self.arguments_summary();
        };
        format!("{path} (diff)")
    }

    /// `{pattern}`, joined with the directory the call searched in.
    fn glob_text(&self) -> String {
        let Some(pattern) = self.argument_text("pattern") else {
            return self.arguments_summary();
        };
        let path = self
            .argument_text("path")
            .unwrap_or_else(|| ".".to_string());
        if path == "." {
            return pattern;
        }
        format!("{path}/{pattern}")
    }

    /// `"{pattern}"` with the searched location appended when the call names
    /// one: a bare directory, or a directory plus glob.
    fn grep_text(&self) -> String {
        let Some(pattern) = self.argument_text("pattern") else {
            return self.arguments_summary();
        };
        let path = self
            .argument_text("path")
            .unwrap_or_else(|| ".".to_string());
        let glob = self.argument_text("glob");

        let location = match (glob, path.as_str()) {
            (Some(glob), ".") => glob,
            (Some(glob), path) => format!("{path}/{glob}"),
            (None, ".") => String::new(),
            (None, path) => path.to_string(),
        };

        if location.is_empty() {
            format!("\"{pattern}\"")
        } else {
            format!("\"{pattern}\" {location}")
        }
    }

    /// `{method} {url}`, the method defaulting to GET.
    fn http_text(&self) -> String {
        let Some(url) = self.argument_text("url") else {
            return self.arguments_summary();
        };
        let method = self
            .argument_text("method")
            .unwrap_or_else(|| "GET".to_string());
        format!("{method} {url}")
    }

    /// `⏱ {timeout}s`: the command renders in the preview block, so the call
    /// text carries only the time the command is allowed to run for.
    fn nu_text(&self) -> String {
        let Some(bound) = self.nu_bound() else {
            return self.arguments_summary();
        };
        format!("⏱ {bound}s")
    }
}

// endregion: --- Types

// region:    --- Impls

impl ToolView for ToolCall {
    /// The datum every derived text on this view reads: the producer's own
    /// argument text, carried by the call and never re-serialized.
    fn raw_arguments(&self) -> &str {
        self.arguments.as_str()
    }

    /// The prefix is this drawer's per-tool decision, and the one `match` that
    /// makes it: a `nu` call's row is its own clock (the command renders in the
    /// preview block, so the row carries the time it may run for), and every
    /// other tool takes the arrow before its text. A `nu` call that names no
    /// command has no clock to draw and takes the arrowed summary too. The only
    /// thing compared is the call's own kind and whether its arguments name a
    /// command — never a name's text, never a rendered line.
    fn call_line(&self) -> String {
        match self.kind() {
            ToolKind::Builtin(BuiltinKind::Nu) if self.nu_command().is_some() => self.call_text(),
            ToolKind::Builtin(_) | ToolKind::Other => format!("→ {}", self.call_text()),
        }
    }

    /// A tailored text for the builtins that have one; every other builtin and
    /// every tool from an open set — a closure or MCP tool — takes the generic
    /// JSON summary.
    fn call_text(&self) -> String {
        match self.kind() {
            ToolKind::Builtin(BuiltinKind::Read) => self.read_text(),
            ToolKind::Builtin(BuiltinKind::Edit) => self.edit_text(),
            ToolKind::Builtin(BuiltinKind::Glob) => self.glob_text(),
            ToolKind::Builtin(BuiltinKind::Grep) => self.grep_text(),
            ToolKind::Builtin(BuiltinKind::Http) => self.http_text(),
            ToolKind::Builtin(BuiltinKind::Nu) => self.nu_text(),
            ToolKind::Builtin(_) | ToolKind::Other => self.arguments_summary(),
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

    /// The call's row as every surface prints it: the name's emphasis, the muted
    /// summary after it, or the identity rail alone when the content under the
    /// row says what the summary would have. An anonymous call draws the summary
    /// alone, because there is no identity to pair it with.
    fn call_row(&self, carries_content: bool, summary: &str) -> ContentLine {
        let name = self.name.0.as_str();
        let mut spans = Vec::new();
        if name.is_empty() {
            spans.push(Span::new(summary.to_string(), StyleHint::Muted));
        } else if let Some(identity) = self.identity_rail(carries_content) {
            spans.push(Span::new(identity, StyleHint::Emphasis));
        } else {
            spans.push(Span::new(name.to_string(), StyleHint::Emphasis));
            spans.push(Span::new(format!(" {summary}"), StyleHint::Muted));
        }
        ContentLine::from_spans(spans)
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

// region:    --- Tests

#[cfg(test)]
#[path = "../test/tool_view.rs"]
mod tool_view_test;

#[cfg(test)]
#[path = "../test/tool_view/arguments.rs"]
mod arguments_test;

// endregion: --- Tests
