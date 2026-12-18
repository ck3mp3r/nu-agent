//! The messages that carry no key: what `update` does with a resize.

use crate::tty_loop::effect::Effect;
use crate::tty_loop::msg::LoopMsg;
use crate::tty_loop::test::support::model;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN a resize arrives, THEN the model records the width and no effect leaves.
#[test]
fn test_model_resize_records_the_width() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();

    // -- Exec
    let effect = model.update(LoopMsg::Resize {
        columns: 40,
        rows: 12,
    });

    // -- Check
    assert_eq!(effect, Effect::None);
    assert_eq!(model.columns(), 40);
    Ok(())
}
