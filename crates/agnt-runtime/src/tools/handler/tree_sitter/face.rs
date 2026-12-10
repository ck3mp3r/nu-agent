//! The faces of the six `ast` modes: the answer shape each mode produces and
//! the text that shape presents.
//!
//! A face reads its own shape and no other. The outline entry carries the
//! nested `children` the outline face indents by, and the definitions entry
//! carries the `signature` no face reads. Each shape parses the keys it needs,
//! so a payload of another shape fails the parse and falls back to the blocks'
//! own face.

use crate::types::ToolResultContent;

// region:    --- Types

/// An answer shape that presents its own face.
pub(super) trait Face {
    fn face(&self) -> String;
}

/// A node's text and its raw, zero-based start and end position.
///
/// A capture entry and a nodes entry both carry these keys; the byte offsets
/// beside them are ignored, because no face presents them. The payload stays
/// raw: a face displays each row and column plus one.
#[derive(serde::Deserialize)]
pub(super) struct Span {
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
}

#[derive(serde::Deserialize)]
struct MatchEntry {
    pattern_index: usize,
    captures: std::collections::BTreeMap<String, Span>,
}

/// The nodes answer: the nodes the cap kept, the total the walk found, and
/// whether the cap stopped it.
#[derive(serde::Deserialize)]
pub(super) struct NodesShape {
    nodes: Vec<Span>,
    total: usize,
    truncated: bool,
}

/// The tree answer: the sexp string alone.
#[derive(serde::Deserialize)]
pub(super) struct TreeShape {
    tree: String,
}

/// The outline answer: each definition carrying the definitions nested inside
/// it.
#[derive(serde::Deserialize)]
pub(super) struct OutlineShape {
    definitions: Vec<OutlineEntry>,
    total: usize,
}

#[derive(serde::Deserialize)]
struct OutlineEntry {
    kind: String,
    name: String,
    start_row: usize,
    start_col: usize,
    children: Vec<OutlineEntry>,
}

/// The definitions answer: every definition, flattened.
#[derive(serde::Deserialize)]
pub(super) struct DefinitionsShape {
    definitions: Vec<DefinitionEntry>,
    total: usize,
}

#[derive(serde::Deserialize)]
struct DefinitionEntry {
    kind: String,
    name: String,
    start_row: usize,
    start_col: usize,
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
    /// is 1-based.
    fn face(&self) -> String {
        let mut lines = Vec::new();
        for entry in &self.matches {
            lines.push(format!("match {}:", entry.pattern_index));
            for (name, span) in &entry.captures {
                lines.push(match &span.text {
                    Some(text) => format!("  {name}: {text} @ {}", span.position()),
                    None => format!("  {name}: @ {}", span.position()),
                });
            }
        }
        lines.push(count_line(self.total_matches, "matches", self.truncated));
        lines.join("\n")
    }
}

impl Face for NodesShape {
    /// One `@ start_row:start_col-end_row:end_col` line per node, its text
    /// appended when the call asked for it. Each row and column is the
    /// payload's value plus one, so the face is 1-based.
    fn face(&self) -> String {
        let mut lines: Vec<String> = self
            .nodes
            .iter()
            .map(|span| match &span.text {
                Some(text) => format!("  @ {} {text}", span.position()),
                None => format!("  @ {}", span.position()),
            })
            .collect();
        lines.push(count_line(self.total, "nodes", self.truncated));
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
    /// further than its parent.
    fn face(&self) -> String {
        let mut lines = Vec::new();
        for entry in &self.definitions {
            entry.push_lines(0, &mut lines);
        }
        lines.push(format!("{} definitions", self.total));
        lines.join("\n")
    }
}

impl Face for DefinitionsShape {
    /// The entries flat, one per line, whatever depth the walk found them at.
    /// The position is 1-based: each coordinate is the payload's raw value plus
    /// one.
    fn face(&self) -> String {
        let mut lines: Vec<String> = self
            .definitions
            .iter()
            .map(|entry| {
                format!(
                    "  {} {} @ {}:{}",
                    entry.kind,
                    entry.name,
                    entry.start_row + 1,
                    entry.start_col + 1
                )
            })
            .collect();
        lines.push(format!("{} definitions", self.total));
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
}

impl OutlineEntry {
    /// This entry's line, then every nested entry's, two spaces deeper per
    /// level. The position is 1-based: each coordinate is the payload's raw
    /// value plus one.
    fn push_lines(&self, depth: usize, lines: &mut Vec<String>) {
        lines.push(format!(
            "{}{} {} @ {}:{}",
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

/// The count line, naming the truncation the shape reported.
fn count_line(total: usize, unit: &str, truncated: bool) -> String {
    let line = format!("{total} {unit}");
    if truncated {
        format!("{line}, truncated")
    } else {
        line
    }
}

// endregion: --- Support
