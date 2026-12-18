//! The render-stats band: the one message that moves it, and the counters it
//! reports.
//!
//! The band is the loop's own instrument, so its toggle is a flag on the model and
//! its counters are derived from the facts the loop holds — never read for a press,
//! never carried by one.

use agnt_kernel::Usage;
use agnt_render::footer::CostTotal;

use crate::tty_loop::effect::Effect;
use crate::tty_loop::facts::SessionFacts;
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::status::LoopStatus;
use crate::tty_loop::test::support::{frame, key, model, tail_message, type_text};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The call the fixtures fold into the session facts: 1 200 tokens, 40 of them
/// reasoning, and a tenth of a cent.
fn call() -> Usage {
    Usage {
        input_tokens: 900,
        output_tokens: 300,
        total_tokens: Some(1_200),
        reasoning_tokens: Some(40),
        cost: Some(0.0012),
        cost_complete: true,
    }
}

/// The identity and the window the mode reports. The spend is not among them: the
/// loop records that from the turns it hosts.
fn status() -> LoopStatus {
    LoopStatus::new("anthropic/x", None).with_context_window(Some(10_000))
}

/// The settle that folds one priced call into the loop's own facts.
fn settled_call() -> LoopMsg {
    LoopMsg::Transcript {
        rows: Vec::new(),
        usage: vec![call()],
    }
}

// endregion:    --- Fixtures

// region:    --- Toggle

/// WHEN `/stats` is confirmed, THEN the band is on, and WHEN it is confirmed again,
/// THEN the band is off: one press, one move, and the executor is asked nothing.
#[test]
fn test_model_stats_toggles_the_band_on_and_off() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    assert!(!model.stats_visible(), "the band starts hidden");

    // -- Exec & Check
    assert_eq!(model.update(LoopMsg::ToggleStats), Effect::None);
    assert!(model.stats_visible(), "the first press shows the band");
    assert_eq!(model.update(LoopMsg::ToggleStats), Effect::None);
    assert!(!model.stats_visible(), "the second press hides the band");
    Ok(())
}

/// WHEN another command or a key arrives, THEN the band's visibility is unchanged:
/// `/stats` is the one thing that moves it.
#[test]
fn test_model_stats_keeps_the_band_for_every_other_message() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(LoopMsg::ToggleStats);

    // -- Exec
    key(&mut model, LoopKey::Char('x'));
    model.update(LoopMsg::StatusBlock(SessionFacts::default()));
    model.update(LoopMsg::Help);
    model.update(LoopMsg::Status(status()));
    key(&mut model, LoopKey::Esc);

    // -- Check
    assert!(
        model.stats_visible(),
        "no other message turns the band off: {model:?}"
    );
    Ok(())
}

// endregion:    --- Toggle

// region:    --- Counters

/// WHEN the session reported a call and a window, THEN the band's counters are
/// those facts: the newest total, the window it was measured against, and the spend
/// the loop recorded.
#[test]
fn test_model_stats_band_reports_the_facts_the_loop_holds() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(LoopMsg::Status(status()));
    model.update(settled_call());

    // -- Exec
    let band = model.stats_band();

    // -- Check
    assert_eq!(band.tokens, Some(1_200));
    assert_eq!(band.window, Some(10_000));
    assert_eq!(
        band.cost,
        Some(CostTotal {
            total: 0.0012,
            lower_bound: false,
        })
    );
    assert_eq!(
        (band.queued, band.live),
        (0, 0),
        "nothing is waiting and nothing is live"
    );
    Ok(())
}

/// WHEN no call settled and no window was resolved, THEN the counters stay absent:
/// the band reports what the loop holds and invents nothing.
#[test]
fn test_model_stats_band_reports_nothing_it_does_not_hold() -> Result<()> {
    // -- Setup & Fixtures
    let model = model();

    // -- Exec
    let band = model.stats_band();

    // -- Check
    assert_eq!((band.tokens, band.window, band.cost), (None, None, None));
    Ok(())
}

/// WHEN a turn owns the line with a prompt queued behind it and a tail growing, THEN
/// the band reports both counts the loop keeps beside the session's facts.
#[test]
fn test_model_stats_band_counts_the_queue_and_the_live_tail() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(LoopMsg::RunTurn("the running turn".to_string()));
    type_text(&mut model, "behind it");
    key(&mut model, LoopKey::Enter);
    model.update(frame(vec![tail_message(0, "growing")]));

    // -- Exec
    let band = model.stats_band();

    // -- Check
    assert_eq!(band.queued, 1, "the queued prompt is counted");
    assert_eq!(band.live, 1, "the growing tail entry is counted");
    Ok(())
}

// endregion:    --- Counters
