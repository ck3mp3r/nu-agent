use super::*;

/// `render_needed` is set by the reducer fold; `render_if_needed` skips when
/// not dirty or too soon, and fires (clearing the flag) when dirty and elapsed.
#[test]
fn render_needed_gating() -> Result<()> {
    // -- Setup & Fixtures
    let mut coord = RuntimeCoordinator::new(80, 24, None);
    coord.set_render_needed(false);
    assert!(!coord.render_needed());

    // -- Exec
    coord.reduce_record_batch([inference_started()]);

    // -- Check: the reducer fold marks the frame dirty.
    assert!(coord.render_needed());

    // -- Setup & Fixtures: not dirty.
    let mut clean = RuntimeCoordinator::new(80, 24, None);
    clean.set_render_needed(false);
    clean.set_last_render_at(Instant::now() - Duration::from_secs(1));
    // No live terminal is opened, so the test backend stands in for the live one.
    let mut live: Option<&mut ratatui::Terminal<ratatui::backend::TestBackend>> = None;

    // -- Exec & Check: skips when not dirty.
    assert!(clean.render_if_needed(&mut live).is_ok());
    assert!(!clean.render_needed());

    // -- Setup & Fixtures: a state change inside the frame interval.
    let mut soon = RuntimeCoordinator::new(80, 24, None);
    soon.set_render_needed(true);
    soon.set_last_render_at(Instant::now());
    let mut live: Option<&mut ratatui::Terminal<ratatui::backend::TestBackend>> = None;

    // -- Exec & Check: a state change paints on the pass that marked it, even
    // inside the interval — only the clock-only frame is paced.
    assert!(soon.render_if_needed(&mut live).is_ok());
    assert!(!soon.render_needed());

    // -- Setup & Fixtures: dirty and elapsed.
    let mut elapsed = RuntimeCoordinator::new(80, 24, None);
    elapsed.set_render_needed(true);
    elapsed.set_last_render_at(Instant::now() - Duration::from_secs(1));
    let mut live: Option<&mut ratatui::Terminal<ratatui::backend::TestBackend>> = None;

    // -- Exec & Check: fires and clears the flag.
    assert!(elapsed.render_if_needed(&mut live).is_ok());
    assert!(!elapsed.render_needed());
    Ok(())
}
