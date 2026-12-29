//! The compaction trigger's meter: what the decision records, what a settled
//! completion writes, and what a compaction forgets.

use crate::hook::anchor_meter::AnchorMeter;

use rig::completion::Usage;
use rig::conversation::MessageId;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A usage reporting both counters and no total.
fn usage(input: u64, output: u64) -> Usage {
    Usage::new().input_tokens(input).output_tokens(output)
}

/// WHEN a request is recorded and a completion settles, THE meter SHALL answer
/// an anchor through the entry the request counted through.
#[test]
fn test_hook_anchor_meter_records_the_request_and_anchors_the_usage() -> Result<()> {
    // -- Setup & Fixtures
    let meter = AnchorMeter::default();
    let through = MessageId::default();

    // -- Exec
    meter.record_request(through);
    meter.record_usage(usage(1_000, 10));
    let anchor = meter.anchor();

    // -- Check
    let anchor = anchor.ok_or("a recorded request anchors the usage")?;
    assert_eq!(
        anchor.through, through,
        "the anchor counts through the metered entry"
    );
    assert_eq!(
        anchor.usage.context_tokens(),
        Some(1_010),
        "the anchor carries the reported usage"
    );
    Ok(())
}

/// WHEN a completion settles for a request the decision never recorded, THE
/// meter SHALL NOT anchor it: there is no entry the usage counts through.
#[test]
fn test_hook_anchor_meter_usage_without_a_request_does_not_anchor() -> Result<()> {
    // -- Setup & Fixtures
    let meter = AnchorMeter::default();

    // -- Exec
    meter.record_usage(usage(700, 20));

    // -- Check
    assert!(
        meter.anchor().is_none(),
        "an unrecorded request has no entry to anchor on"
    );
    Ok(())
}

/// WHEN the context is rewritten by a compaction, THE meter SHALL forget the
/// anchor: it describes what was sent before it.
#[test]
fn test_hook_anchor_meter_reset_forgets_the_anchor() -> Result<()> {
    // -- Setup & Fixtures
    let meter = AnchorMeter::default();
    meter.record_request(MessageId::default());
    meter.record_usage(usage(1_000, 10));

    // -- Exec
    meter.reset();

    // -- Check
    assert!(meter.anchor().is_none(), "the anchor is forgotten");
    Ok(())
}

/// WHEN the runtime records the request's fixed inputs, THE meter SHALL answer
/// them, and SHALL keep them across a reset: a compaction rewrites messages,
/// never the preamble or the tool definitions.
#[test]
fn test_hook_anchor_meter_keeps_the_fixed_inputs_across_a_reset() -> Result<()> {
    // -- Setup & Fixtures
    let meter = AnchorMeter::default();
    meter.record_request(MessageId::default());
    meter.record_usage(usage(1_000, 10));

    // -- Exec
    meter.set_fixed_inputs(Some("PREAMBLE".to_string()), Some("[]".to_string()));
    meter.reset();

    // -- Check
    assert!(meter.anchor().is_none(), "the anchor is forgotten");
    assert_eq!(
        meter.fixed_inputs(),
        (Some("PREAMBLE".to_string()), Some("[]".to_string())),
        "the fixed inputs survive the reset"
    );
    Ok(())
}

/// WHEN one clone records, THE meter those clones share SHALL answer it: the
/// turn executor, the hook chain and the runtime each hold one.
#[test]
fn test_hook_anchor_meter_clones_share_one_cell() -> Result<()> {
    // -- Setup & Fixtures
    let meter = AnchorMeter::default();
    let holder = meter.clone();

    // -- Exec
    holder.record_request(MessageId::default());
    holder.record_usage(usage(300, 30));

    // -- Check
    let anchor = meter
        .anchor()
        .ok_or("a clone writes the cell the original reads")?;
    assert_eq!(
        anchor.usage.context_tokens(),
        Some(330),
        "a clone writes the cell the original reads"
    );
    Ok(())
}
