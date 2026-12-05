use std::io::Write;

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
}

impl<W: Write> StderrUiFactory<W> {
    pub fn new(writer: W, stderr_is_tty: bool, theme: Theme) -> Self {
        Self {
            writer,
            stderr_is_tty,
            theme,
        }
    }
}

impl<W: Write> UiRendererFactory for StderrUiFactory<W> {
    type Renderer = StderrUiRenderer<W>;

    fn create(self, policy: UiPolicy) -> Self::Renderer {
        StderrUiRenderer::new(self.writer, policy, self.stderr_is_tty, self.theme)
    }
}
