//! The status record: what a call reported, and what a switch report moves.

use agnt_kernel::Usage;
use agnt_render::footer::CostTotal;

use crate::tty_loop::report::{AttachedSession, SwitchReport};
use crate::tty_loop::status::LoopStatus;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN a call settles with a total and a price, THEN the tail carries that total
/// and the accumulator adds that call's money: one fold per call.
#[test]
fn test_status_fold_usage_takes_the_newest_total_and_adds_the_cost() -> Result<()> {
    // -- Setup & Fixtures
    let mut status = LoopStatus::new("anthropic/x", None);

    // -- Exec
    status.fold_usage(&usage(Some(1_200), Some(40), Some(0.25), true));

    // -- Check
    let tail = status
        .footer(None, &status.identity())
        .usage
        .ok_or("should hold a tail")?;
    assert_eq!(tail.latest_total, 1_200);
    assert_eq!(tail.reasoning, Some(40));
    assert_eq!(
        tail.cost,
        Some(CostTotal {
            total: 0.25,
            lower_bound: false,
        })
    );
    Ok(())
}

/// WHEN a wire omits the total, THEN the count the call before it reported stays:
/// an absent total is not a zero.
#[test]
fn test_status_fold_usage_keeps_the_count_when_the_total_is_absent() -> Result<()> {
    // -- Setup & Fixtures
    let mut status = LoopStatus::new("anthropic/x", None);
    status.fold_usage(&usage(Some(900), None, None, false));

    // -- Exec
    status.fold_usage(&usage(None, Some(7), None, false));

    // -- Check
    let tail = status
        .footer(None, &status.identity())
        .usage
        .ok_or("should hold a tail")?;
    assert_eq!(tail.latest_total, 900);
    assert_eq!(tail.reasoning, Some(7));
    Ok(())
}

/// WHEN a call reported no reasoning count, THEN the tail reports none: the newest
/// call's own answer replaces the one before it.
#[test]
fn test_status_fold_usage_drops_the_reasoning_count_of_an_earlier_call() -> Result<()> {
    // -- Setup & Fixtures
    let mut status = LoopStatus::new("anthropic/x", None);
    status.fold_usage(&usage(Some(10), Some(3), None, false));

    // -- Exec
    status.fold_usage(&usage(Some(20), None, None, false));

    // -- Check
    let tail = status
        .footer(None, &status.identity())
        .usage
        .ok_or("should hold a tail")?;
    assert_eq!(tail.reasoning, None);
    Ok(())
}

/// WHEN no call carried a price, THEN the accumulator is unpriced: the footer draws
/// no money segment rather than a zero.
#[test]
fn test_status_fold_usage_leaves_an_unpriced_session_unpriced() -> Result<()> {
    // -- Setup & Fixtures
    let mut status = LoopStatus::new("anthropic/x", None);

    // -- Exec
    status.fold_usage(&usage(Some(10), None, None, false));

    // -- Check
    let cost = status
        .footer(None, &status.identity())
        .usage
        .and_then(|usage| usage.cost);
    assert_eq!(cost, None, "an unpriced session draws no money");
    Ok(())
}

/// WHEN a model switch applied, THEN the facts it moved — the pair and the window —
/// follow it, and the spend the loop recorded stays: a report names who runs, never
/// what the session cost.
#[test]
fn test_status_fold_report_moves_the_facts_and_keeps_the_spend() -> Result<()> {
    // -- Setup & Fixtures
    let mut status = LoopStatus::new("before/x", Some("reviewer".to_string()))
        .with_location(Some("~/proj".to_string()), Some("main".to_string()))
        .with_context_window(Some(1_000));
    status.fold_usage(&usage(Some(10), None, Some(0.5), true));
    let applied = LoopStatus::new("after/y", Some("coder".to_string()))
        .with_location(Some("~/proj".to_string()), Some("main".to_string()))
        .with_context_window(Some(2_000));

    // -- Exec
    status.fold_report(&SwitchReport::Model(Ok(applied)));

    // -- Check
    assert_eq!(status.identity(), "after/y");
    assert_eq!(status.agent(), Some("coder"));
    let identity = status.identity();
    let facts = status.footer(None, &identity);
    assert_eq!(facts.usage.map(|usage| usage.window_max), Some(Some(2_000)));
    assert_eq!(facts.branch, Some("main"));
    assert_eq!(facts.usage.map(|usage| usage.latest_total), Some(10));
    assert_eq!(
        facts.usage.and_then(|usage| usage.cost),
        Some(CostTotal {
            total: 0.5,
            lower_bound: false,
        })
    );
    Ok(())
}

/// WHEN a session switch attached a session, THEN the facts move to the session now
/// attached: the footer names the session that is running.
#[test]
fn test_status_fold_report_moves_on_a_session_switch() -> Result<()> {
    // -- Setup & Fixtures
    let mut status = LoopStatus::new("before/x", None);
    let attached = AttachedSession::new(
        Vec::new(),
        LoopStatus::new("after/z", Some("coder".to_string())),
    );

    // -- Exec
    status.fold_report(&SwitchReport::Session(Ok(attached)));

    // -- Check
    assert_eq!(status.identity(), "after/z");
    assert_eq!(status.agent(), Some("coder"));
    Ok(())
}

/// WHEN a switch applied nothing, THEN every fact stays as it was: the reason it
/// failed is a row, not a footer.
#[test]
fn test_status_fold_report_keeps_the_facts_when_a_switch_applied_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let before = LoopStatus::new("before/x", Some("reviewer".to_string()))
        .with_location(Some("~/proj".to_string()), Some("main".to_string()));
    let mut status = before.clone();

    // -- Exec
    status.fold_report(&SwitchReport::Agent(Err("no such persona".to_string())));
    status.fold_report(&SwitchReport::Model(Err("no such model".to_string())));
    status.fold_report(&SwitchReport::Session(Err("no such session".to_string())));

    // -- Check
    assert_eq!(status, before);
    Ok(())
}

/// WHEN a report names a session, THEN adopting it keeps the spend this loop has
/// already recorded: the loop owns the accumulator, the mode owns the facts.
#[test]
fn test_status_adopt_keeps_the_recorded_spend() -> Result<()> {
    // -- Setup & Fixtures
    let mut status = LoopStatus::new("before/x", None);
    status.fold_usage(&usage(Some(10), None, Some(0.25), true));
    let report = LoopStatus::new("after/y", None);

    // -- Exec
    status.adopt(report);

    // -- Check
    assert_eq!(status.identity(), "after/y");
    assert_eq!(
        status
            .footer(None, &status.identity())
            .usage
            .map(|usage| usage.latest_total),
        Some(10)
    );
    Ok(())
}

// region:    --- Test Support

/// One call's totals, as the completion record carries them.
fn usage(total: Option<u64>, reasoning: Option<u64>, cost: Option<f64>, complete: bool) -> Usage {
    Usage {
        input_tokens: 1,
        output_tokens: 1,
        total_tokens: total,
        reasoning_tokens: reasoning,
        cost,
        cost_complete: complete,
    }
}

// endregion: --- Test Support
