//! The log surface the tuiless modes paint on: one type over both drawers.
//!
//! Which drawer answers is a construction choice. The drain, the lanes, and the
//! forwarding are the same either way, so the mode builds one surface here and
//! hands the drain a value it does not have to know the shape of.

use agnt_tty::UiPolicy;
use agnt_tty::UiRendererFactory;
use agnt_tty::renderer::{RenderInput, UiRenderer};
use agnt_tty::transcript_view::DEFAULT_WIDTH;

// region:    --- Types

/// The log surface this process paints on: the text rows, or the JSON lines.
///
/// One type for both, because the mode builds one surface and hands it to a
/// drain written once. The text drawer is the larger of the two, so it rides
/// boxed and the enum stays one word wide.
pub(crate) enum LogRenderer<W: std::io::Write> {
    Text(Box<agnt_tty::renderer::StderrUiRenderer<W>>),
    Json(agnt_tty::renderer::JsonLogRenderer<W>),
}

// endregion: --- Types

// region:    --- LogRenderer: Impls

impl<W: std::io::Write> LogRenderer<W> {
    /// Draw the boot-complete datum on this surface.
    ///
    /// One call, two drawings: the text surface paints its banner row, the JSON
    /// surface emits its `boot` line. The datum is the mode's; the wording and
    /// the `-q` gate stay the drawer's.
    pub(crate) fn draw_ready(&mut self, agent: &str, local_url: &str) {
        match self {
            Self::Text(renderer) => renderer.draw_ready(agent, local_url),
            Self::Json(renderer) => renderer.draw_ready(agent, local_url),
        }
    }
}

impl<W: std::io::Write> UiRenderer for LogRenderer<W> {
    fn draw(&mut self, input: RenderInput<'_>) {
        match self {
            Self::Text(renderer) => renderer.draw(input),
            Self::Json(renderer) => renderer.draw(input),
        }
    }

    fn flush(&mut self) {
        match self {
            Self::Text(renderer) => renderer.flush(),
            Self::Json(renderer) => renderer.flush(),
        }
    }

    fn tick(&mut self) {
        match self {
            Self::Text(renderer) => renderer.tick(),
            Self::Json(renderer) => renderer.tick(),
        }
    }
}

// endregion: --- LogRenderer: Impls

// region:    --- Functions

/// The renderer both tuiless modes paint with, built once per process.
///
/// The theme resolves at mode entry and the surface paints what it is handed;
/// `surface.is_tty()` is the whole color decision, so a container logs
/// escape-free without a second switch to keep in step. `cwd` is the session's
/// working directory: a pending call's card plans its paths there, and the
/// renderer never resolves one of its own. The columns are probed here, at the
/// mode boundary, so a streamed markdown table is projected at the width the log
/// is being read in rather than at its natural width. The format is the surface's
/// own: the text drawer paints rows, the JSON drawer writes one object per line.
pub(crate) fn build_renderer<W: std::io::Write>(
    writer: W,
    ui_policy: UiPolicy,
    surface: agnt_tty::LogSurface,
    theme: agnt_render::Theme,
    cwd: &std::path::Path,
) -> LogRenderer<W> {
    let kind: agnt_tty::policy::SurfaceKind = surface.kind();
    match surface.format() {
        agnt_tty::LogFormat::Text => {
            let columns = columns(surface.is_tty());
            LogRenderer::Text(Box::new(
                agnt_tty::StderrUiFactory::new(writer, surface.is_tty(), theme)
                    .with_cwd(cwd.to_path_buf())
                    .create(ui_policy)
                    .with_surface_kind(kind)
                    .with_columns(columns),
            ))
        }
        agnt_tty::LogFormat::Json => LogRenderer::Json(agnt_tty::renderer::JsonLogRenderer::new(
            writer,
            ui_policy,
            agnt_tty::renderer::wall_clock,
        )),
    }
}

/// The columns this surface paints at: the terminal's own, or the fallback a run
/// without one keeps.
pub(super) fn columns(is_terminal: bool) -> usize {
    if !is_terminal {
        return DEFAULT_WIDTH;
    }
    crossterm::terminal::size().map_or(DEFAULT_WIDTH, |(columns, _)| usize::from(columns))
}

// endregion: --- Functions
