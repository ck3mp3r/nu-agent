//! The streamed table oracle: a markdown table that arrives chunk by chunk, and
//! the one aligned block both surfaces paint for it.
//!
//! The pane is the width's oracle: it paints the same answer at the same content
//! width, so its cells say where the table's columns stand. The drawer paints the
//! answer as it streams, and its rows are required to be the pane's rows.
//!
//! Three defects this fixture is built to fail on: a projection that runs
//! width-free (rows the pane's columns cannot hold), a projection re-run per chunk
//! (columns that move between chunks), and a table released before it closes (more
//! than one bottom border).

use super::*;

use agnt_kernel::bus::NarrationEvent;
use agnt_kernel::{InferenceId, InferenceRecord, Usage};
use agnt_tty::renderer::StderrUiRenderer;

/// The table the answer streams: three columns whose natural width is wider than
/// the fixture's content budget, so the shared projector's fit step has to run for
/// the rows to reach the pane's columns at all.
const TABLE: &str = "\
| tool | state | note |
\
| --- | --- | --- |
\
| render | sized | the shared projector fits the table at the paint width |
\
| tty | sized | one column layout for the whole block |
";

/// The prose the answer closes on: the line that ends the table in the stream, so
/// the table is released while the call still runs.
const CLOSING: &str = "the block is one table";

/// The glyphs a projected table's rows open with: the top border, a cell row, the
/// header separator, and the bottom border.
const TABLE_GLYPHS: [char; 4] = ['╭', '│', '├', '╰'];

/// WHEN an answer whose table streams in row by row is projected at the paint
/// width, THEN the drawer SHALL paint the table the pane paints: one block, its
/// columns at the pane's widths, and exactly one bottom border at its end.
#[test]
fn test_oracle_streamed_table_is_one_aligned_block() -> Result<()> {
    // -- Setup & Fixtures: the pane paints the whole answer, so its cells are the
    // table's final layout.
    let markdown = answer();
    let expected = pane_table(&markdown)?;
    let sink = Recorder::default();
    let mut renderer = drawer(&sink);

    // -- Exec: the answer streams in, one table row per chunk.
    draw(&mut renderer, started());
    for chunk in chunks(&markdown) {
        narrate(&mut renderer, chunk);
    }

    // -- Check: the table is on screen while the call still runs, and it is the
    // pane's table — same rows, same order, same columns.
    let streamed = table_rows(&drawer_rows(&sink.snapshot())?);
    assert_eq!(
        streamed, expected,
        "the streamed table is the pane's table, row for row"
    );
    assert_eq!(
        streamed.iter().filter(|row| row.starts_with('╰')).count(),
        1,
        "one bottom border, at the table's end: {streamed:?}"
    );

    // -- Exec: the call settles.
    draw(&mut renderer, completed());
    renderer.flush();

    // -- Check: the settle adds no table row and moves none.
    let settled = table_rows(&drawer_rows(&sink.snapshot())?);
    assert_eq!(
        settled, streamed,
        "the settled block paints the table the stream painted"
    );
    Ok(())
}

// region:    --- Fixtures

/// The answer the fixture streams: the table, then the prose that ends it.
fn answer() -> String {
    format!("{TABLE}\n{CLOSING}\n")
}

/// The answer as the producer sends it: cumulative chunks, each one a table row
/// further on, and the last one closing the table with the prose under it.
fn chunks(markdown: &str) -> Vec<NarrationEvent> {
    let inference = InferenceId::mint();
    let mut ends: Vec<usize> = TABLE
        .match_indices('\n')
        .map(|(index, _)| index + 1)
        .collect();
    ends.push(markdown.len());
    let mut sent = 0;
    ends.into_iter()
        .map(|end| {
            let delta = markdown[sent..end].to_string();
            sent = end;
            NarrationEvent::InferenceChunk {
                inference,
                delta,
                aggregated: markdown[..end].to_string(),
            }
        })
        .collect()
}

/// The rows the pane paints for `markdown` as an assistant answer: its transcript,
/// less the boot chrome, less each row's lane head.
fn pane_table(markdown: &str) -> Result<Vec<String>> {
    let records = records(markdown);
    let rows = pane_rows(&records)?;
    let rows: Vec<String> = rows
        .iter()
        .map(|row| row.text.trim_start_matches(' ').to_string())
        .collect();
    let table = table_rows(&rows);
    if table.is_empty() {
        return Err(format!("the pane paints the table's rows: {rows:?}").into());
    }
    Ok(table)
}

/// The records the pane folds for `markdown` as an assistant answer.
fn records(markdown: &str) -> Vec<SessionRecord> {
    let inference = InferenceId::mint();
    vec![
        SessionRecord::Session(agnt_kernel::SessionLifecycle::Started {
            session_id: agnt_kernel::SessionId::new("session-1"),
            hydrated: false,
        }),
        SessionRecord::Inference(InferenceRecord::Started { inference }),
        SessionRecord::Inference(InferenceRecord::Chunk {
            inference,
            delta: markdown.to_string(),
            aggregated: markdown.to_string(),
        }),
        SessionRecord::Inference(InferenceRecord::Completed {
            usage: Usage {
                input_tokens: 0,
                output_tokens: 0,
                total_tokens: None,
                reasoning_tokens: None,
                cost: None,
                cost_complete: true,
            },
        }),
    ]
}

// endregion: --- Fixtures

// region:    --- Drawer

/// The drawer at the pane's content width: the same width, so a table's columns
/// are the columns both surfaces measure.
fn drawer(sink: &Recorder) -> StderrUiRenderer<Recorder> {
    StderrUiRenderer::new(
        sink.clone(),
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        false,
        Theme::default(),
    )
    .with_columns(WIDTH)
}

/// One record folded by the drawer.
fn draw(renderer: &mut StderrUiRenderer<Recorder>, record: SessionRecord) {
    renderer.draw(DrawerInput::Record(&record));
}

/// One narration datum folded by the drawer.
fn narrate(renderer: &mut StderrUiRenderer<Recorder>, event: NarrationEvent) {
    renderer.draw(DrawerInput::Narration(&event));
}

fn started() -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Started {
        inference: InferenceId::mint(),
    })
}

fn completed() -> SessionRecord {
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

/// A writer the fixture keeps a handle on, so the drawer's bytes can be read
/// between chunks instead of only after the run.
#[derive(Clone, Default)]
struct Recorder(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);

impl Recorder {
    /// Everything written so far, as text.
    fn snapshot(&self) -> String {
        String::from_utf8(self.0.borrow().clone()).unwrap_or_default()
    }
}

impl std::io::Write for Recorder {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// endregion: --- Drawer

// region:    --- Rows

/// The drawer's rows: what it wrote, less the lane head it opened the block with.
///
/// The block writes its attribution once, before its first row, so only the first
/// painted row carries a head; the pane carries it on every row.
fn drawer_rows(out: &str) -> Result<Vec<String>> {
    let mut rows = Vec::new();
    for (index, row) in out.split('\n').enumerate() {
        if row.is_empty() {
            continue;
        }
        let row = if index == 0 {
            row.strip_prefix("  ")
                .ok_or_else(|| format!("the block opens with its lane head: {row:?}"))?
        } else {
            row
        };
        rows.push(row.to_string());
    }
    Ok(rows)
}

/// The table's rows among `rows`, in paint order.
fn table_rows(rows: &[String]) -> Vec<String> {
    rows.iter()
        .filter(|row| {
            row.chars()
                .next()
                .is_some_and(|ch| TABLE_GLYPHS.contains(&ch))
        })
        .cloned()
        .collect()
}

// endregion: --- Rows
