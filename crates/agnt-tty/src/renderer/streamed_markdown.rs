//! The streamed markdown block: the shared projection of a growing prefix,
//! painted row by row as the projection closes each row.

use agnt_render::Theme;
use agnt_render::transcript::markdown::render_markdown_lines;

use crate::ansi::styled_line;

// region:    --- Types

/// How much of a streamed markdown block is on screen.
///
/// A row is painted once the projection has a row after it, so no row that a
/// later chunk can still extend is ever on screen. That is deliberate: rewriting
/// the growing row would need `\r\x1b[2K` and the row again, and a line printer
/// cannot clear a row the terminal soft-wrapped without knowing its column
/// width — a width this mode has no source for. Painting only closed rows costs
/// latency (a paragraph lands when the next row starts, and whatever is still
/// open lands when the call settles) and never correctness.
///
/// The width the projection runs at is the stream's: none. The mode writes to a
/// stream whose column count it cannot know, so it leaves the wrap to the
/// terminal, exactly as it does for a tool display.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct StreamedMarkdown {
    /// Rows already painted, each one terminated by a newline.
    painted: usize,
}

// endregion: --- Types

// region:    --- Inherent

impl StreamedMarkdown {
    /// The rows `markdown` closes that are not on screen yet, each terminated by
    /// a newline. The projection's last row is left for [`Self::finish`]: a
    /// later chunk can still extend it.
    pub(crate) fn paint(&mut self, markdown: &str, theme: &Theme, use_color: bool) -> String {
        let rows = project_rows(markdown, theme, use_color);
        let closed = rows.len().saturating_sub(1);
        self.emit(&rows, closed)
    }

    /// The block's remaining rows, each terminated by a newline: the call
    /// settled, so the projection's last row is final too.
    pub(crate) fn finish(&mut self, markdown: &str, theme: &Theme, use_color: bool) -> String {
        let rows = project_rows(markdown, theme, use_color);
        self.emit(&rows, rows.len())
    }

    /// Whether no row of this block is on screen yet: the block's first row is
    /// where its family attribution belongs.
    pub(crate) fn is_empty(&self) -> bool {
        self.painted == 0
    }
}

// endregion: --- Inherent

// region:    --- Support

impl StreamedMarkdown {
    /// The rows in `[painted, upto)` of `rows`, each terminated by a newline.
    /// The painted count only advances: a projection that yields fewer rows than
    /// are already on screen (`##` before its heading text) cannot take a row
    /// back off the terminal.
    fn emit(&mut self, rows: &[String], upto: usize) -> String {
        let start = self.painted.min(rows.len());
        let end = upto.min(rows.len());
        if start >= end {
            return String::new();
        }
        let mut out = String::new();
        for row in &rows[start..end] {
            out.push_str(row);
            out.push('\n');
        }
        self.painted = end;
        out
    }
}

/// The block's rows: the message family's projection, unwrapped, each line
/// painted through the shared ANSI painter.
fn project_rows(markdown: &str, theme: &Theme, use_color: bool) -> Vec<String> {
    render_markdown_lines(markdown, None)
        .iter()
        .map(|line| styled_line(line, use_color, theme))
        .collect()
}

// endregion: --- Support
