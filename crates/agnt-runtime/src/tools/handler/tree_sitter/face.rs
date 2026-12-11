//! The faces of the six `ast` modes: the answer shape each mode produces and
//! the text that shape presents.
//!
//! A face reads its own shape and no other. The outline entry carries the
//! nested `children` the outline face indents by, and the definitions entry
//! carries the declaration `header` its face shows. Each shape parses the keys
//! it needs, so a payload of another shape fails the parse and falls back to
//! the blocks' own face.

use crate::types::ToolResultContent;

use super::page::Page;

// region:    --- Types

/// An answer shape that presents its own face.
pub(super) trait Face {
    fn face(&self) -> String;
}

/// A node's text and its raw, zero-based start and end position.
///
/// A capture entry and a nodes entry both carry these keys; the byte offsets
/// beside them are ignored, because no face presents them. The payload stays
/// raw: a face displays each row and column plus one. A directory-walk entry
/// also carries the file it came from; a single-file entry carries none.
#[derive(serde::Deserialize)]
pub(super) struct Span {
    #[serde(default)]
    file: Option<String>,
    text: Option<String>,
    start_row: usize,
    start_col: usize,
    end_row: usize,
    end_col: usize,
}

/// The query and refs answer: one entry per match, each holding its captures by
/// name.
#[derive(serde::Deserialize)]
pub(super) struct MatchesShape {
    matches: Vec<MatchEntry>,
    truncated: bool,
    total_matches: usize,
    #[serde(default)]
    offset: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(serde::Deserialize)]
struct MatchEntry {
    pattern_index: usize,
    captures: std::collections::BTreeMap<String, Span>,
}

/// The refs answer: one entry per identifier occurrence, each holding the
/// searched `name` capture.
#[derive(serde::Deserialize)]
pub(super) struct RefsShape {
    matches: Vec<RefsEntry>,
    truncated: bool,
    total_matches: usize,
    #[serde(default)]
    offset: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(serde::Deserialize)]
struct RefsEntry {
    captures: RefsCaptures,
}

/// The refs walk records every occurrence under the capture name `name`.
#[derive(serde::Deserialize)]
struct RefsCaptures {
    name: Span,
}

/// The nodes answer: the nodes the cap kept, the total the walk found, and
/// whether the cap stopped it.
#[derive(serde::Deserialize)]
pub(super) struct NodesShape {
    nodes: Vec<Span>,
    total: usize,
    truncated: bool,
    #[serde(default)]
    offset: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

/// The tree answer: the sexp string alone.
#[derive(serde::Deserialize)]
pub(super) struct TreeShape {
    tree: String,
}

/// The outline answer: each definition carrying the definitions nested inside
/// it, and whether the entry cap stopped the walk.
#[derive(serde::Deserialize)]
pub(super) struct OutlineShape {
    definitions: Vec<OutlineEntry>,
    total: usize,
    truncated: bool,
    #[serde(default)]
    offset: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(serde::Deserialize)]
struct OutlineEntry {
    #[serde(default)]
    file: Option<String>,
    /// The entry's depth in the full pre-order sequence; a paged entry carries
    /// it, because its ancestors may fall outside the page.
    #[serde(default)]
    depth: Option<usize>,
    kind: String,
    name: String,
    start_row: usize,
    start_col: usize,
    children: Vec<OutlineEntry>,
}

/// The definitions answer: every definition, flattened, and whether the entry
/// cap stopped the walk.
#[derive(serde::Deserialize)]
pub(super) struct DefinitionsShape {
    definitions: Vec<DefinitionEntry>,
    total: usize,
    truncated: bool,
    #[serde(default)]
    offset: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(serde::Deserialize)]
struct DefinitionEntry {
    #[serde(default)]
    file: Option<String>,
    kind: String,
    name: String,
    start_row: usize,
    start_col: usize,
    header: String,
}

// endregion: --- Types

// region:    --- Functions

/// The face of the one JSON block, parsed into `T`; any other shape falls back
/// to the blocks' own face.
///
/// The payload is read by parsing it, never by searching its text.
pub(super) fn shaped_face<T: serde::de::DeserializeOwned + Face>(
    content: &[ToolResultContent],
) -> String {
    match parse::<T>(content) {
        Some(shape) => shape.face(),
        None => crate::tools::limits::blocks_face(content).unwrap_or_default(),
    }
}

// endregion: --- Functions

// region:    --- Trait Implementations

impl Face for MatchesShape {
    /// One `match {n}:` head per match, then each capture's `name: text @
    /// start_row:start_col-end_row:end_col`; a null text keeps the position
    /// alone. Each row and column is the payload's value plus one, so the face
    /// is 1-based. A walk answer prefixes each line with its `file:row:col: `.
    fn face(&self) -> String {
        let mut lines = Vec::new();
        for entry in &self.matches {
            let head = entry
                .captures
                .values()
                .next()
                .map(Span::origin)
                .unwrap_or_default();
            lines.push(format!("{head}match {}:", entry.pattern_index));
            for (name, span) in &entry.captures {
                let origin = span.origin();
                lines.push(match &span.text {
                    Some(text) => format!("{origin}  {name}: {text} @ {}", span.position()),
                    None => format!("{origin}  {name}: @ {}", span.position()),
                });
            }
        }
        lines.push(count_line(
            self.total_matches,
            "matches",
            self.truncated,
            self.offset,
            self.limit,
        ));
        lines.join("\n")
    }
}

impl Face for RefsShape {
    /// One `name: text @ start_row:start_col-end_row:end_col` line per
    /// occurrence, with no pattern head; a null text keeps the position alone.
    /// Each row and column is the payload's value plus one, so the face is
    /// 1-based. A walk answer prefixes each line with its `file:row:col: `.
    fn face(&self) -> String {
        let mut lines: Vec<String> = self
            .matches
            .iter()
            .map(|entry| {
                let span = &entry.captures.name;
                let origin = span.origin();
                match &span.text {
                    Some(text) => format!("{origin}  name: {text} @ {}", span.position()),
                    None => format!("{origin}  name: @ {}", span.position()),
                }
            })
            .collect();
        lines.push(count_line(
            self.total_matches,
            "matches",
            self.truncated,
            self.offset,
            self.limit,
        ));
        lines.join("\n")
    }
}

impl Face for NodesShape {
    /// One `@ start_row:start_col-end_row:end_col` line per node, its text
    /// appended when the call asked for it. Each row and column is the
    /// payload's value plus one, so the face is 1-based. A walk answer prefixes
    /// each line with its `file:row:col: `.
    fn face(&self) -> String {
        let mut lines: Vec<String> = self
            .nodes
            .iter()
            .map(|span| {
                let origin = span.origin();
                match &span.text {
                    Some(text) => format!("{origin}  @ {} {text}", span.position()),
                    None => format!("{origin}  @ {}", span.position()),
                }
            })
            .collect();
        lines.push(count_line(
            self.total,
            "nodes",
            self.truncated,
            self.offset,
            self.limit,
        ));
        lines.join("\n")
    }
}

impl Face for TreeShape {
    fn face(&self) -> String {
        self.tree.clone()
    }
}

impl Face for OutlineShape {
    /// The entries in source order, each nested level indented two spaces
    /// further than its parent, then the count line naming the truncation. A
    /// walk answer prefixes each line with its `file:row:col: `.
    fn face(&self) -> String {
        let mut lines = Vec::new();
        for entry in &self.definitions {
            entry.push_lines(0, &mut lines);
        }
        lines.push(count_line(
            self.total,
            "definitions",
            self.truncated,
            self.offset,
            self.limit,
        ));
        lines.join("\n")
    }
}

impl Face for DefinitionsShape {
    /// The entries flat, one per entry line, whatever depth the walk found them
    /// at, each followed by its declaration header two spaces deeper. The
    /// position is 1-based: each coordinate is the payload's raw value plus one.
    /// A walk answer prefixes each line with its `file:row:col: `.
    fn face(&self) -> String {
        let mut lines = Vec::new();
        for entry in &self.definitions {
            let origin = entry.origin();
            lines.push(format!(
                "{origin}  {} {} @ {}:{}",
                entry.kind,
                entry.name,
                entry.start_row + 1,
                entry.start_col + 1
            ));
            lines.push(format!("{origin}    {}", entry.header));
        }
        lines.push(count_line(
            self.total,
            "definitions",
            self.truncated,
            self.offset,
            self.limit,
        ));
        lines.join("\n")
    }
}

// endregion: --- Trait Implementations

// region:    --- Inherent Implementations

impl Span {
    /// `start_row:start_col-end_row:end_col`, 1-based: each coordinate is the
    /// payload's raw value plus one.
    fn position(&self) -> String {
        format!(
            "{}:{}-{}:{}",
            self.start_row + 1,
            self.start_col + 1,
            self.end_row + 1,
            self.end_col + 1
        )
    }

    /// The line prefix this entry carries: `file:row:col: ` in a walk answer,
    /// empty in a single-file answer.
    fn origin(&self) -> String {
        origin(self.file.as_deref(), self.start_row, self.start_col)
    }
}

impl OutlineEntry {
    /// The line prefix this entry carries: `file:row:col: ` in a walk answer,
    /// empty in a single-file answer.
    fn origin(&self) -> String {
        origin(self.file.as_deref(), self.start_row, self.start_col)
    }

    /// This entry's line, then every nested entry's, two spaces deeper per
    /// level. A paged entry carries its own depth, because its ancestors may
    /// fall outside the page. The position is 1-based: each coordinate is the
    /// payload's raw value plus one.
    fn push_lines(&self, depth: usize, lines: &mut Vec<String>) {
        let depth = self.depth.unwrap_or(depth);
        lines.push(format!(
            "{}{}{} {} @ {}:{}",
            self.origin(),
            "  ".repeat(depth + 1),
            self.kind,
            self.name,
            self.start_row + 1,
            self.start_col + 1
        ));
        for child in &self.children {
            child.push_lines(depth + 1, lines);
        }
    }
}

impl DefinitionEntry {
    /// The line prefix this entry carries: `file:row:col: ` in a walk answer,
    /// empty in a single-file answer.
    fn origin(&self) -> String {
        origin(self.file.as_deref(), self.start_row, self.start_col)
    }
}

// endregion: --- Inherent Implementations

// region:    --- Support

/// The one JSON block, parsed into `T`; a text block or several blocks are no
/// shape at all.
fn parse<T: serde::de::DeserializeOwned>(content: &[ToolResultContent]) -> Option<T> {
    let [ToolResultContent::Json { value }] = content else {
        return None;
    };
    serde_json::from_value(value.clone()).ok()
}

/// The `file:row:col: ` prefix a walk answer carries; empty for a single-file
/// answer, whose entries carry no `file`.
fn origin(file: Option<&str>, row: usize, col: usize) -> String {
    match file {
        Some(file) => format!("{file}:{}:{}: ", row + 1, col + 1),
        None => String::new(),
    }
}

/// The answer's count line: the legacy total when the call named no page, and
/// the 1-based inclusive range over the exact total when it did.
fn count_line(
    total: usize,
    unit: &str,
    truncated: bool,
    offset: Option<usize>,
    limit: Option<usize>,
) -> String {
    let line = match (offset, limit) {
        (Some(offset), Some(limit)) => {
            let page = Page { offset, limit };
            match page.range(total) {
                Some((first, last)) => format!("{unit} {first}-{last} of {total}"),
                None => format!("{unit} 0 of {total}"),
            }
        }
        _ => format!("{total} {unit}"),
    };
    if truncated {
        format!("{line}, truncated")
    } else {
        line
    }
}

// endregion: --- Support
