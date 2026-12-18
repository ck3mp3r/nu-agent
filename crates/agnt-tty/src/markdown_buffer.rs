/// Buffers streamed markdown text and only yields the safe prefix where all
/// open constructs (fences, inline code, bold, italic, links) are closed and no
/// table is still growing.
///
/// Streaming LLM responses deliver the accumulated text in chunks, and a chunk may
/// end mid-construct (`**bold` with no close) or mid-table, where every row's
/// columns are measured from the whole table. Both are held back and released only
/// at a clean boundary, so the terminal never shows broken or re-padded markdown.
#[derive(Default)]
pub struct StreamingMarkdownBuffer {
    accumulated: String,
    last_flushed_len: usize,
}

impl StreamingMarkdownBuffer {
    /// Append a new text delta and return the newly-safe prefix to render.
    ///
    /// Rescans the entire accumulated buffer from the start and returns the
    /// longest leading run (starting at `last_flushed_len`) that ends at a clean
    /// boundary where no markdown construct is open and no table is growing.
    /// Returns an empty string when the tail is still inside one.
    pub fn push(&mut self, delta: &str) -> String {
        self.accumulated.push_str(delta);
        let safe_end = self.last_clean_boundary();
        if safe_end > self.last_flushed_len {
            let out = self.accumulated[self.last_flushed_len..safe_end].to_string();
            self.last_flushed_len = safe_end;
            out
        } else {
            String::new()
        }
    }

    /// Return all remaining buffered text, including any unclosed constructs.
    pub fn flush(&mut self) -> String {
        let rest = self.accumulated[self.last_flushed_len..].to_string();
        self.last_flushed_len = self.accumulated.len();
        rest
    }

    /// Clear all state for a new turn.
    pub(crate) fn reset(&mut self) {
        self.accumulated.clear();
        self.last_flushed_len = 0;
    }

    /// Scan `accumulated` from byte 0 and return the byte index (exclusive) of
    /// the last clean boundary — the position after which no markdown construct
    /// is open. Returns 0 when the whole buffer is inside a construct.
    ///
    /// A table is the one block whose rows a later chunk still moves: its columns
    /// are measured from the whole table, so a row released before the table closes
    /// is a row the next chunk re-pads. The boundary therefore also stops at an
    /// unterminated table's header, and the table is released whole.
    fn last_clean_boundary(&self) -> usize {
        let table = open_table_start(&self.accumulated).unwrap_or(usize::MAX);
        self.construct_boundary().min(table)
    }

    /// The byte index (exclusive) of the last boundary at which no inline
    /// construct or fence is open.
    fn construct_boundary(&self) -> usize {
        let bytes = self.accumulated.as_bytes();
        let n = bytes.len();
        let mut i = 0;
        let mut last_clean = 0;
        let mut in_code_fence = false;
        let mut fence_char = '\0';
        let mut fence_len = 0;
        let mut in_inline_code = false;
        let mut in_bold = false;
        let mut in_italic = false;
        let mut in_link = false;

        while i < n {
            let c = bytes[i] as char;
            match c {
                '`' => {
                    let run = count_run(bytes, i, '`');
                    if run >= 3 {
                        if in_code_fence {
                            if fence_char == '`' && fence_len == run {
                                in_code_fence = false;
                            }
                        } else {
                            in_code_fence = true;
                            fence_char = '`';
                            fence_len = run;
                        }
                        i += run;
                    } else if !in_code_fence {
                        in_inline_code = !in_inline_code;
                        i += run;
                    } else {
                        i += 1;
                    }
                }
                '~' => {
                    let run = count_run(bytes, i, '~');
                    if run >= 3 {
                        if in_code_fence {
                            if fence_char == '~' && fence_len == run {
                                in_code_fence = false;
                            }
                        } else {
                            in_code_fence = true;
                            fence_char = '~';
                            fence_len = run;
                        }
                        i += run;
                    } else {
                        i += 1;
                    }
                }
                '*' => {
                    if in_code_fence || in_inline_code {
                        i += 1;
                        continue;
                    }
                    let run = count_run(bytes, i, '*');
                    if run >= 2 {
                        in_bold = !in_bold;
                        i += run;
                    } else {
                        in_italic = !in_italic;
                        i += 1;
                    }
                }
                '_' => {
                    if in_code_fence || in_inline_code {
                        i += 1;
                        continue;
                    }
                    let run = count_run(bytes, i, '_');
                    if run >= 2 {
                        in_bold = !in_bold;
                        i += run;
                    } else {
                        in_italic = !in_italic;
                        i += 1;
                    }
                }
                '[' => {
                    if !in_code_fence && !in_inline_code {
                        in_link = true;
                    }
                    i += 1;
                }
                ')' => {
                    if in_link && !in_code_fence && !in_inline_code {
                        in_link = false;
                    }
                    i += 1;
                }
                _ => {
                    i += 1;
                }
            }

            if !in_code_fence && !in_inline_code && !in_bold && !in_italic && !in_link {
                last_clean = i;
            }
        }

        last_clean
    }
}

// region:    --- Functions

/// The byte offset an unterminated table starts at in `markdown`, or `None` when
/// no table is open.
///
/// A table is read the same way the buffer reads every other construct: off the
/// markdown's own line structure, never off a rendered row. Its header is the line
/// before a delimiter row, and its extent is every row line under it — so the
/// offset is the header's own, and it is released only once a line that is not a
/// row ends the table (prose, a blank line, or the settled flush).
///
/// A line that could still become a header is held back too: a line carrying a cell
/// separator has no successor yet, and the line that arrives next decides whether
/// the block is a table.
pub(crate) fn open_table_start(markdown: &str) -> Option<usize> {
    let mut previous: Option<(usize, &str)> = None;
    let mut table: Option<usize> = None;
    let mut offset = 0usize;
    for line in markdown.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let content = line.strip_suffix('\n').unwrap_or(line);
        if content.trim().is_empty() {
            table = None;
            previous = None;
            continue;
        }
        match table {
            // Inside a table: the first line that is not a row ends it.
            Some(_) if !is_table_row(content) => table = None,
            Some(_) => {}
            None => {
                if let Some((header, header_text)) = previous
                    && is_delimiter_row(content)
                    && is_table_row(header_text)
                {
                    table = Some(header);
                }
            }
        }
        previous = Some((start, content));
    }

    // The last line has no successor yet, so a line that could open a table stays
    // back until the line that decides it arrives.
    if table.is_none()
        && let Some((start, text)) = previous
        && is_table_row(text)
    {
        table = Some(start);
    }

    table
}

// endregion: --- Functions

/// The cells a table's lines are read from: the line with any blockquote markers
/// it opens with removed, because a table nested in a quote is still a table.
fn table_line(line: &str) -> &str {
    let mut rest = line.trim_start();
    while let Some(stripped) = rest.strip_prefix('>') {
        rest = stripped.trim_start();
    }
    rest.trim_end()
}

/// Whether `line` can be a row of a table: it carries a cell separator.
fn is_table_row(line: &str) -> bool {
    table_line(line).contains('|')
}

/// Whether `line` is a table's delimiter row: every cell of it is a run of
/// hyphens, optionally colon-delimited to name an alignment.
fn is_delimiter_row(line: &str) -> bool {
    let line = table_line(line);
    if !line.contains('|') {
        return false;
    }
    let body = line.strip_prefix('|').unwrap_or(line);
    let body = body.strip_suffix('|').unwrap_or(body);
    body.split('|').all(|cell| {
        let cell = cell.trim();
        let cell = cell.strip_prefix(':').unwrap_or(cell);
        let cell = cell.strip_suffix(':').unwrap_or(cell);
        !cell.is_empty() && cell.chars().all(|ch| ch == '-')
    })
}

fn count_run(bytes: &[u8], start: usize, c: char) -> usize {
    let mut n = 0;
    let mut i = start;
    while i < bytes.len() && bytes[i] as char == c {
        n += 1;
        i += 1;
    }
    n
}

#[cfg(test)]
#[path = "../test/markdown_buffer.rs"]
mod markdown_buffer_test;
