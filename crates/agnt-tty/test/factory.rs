use crate::renderer::{RenderInput, UiRenderer};
use agnt_kernel::{SessionRecord, TurnRecord};
use agnt_render::{Theme, ThemeName};

use crate::factory::{StderrUiFactory, UiRendererFactory};
use crate::policy::{ContentTier, UiPolicy, Verbosity};

#[test]
fn factory_creates_renderer_without_core_loop_changes() {
    let factory = StderrUiFactory::new(
        Vec::<u8>::new(),
        false,
        Theme::from(&ThemeName::CatppuccinMocha.resolve()),
    );
    let mut renderer = factory.create(UiPolicy {
        quiet: false,
        verbosity: Verbosity::Normal,
        tier: ContentTier::Bodies,
    });

    renderer.tick();
    let record = SessionRecord::Turn(TurnRecord::Completed { duration_ms: 0 });
    renderer.draw(RenderInput::Record(&record));
    renderer.flush();
}
