//! The diff-row seam: the hint a raw unified-diff line takes, the kind a
//! projected row carries, and the comparison text the replay matcher reads.
//!
//! The diff itself is text; its rows become structure only at paint time, and
//! that structure is derived from the row the projector built — never from a
//! second parse of a producer's string.

use super::{ContentLine, StyleHint};

/// Classify one raw diff line into the [`StyleHint`] that paints it: hunk
/// headers, file headers, the no-newline marker, added lines, and removed
/// lines each take their own hint; every other line is `Normal`.
///
/// The diff projection reads this while it builds a line's spans — the
/// classification is part of projecting a diff, not a service a surface asks
/// for. A surface paints the projected line; it never classifies raw diff text
/// of its own.
pub(crate) fn annotate_diff_hint(text: &str) -> StyleHint {
    let trimmed = text.trim_start();
    if trimmed.starts_with("@@ ") {
        return StyleHint::DiffHunk;
    }
    if trimmed.starts_with("--- ") || trimmed.starts_with("+++ ") {
        return StyleHint::Meta;
    }
    if trimmed.starts_with('+') {
        return StyleHint::DiffAdd;
    }
    if trimmed.starts_with('-') {
        return StyleHint::DiffRemove;
    }
    if trimmed.starts_with("\\ ") {
        return StyleHint::Meta;
    }
    StyleHint::Normal
}

// region:    --- Diff rows

/// What one projected content row is, inside a diff.
///
/// The diff itself is text: its rows become structure only at paint time. This
/// is that structure, derived from the row the projector built — the tint it
/// carries, the hint its spans carry, and its own text. A drawer that decides
/// anything about a diff row matches this enum instead of scanning the row's
/// text for prefixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    /// A `@@ …` hunk header.
    HunkHeader,
    /// A `--- …` or `+++ …` file header.
    FileHeader,
    /// The `\ No newline at end of file` marker.
    NoNewlineMarker,
    /// A hunk body row: an added, removed or context line.
    Body,
    /// Anything else — prose the diff projection passed through.
    Plain,
}

impl ContentLine {
    /// The row's spans, concatenated into one string.
    fn plain_text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }

    /// What this row is inside a diff.
    ///
    /// The tint decides a body row (the projector tints only hunk lines). Every
    /// other row is asked of the owner's header grammar over its own text, so a
    /// diff header counts wherever it was projected from — the tool display's
    /// diff rows and a diff fenced in prose carry the same three prefixes. The
    /// no-newline marker is the one remaining structural row.
    pub fn diff_row_kind(&self) -> DiffLineKind {
        if self.diff_tint.is_some() {
            return DiffLineKind::Body;
        }
        let text = self.plain_text();
        let trimmed = text.trim_start();
        if trimmed.starts_with("@@ ") {
            return DiffLineKind::HunkHeader;
        }
        if raw_unidiff_header(trimmed) {
            return DiffLineKind::FileHeader;
        }
        if trimmed.starts_with("\\ ") {
            return DiffLineKind::NoNewlineMarker;
        }
        DiffLineKind::Plain
    }

    /// The row's comparison text: the row without the drawer's frame.
    ///
    /// A projected diff row begins with the drawer's own gutter — the muted
    /// `-   1      │` marker span the projector builds. A comparison reads the
    /// row's content, not that frame, so this is [`replay_line_text`] over the
    /// row's spans.
    pub fn replay_row_text(&self) -> String {
        replay_line_text(&self.plain_text())
    }
}

/// Whether a raw line opens a unified diff with a header at column 0.
///
/// This is the input grammar, not a display decision: the three prefixes a
/// unified-diff header carries, matched against the line as it arrived. It is
/// column-0 exact and never trims — a leading-space row is content, not a
/// header, and a drawer that trimmed here would change which chunks it shows.
pub fn raw_unidiff_header(line: &str) -> bool {
    line.starts_with("--- ") || line.starts_with("+++ ") || line.starts_with("@@ ")
}

/// One line's comparison text: the line without the drawer's frame.
///
/// A rendered diff row carries the drawer's gutter (`-   1      │`) and, in a
/// terminal, its own marker. The comparison reads the content: trim the line,
/// split at the gutter's first `│`, and restore the marker the gutter carried —
/// `+` or `-` from the row, a space for a context row. A line with no gutter is
/// its trimmed self. Producers of raw diff text and projectors of diff rows both
/// compare through this one function.
pub fn replay_line_text(line: &str) -> String {
    let trimmed = line.trim();
    let Some((_, rhs)) = trimmed.split_once('│') else {
        return trimmed.to_string();
    };
    let rhs = rhs.trim_start();
    match trimmed.chars().next() {
        Some('+') => format!("+{rhs}"),
        Some('-') => format!("-{rhs}"),
        _ => format!(" {rhs}"),
    }
}

// endregion: --- Diff rows
