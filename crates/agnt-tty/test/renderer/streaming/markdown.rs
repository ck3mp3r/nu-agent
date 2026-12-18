//! Streamed assistant markdown: the shared projection painted row by row, at
//! the boundaries the buffer's construct scan guarantees.
//!
//! The recorded policy: a row is painted once the projection has a row after it,
//! so nothing on screen is ever rewritten. Repainting the row that is still
//! growing needs `\r\x1b[2K` followed by the row again, and the row may have scrolled
//! past the pane's top by then — a line printer holds no frame to address. The cost
//! is latency, never correctness: a paragraph appears when the next row starts, and
//! everything left lands when the call settles.
//!
//! The projection runs at the paint width the renderer was handed, and an open
//! table is withheld by the boundary scan, so a table is painted whole and its
//! columns never move between chunks.

use super::*;

use agnt_render::catalog::{LaneKind, content_wrap_width};
use agnt_render::transcript::markdown::render_markdown_lines;

use crate::renderer::backend::assistant_head;
use crate::view::TtyView;

/// A markdown message with a heading, an emphasised paragraph, an inline code
/// span and a fenced `nu` block.
const MESSAGE: &str = "# Title\n\nsome **bold** and `code` text\n\n```nu\nlet a = 1\n```\n";

/// The content width the fixture's renderer projects at: the columns it paints at
/// less the assistant lane's head and the right margin — the budget a settled
/// entry wraps at.
fn stream_budget() -> u16 {
    let width = content_wrap_width(
        crate::transcript_view::DEFAULT_WIDTH,
        false,
        LaneKind::Assistant.prefix_width(),
    );
    u16::try_from(width).unwrap_or(u16::MAX)
}

// ---------------------------------------------------------------------------
// The recorded policy: rows are painted closed, never repainted
// ---------------------------------------------------------------------------

/// WHEN a chunk leaves the projection on one open row, THEN nothing is painted
/// yet; the settled call paints it once.
#[test]
fn open_row_waits_for_the_settled_block() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = plain(&sink);

    // -- Exec
    draw(&mut renderer, inference_started());
    narrate(&mut renderer, chunk("hello world", "hello world"));

    // -- Check: one row and no row after it, so nothing is final.
    assert_eq!(sink.snapshot(), "", "an open row is not painted");

    // -- Exec
    draw(&mut renderer, inference_completed());
    renderer.flush();

    // -- Check
    assert_eq!(strip(&sink.snapshot()), "  hello world\n");
    Ok(())
}

/// WHEN a paragraph closes, THEN its row is painted then, and the settled block
/// adds only what was still open: no row is printed twice.
#[test]
fn closed_rows_are_painted_once_in_projection_order() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = plain(&sink);
    let markdown = "# Title\n\nfirst paragraph\n\nsecond paragraph\n";

    // -- Exec: the paragraph after the heading closes it, and the paragraph after
    // that closes the first one.
    draw(&mut renderer, inference_started());
    narrate(
        &mut renderer,
        chunk(
            "# Title\n\nfirst paragraph\n\n",
            "# Title\n\nfirst paragraph\n\n",
        ),
    );

    // -- Check: the heading and the blank row after it are closed; the first
    // paragraph is still the projection's open row.
    assert_eq!(
        strip(&sink.snapshot()),
        "  Title\n\n",
        "the heading is closed"
    );

    // -- Exec
    narrate(
        &mut renderer,
        chunk(
            "second paragraph\n",
            "# Title\n\nfirst paragraph\n\nsecond paragraph\n",
        ),
    );

    // -- Check: the first paragraph joins the block, and no earlier row is
    // repeated.
    assert_eq!(
        strip(&sink.snapshot()),
        "  Title\n\nfirst paragraph\n\n",
        "the first paragraph is closed by the second"
    );

    // -- Exec
    draw(&mut renderer, inference_completed());
    renderer.flush();

    // -- Check: the settled block is the plain projection's rows, each once.
    assert_eq!(strip(&sink.snapshot()), block_text(markdown));
    let out = strip(&sink.snapshot());
    assert_eq!(out.matches("first paragraph").count(), 1, "got {out:?}");
    assert_eq!(out.matches("Title").count(), 1, "got {out:?}");
    Ok(())
}

/// WHEN the terminal has color, THEN each row carries the theme style of its
/// hints: the heading its weight and slot, the emphasised run its weight, the
/// inline code span and the fenced block their own channels.
#[test]
fn settled_markdown_carries_the_theme_styles() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = colored(&sink);

    // -- Exec
    draw(&mut renderer, inference_started());
    narrate(&mut renderer, chunk(MESSAGE, MESSAGE));
    draw(&mut renderer, inference_completed());
    renderer.flush();

    // -- Check
    let out = sink.snapshot();
    let theme = mocha_theme();
    let heading = theme.markdown.heading[1];
    assert!(
        out.contains(&format!(
            "\x1b[1;38;2;{};{};{}",
            heading.r, heading.g, heading.b
        )),
        "the heading keeps its weight and its slot: {out:?}"
    );
    for (name, color) in [
        ("emphasis", theme.markdown.emphasis),
        ("inline code", theme.markdown.inline_code),
        ("code keyword", theme.markdown.code_keyword),
    ] {
        let sgr = format!("38;2;{};{};{}", color.r, color.g, color.b);
        assert!(out.contains(&sgr), "{name} keeps its channel: {out:?}");
    }
    assert!(
        !out.contains("**"),
        "no marker reaches the terminal: {out:?}"
    );
    assert!(
        !out.contains("```"),
        "no fence reaches the terminal: {out:?}"
    );
    Ok(())
}

/// WHEN the terminal has no color, THEN the settled rows are the plain
/// projection's rows, one per line, under the block's own attribution.
#[test]
fn settled_markdown_without_color_is_the_plain_projection() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = plain(&sink);

    // -- Exec
    draw(&mut renderer, inference_started());
    narrate(&mut renderer, chunk(MESSAGE, MESSAGE));
    draw(&mut renderer, inference_completed());
    renderer.flush();

    // -- Check
    let out = sink.snapshot();
    assert!(!out.contains('\x1b'), "no escape without color: {out:?}");
    assert_eq!(out, block_text(MESSAGE));
    Ok(())
}

/// WHEN a chunk ends inside a construct, THEN the buffer withholds it: no
/// half-open bold run reaches the terminal, and the closed text lands styled
/// once.
#[test]
fn a_construct_prints_only_once_it_closes() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = plain(&sink);

    // -- Exec: an open run, then its close.
    draw(&mut renderer, inference_started());
    narrate(&mut renderer, chunk("**hal", "**hal"));

    // -- Check: the withheld text never reaches the terminal (the spinner frame
    // it writes instead carries no content).
    assert!(
        !strip(&sink.snapshot()).contains("hal"),
        "an open construct prints nothing: {:?}",
        sink.snapshot()
    );

    // -- Exec
    narrate(&mut renderer, chunk("f**", "**half**"));
    draw(&mut renderer, inference_completed());
    renderer.flush();

    // -- Check
    let out = sink.snapshot();
    assert!(!out.contains('*'), "the markers never print: {out:?}");
    assert_eq!(out, "  half\n");
    Ok(())
}

/// WHEN a fence is still open, THEN its body is withheld; when it closes, THEN
/// the block prints through the code projection with its language channels.
#[test]
fn an_open_fence_withholds_its_body() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = colored(&sink);

    // -- Exec
    draw(&mut renderer, inference_started());
    narrate(&mut renderer, chunk("```nu\nlet a = 1", "```nu\nlet a = 1"));

    // -- Check
    assert!(
        !strip(&sink.snapshot()).contains("let a = 1"),
        "an open fence prints nothing: {:?}",
        sink.snapshot()
    );

    // -- Exec
    narrate(&mut renderer, chunk("\n```", "```nu\nlet a = 1\n```"));
    draw(&mut renderer, inference_completed());
    renderer.flush();

    // -- Check
    let out = sink.snapshot();
    let keyword = mocha_theme().markdown.code_keyword;
    let sgr = format!("38;2;{};{};{}", keyword.r, keyword.g, keyword.b);
    assert!(out.contains(&sgr), "the block keeps its channels: {out:?}");
    assert!(
        strip(&out).ends_with("let a = 1\n"),
        "the block prints its own text: {out:?}"
    );
    Ok(())
}

/// WHEN quiet mode is on, THEN nothing of the streamed message is painted.
#[test]
fn quiet_mode_paints_no_markdown() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = StderrUiRenderer::new(
        sink.clone(),
        UiPolicy {
            quiet: true,
            verbosity: Verbosity::Quiet,
            tier: ContentTier::Bodies,
        },
        true,
        mocha_theme(),
    );

    // -- Exec
    draw(&mut renderer, inference_started());
    narrate(&mut renderer, chunk(MESSAGE, MESSAGE));
    draw(&mut renderer, inference_completed());
    renderer.flush();

    // -- Check
    assert_eq!(sink.snapshot(), "");
    Ok(())
}

/// WHEN the projection of a chunk yields no rows, THEN the streamed block emits
/// nothing for it and the later chunks still paint.
#[test]
fn an_empty_projection_paints_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = plain(&sink);

    // -- Exec
    draw(&mut renderer, inference_started());
    narrate(&mut renderer, chunk("\n\n", "\n\n"));

    // -- Check
    assert_eq!(sink.snapshot(), "", "blank text paints no row");

    // -- Exec
    narrate(&mut renderer, chunk("text", "\n\ntext"));
    draw(&mut renderer, inference_completed());
    renderer.flush();

    // -- Check
    assert_eq!(sink.snapshot(), "  text\n");
    Ok(())
}

// ---------------------------------------------------------------------------
// The paint width: the projection runs at the surface's columns
// ---------------------------------------------------------------------------

/// A table whose natural width is wider than either surface the test paints at,
/// so the shared projector's fit step decides its columns.
const WIDE_TABLE: &str =
    "| a | b |\n| --- | --- |\n| one two three | four five six |\n| seven | eight |\n";

/// WHEN the answer carries a table, THEN it is painted at the renderer's paint
/// width: every row fits the budget the settled entry wraps at, and a wider
/// surface paints a wider table.
#[test]
fn a_table_is_painted_at_the_paint_width() -> Result<()> {
    // -- Exec
    let narrow = settled_table(30)?;
    let wide = settled_table(60)?;

    // -- Check: the rows fit the budget (the paint width less the lane head and
    // the right margin), and the two widths are two layouts.
    let narrow_width = table_width(&narrow)?;
    let wide_width = table_width(&wide)?;
    assert!(
        narrow_width <= 30 - 4,
        "a 30-column surface fits its table in 26 columns, got {narrow_width}: {narrow:?}"
    );
    assert!(
        wide_width <= 60 - 4,
        "a 60-column surface fits its table in 56 columns, got {wide_width}: {wide:?}"
    );
    assert!(
        narrow_width < wide_width,
        "a wider surface paints a wider table: {narrow_width} vs {wide_width}"
    );

    // -- Check: one table, closed once.
    assert_eq!(
        wide.iter().filter(|row| row.starts_with('╰')).count(),
        1,
        "one bottom border: {wide:?}"
    );
    Ok(())
}

/// The table rows a renderer at `columns` paints for [`WIDE_TABLE`], the streamed
/// block and the settled one alike.
fn settled_table(columns: usize) -> Result<Vec<String>> {
    let sink = SharedSink::new();
    let mut renderer = plain(&sink).with_columns(columns);
    draw(&mut renderer, inference_started());
    narrate(&mut renderer, chunk(WIDE_TABLE, WIDE_TABLE));
    draw(&mut renderer, inference_completed());
    renderer.flush();
    Ok(table_rows(&strip(&sink.snapshot())))
}

/// The table's rows in `out`, in paint order, each without the block's lane head.
fn table_rows(out: &str) -> Vec<String> {
    out.lines()
        .map(|line| line.strip_prefix(assistant_head().as_str()).unwrap_or(line))
        .filter(|line| line.starts_with(['╭', '│', '├', '╰']))
        .map(str::to_string)
        .collect()
}

/// The table's width in `rows`: every row of one table is the same width, so the
/// first one's measure is the table's, and a row that disagrees fails here.
fn table_width(rows: &[String]) -> Result<usize> {
    let first = rows
        .first()
        .ok_or_else(|| format!("the block paints a table: {rows:?}"))?;
    let width = unicode_width::UnicodeWidthStr::width(first.as_str());
    for row in rows {
        assert_eq!(
            unicode_width::UnicodeWidthStr::width(row.as_str()),
            width,
            "every row of one table is one width: {rows:?}"
        );
    }
    Ok(width)
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

/// A renderer on a color terminal: escapes are on and the spinner is enabled.
fn colored(sink: &SharedSink) -> StderrUiRenderer<SharedSink> {
    renderer(sink, true)
}

/// A renderer on a plain stream: no escapes, no spinner.
fn plain(sink: &SharedSink) -> StderrUiRenderer<SharedSink> {
    renderer(sink, false)
}

fn renderer(sink: &SharedSink, stderr_is_tty: bool) -> StderrUiRenderer<SharedSink> {
    StderrUiRenderer::new(
        sink.clone(),
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        stderr_is_tty,
        mocha_theme(),
    )
}

fn inference_started() -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Started {
        inference: InferenceId::mint(),
    })
}

fn inference_completed() -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Completed {
        usage: Usage {
            input_tokens: 0,
            output_tokens: 0,
            total_tokens: None,
            reasoning_tokens: None,
            cost: None,
            cost_complete: true,
        },
    })
}

fn chunk(delta: &str, aggregated: &str) -> NarrationEvent {
    NarrationEvent::InferenceChunk {
        inference: InferenceId::mint(),
        delta: delta.to_string(),
        aggregated: aggregated.to_string(),
    }
}

/// What the plain projection makes of `markdown` at the width the fixture's
/// renderer paints at: its rows, newline-joined and closed by a newline.
fn projection_text(markdown: &str) -> String {
    let theme = mocha_theme();
    let mut out = String::new();
    for line in render_markdown_lines(markdown, Some(stream_budget())) {
        out.push_str(&line.styled_line(false, &theme));
        out.push('\n');
    }
    out
}

/// The block a reader sees: the projection's rows under the lane's own head,
/// which rides the block's first row alone.
fn block_text(markdown: &str) -> String {
    format!("{}{}", assistant_head(), projection_text(markdown))
}
