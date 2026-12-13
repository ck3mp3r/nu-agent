use std::io::Write;
use std::path::PathBuf;

use agnt_render::Theme;

use crate::renderer::UiRenderer;

use crate::policy::UiPolicy;

use crate::renderer::StderrUiRenderer;

pub trait UiRendererFactory {
    type Renderer: UiRenderer;

    fn create(self, policy: UiPolicy) -> Self::Renderer;
}

pub struct StderrUiFactory<W: Write> {
    writer: W,
    stderr_is_tty: bool,
    theme: Theme,
    cwd: Option<PathBuf>,
}

impl<W: Write> StderrUiFactory<W> {
    pub fn new(writer: W, stderr_is_tty: bool, theme: Theme) -> Self {
        Self {
            writer,
            stderr_is_tty,
            theme,
            cwd: None,
        }
    }

    /// Hand the renderer the session's working directory, so a pending call's
    /// relative path resolves where it will run. The mode boundary owns the value.
    pub fn with_cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }
}

impl<W: Write> UiRendererFactory for StderrUiFactory<W> {
    type Renderer = StderrUiRenderer<W>;

    fn create(self, policy: UiPolicy) -> Self::Renderer {
        let renderer = StderrUiRenderer::new(self.writer, policy, self.stderr_is_tty, self.theme);
        match self.cwd {
            Some(cwd) => renderer.with_cwd(cwd),
            None => renderer,
        }
    }
}
