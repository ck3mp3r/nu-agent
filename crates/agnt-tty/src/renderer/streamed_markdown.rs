//! The streamed markdown block: the shared projection of a growing prefix,
//! painted row by row as the projection closes each row.

use agnt_render::Theme;
use agnt_render::transcript::markdown::render_markdown_lines;

use crate::view::TtyView;

// region:    --- Types

/// How much of a streamed markdown block is on screen.
///
/// A row is painted once the projection has a row after it, so no row that a
/// later chunk can still extend is ever on screen. That is deliberate: rewriting
/// the growing row would need `\r\x1b[2K` and the row again, and the row may have
/// scrolled past the pane's top by the time the next chunk lands. A line printer
/// holds no frame to address — it knows neither the pane's height nor the row the
/// block started on — so it cannot climb back to a row it wrote. Painting only the
/// closed rows costs latency (a paragraph lands when the next row starts, and
/// whatever is still open lands when the call settles) and never correctness.
///
/// The projection runs at the paint width the caller hands in: the terminal's
/// columns less the lane head and the right margin — the budget the settled entry
/// wraps at, so the streamed block and the frame it settles into cannot disagree
/// on a table's column widths. A table whose rows arrive chunk by chunk is the one
/// block the closed-row rule cannot cover by itself: every row's columns are
/// measured from the whole table, so a row painted early is a row a later chunk
/// re-pads. The stream's boundary withholds an open table, so a table reaches this
/// projection whole and its rows are final as they are painted.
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
    pub(crate) fn paint(
        &mut self,
        markdown: &str,
        width: usize,
        theme: &Theme,
        use_color: bool,
    ) -> String {
        let rows = project_rows(markdown, width, theme, use_color);
        let closed = rows.len().saturating_sub(1);
        self.emit(&rows, closed)
    }

    /// The block's remaining rows, each terminated by a newline: the call
    /// settled, so the projection's last row is final too.
    pub(crate) fn finish(
        &mut self,
        markdown: &str,
        width: usize,
        theme: &Theme,
        use_color: bool,
    ) -> String {
        let rows = project_rows(markdown, width, theme, use_color);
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

/// The block's rows: the message family's projection at `width`, each line
/// painted through the shared ANSI painter.
fn project_rows(markdown: &str, width: usize, theme: &Theme, use_color: bool) -> Vec<String> {
    let budget = u16::try_from(width.max(1)).unwrap_or(u16::MAX);
    render_markdown_lines(markdown, Some(budget))
        .iter()
        .map(|line| line.styled_line(use_color, theme))
        .collect()
}

// endregion: --- Support
