//! The paint stream: the writer that keeps what it was asked to paint, the region
//! reader that splits its bytes, and the escape stripper over them.

use std::sync::{Arc, Mutex};

use crate::tty_loop::paint::CLEAR_VIEWPORT;

use super::lock;

// region:    --- Paint stream

/// A writer that keeps what it was asked to paint.
#[derive(Debug, Clone, Default)]
pub(crate) struct RecordingWriter {
    bytes: Arc<Mutex<Vec<u8>>>,
}

impl RecordingWriter {
    pub(crate) fn painted(&self) -> String {
        String::from_utf8_lossy(&lock(&self.bytes)).to_string()
    }
}

impl std::io::Write for RecordingWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        lock(&self.bytes).extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// What stands the cursor somewhere before the rows that follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opened {
    /// The live region's own erase: a jump to this absolute pane row, a clear down.
    Erase(usize),
    /// A resize's clear of the whole viewport; the rows follow from its first row.
    Clear,
}

/// One painted region of a paint stream: what opened it, the rows written from
/// there, and whether the paint kept them live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Region {
    pub opened: Opened,
    /// The rows written from where the opener stood, top to bottom.
    pub rows: Vec<String>,
    /// Whether the paint left these rows behind — a banner, a turn's rows, or the
    /// tail a resize rewrote — instead of keeping them live.
    pub left_behind: bool,
}

/// The regions a paint stream wrote, in the order the surface wrote them.
///
/// The stream is the frame's own: an erase that jumps to the live region's first
/// row and clears down, or a resize's clear of the whole viewport, then the rows
/// written from there — every row returned to column one first, and the trailing
/// `\r\n` present only when the paint meant to leave them behind. Both markers
/// therefore split the stream exactly.
pub(crate) fn regions(painted: &str) -> Vec<Region> {
    let marks = marks(painted);
    marks
        .iter()
        .enumerate()
        .map(|(index, (at, len, opened))| {
            let end = marks.get(index + 1).map_or(painted.len(), |next| next.0);
            let (rows, left_behind) = body(&painted[at + len..end]);
            Region {
                opened: *opened,
                rows,
                left_behind,
            }
        })
        .collect()
}

/// One opener in the stream: the byte it starts at, its length, and what it says.
fn marks(painted: &str) -> Vec<(usize, usize, Opened)> {
    let mut marks = Vec::new();
    for (at, _) in painted.match_indices('\x1b') {
        let rest = &painted[at..];
        if rest.starts_with(CLEAR_VIEWPORT) {
            marks.push((at, CLEAR_VIEWPORT.len(), Opened::Clear));
            continue;
        }
        let Some(tail) = rest.strip_prefix("\x1b[") else {
            continue;
        };
        let after = tail.trim_start_matches(|ch: char| ch.is_ascii_digit());
        let count = &tail[..tail.len() - after.len()];
        if count.is_empty() || !after.starts_with(";1H\x1b[J") {
            continue;
        }
        let len = 2 + count.len() + 6;
        marks.push((at, len, Opened::Erase(count.parse().unwrap_or(0))));
    }
    marks
}

/// A region's rows, and whether its paint left them behind.
fn body(text: &str) -> (Vec<String>, bool) {
    if text.is_empty() {
        return (Vec::new(), false);
    }
    let (rows, left_behind) = match text.strip_suffix("\r\n") {
        Some(rest) => (rest, true),
        None => (text, false),
    };
    (
        rows.split('\n')
            .map(|row| row.strip_prefix('\r').unwrap_or(row).to_string())
            .collect(),
        left_behind,
    )
}

// endregion: --- Paint stream

// region:    --- Escapes

/// The bytes with every escape sequence dropped: the rows' content, which is what
/// a content assertion reads. The ink itself is pinned by its own goldens.
pub(crate) fn plain(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\u{1b}' {
            plain.push(ch);
            continue;
        }
        if chars.next() == Some('[') {
            for next in chars.by_ref() {
                if ('\u{40}'..='\u{7e}').contains(&next) {
                    break;
                }
            }
        }
    }
    plain
}

// endregion: --- Escapes
