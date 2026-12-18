//! The session's item list as the loop hands it to a suite: the drawer type and
//! the fixtures that fold a turn into it, or read one back out of a host.

use crate::tty_loop::effect::Effect;
use crate::tty_loop::msg::{LoopKey, LoopMsg};

use super::paint_stream::{RecordingWriter, regions};
use super::script::quit;

// region:    --- Support

/// The session's drawer: the item list the loop and every turn it hosts fold
/// into.
pub(crate) type Drawer =
    std::sync::Arc<std::sync::Mutex<crate::transcript_view::TranscriptView<std::io::Sink>>>;

/// One assistant reply folded into the session's drawer, as the turn that painted
/// it leaves it: the record folds, and the rows the frame holds are answered.
pub(crate) fn settle_reply(
    drawer: &Drawer,
    text: &str,
) -> core::result::Result<(), Box<dyn std::error::Error>> {
    use crate::renderer::{RenderInput, UiRenderer};
    use agnt_kernel::{InferenceId, InferenceRecord, SessionRecord, Usage};

    let answer = SessionRecord::Inference(InferenceRecord::Chunk {
        inference: InferenceId::mint(),
        delta: text.to_string(),
        aggregated: text.to_string(),
    });
    let completed = SessionRecord::Inference(InferenceRecord::Completed {
        usage: Usage {
            input_tokens: 0,
            output_tokens: 0,
            total_tokens: None,
            reasoning_tokens: None,
            cost: None,
            cost_complete: false,
        },
    });
    let mut guard = drawer.lock().map_err(|_| "the drawer")?;
    guard.draw(RenderInput::Record(&answer));
    guard.draw(RenderInput::Record(&completed));
    // The turn answers the rows its frame holds as it folds, so the next answer
    // starts below them.
    let _ = guard.pending_rows();
    Ok(())
}

/// A loop surface whose drawer answers at `columns`: the session's item list, as
/// the mode hands it to the loop.
pub(crate) fn surface_at(
    paint: crate::tty_loop::LoopPaint,
    columns: usize,
) -> crate::tty_loop::LoopSurface {
    use crate::policy::UiPolicy;

    let view = crate::transcript_view::TranscriptView::new(
        std::io::sink(),
        columns,
        paint.use_color,
        UiPolicy {
            quiet: false,
            verbosity: crate::policy::Verbosity::Normal,
            tier: crate::policy::ContentTier::Bodies,
        },
        paint.theme,
    );
    crate::tty_loop::LoopSurface::new(paint, std::sync::Arc::new(std::sync::Mutex::new(view)))
}

/// The prompt echo a fresh host paints, and everything that host painted, after an
/// optional theme report.
///
/// The echo is the row the loop derives itself, so it is the one row a theme move
/// is visible in: the submitted prompt carries an inline code span, which the
/// drawer paints in the theme's code ink. A host that adopted the report and one
/// that did not therefore paint different bytes for the same prompt.
///
/// The host paints on the production fallback surface: the caller reads the echo rows
/// themselves, so the size is named here rather than probed — a narrower pane would wrap
/// the block and hand back two rows where the drawer wrote one.
pub(crate) fn echo_of_submission(
    theme: Option<agnt_render::ThemeName>,
) -> core::result::Result<(Vec<String>, String), Box<dyn std::error::Error>> {
    use crate::tty_loop::host::{FALLBACK_COLUMNS, FALLBACK_ROWS, LoopHost};
    use crate::tty_loop::report::SwitchReport;

    let writer = RecordingWriter::default();
    let (tx, rx) = std::sync::mpsc::channel();
    let paint = crate::tty_loop::LoopPaint {
        use_color: true,
        theme: agnt_render::Theme::from(&agnt_render::ThemeName::default().resolve()),
        ..crate::tty_loop::LoopPaint::default()
    };
    let surface = surface_at(paint, crate::transcript_view::DEFAULT_WIDTH);
    let mut host =
        LoopHost::from_size(writer.clone(), rx, surface, FALLBACK_COLUMNS, FALLBACK_ROWS);
    if let Some(theme) = theme {
        tx.send(LoopMsg::SwitchApplied(SwitchReport::Theme(Ok(theme))))?;
    }
    for ch in "see `code`".chars() {
        tx.send(LoopMsg::Key(LoopKey::Char(ch)))?;
    }
    tx.send(LoopMsg::Key(LoopKey::Enter))?;
    quit(&tx)?;
    host.run(|effect| {
        if effect == Effect::Quit {
            crate::tty_loop::effect::LoopFlow::Stop
        } else {
            crate::tty_loop::effect::LoopFlow::Continue
        }
    })?;
    let painted = writer.painted();
    let echoes = regions(&painted)
        .iter()
        .filter(|region| region.left_behind)
        .flat_map(|region| region.rows.clone())
        .filter(|row| row.contains("code"))
        .collect();
    Ok((echoes, painted))
}

// endregion: --- Support
