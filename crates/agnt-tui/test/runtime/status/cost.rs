//! The footer's money text: every byte the session cost line prints.

use agnt_runtime::llm::SessionCost;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// One recorded call: the price it reported, and whether the price covers the
/// whole call.
type Recorded = (Option<f64>, bool);

/// One case: the calls a session recorded, and the money text it prints.
type Case<'a> = (&'a [Recorded], Option<&'a str>);

/// WHEN the footer prints a session's money, THE drawer SHALL derive the bytes
/// the runtime's old label produced: the summed dollars, and the `+` that marks
/// them a lower bound.
#[test]
fn test_runtime_status_cost_label_prints_the_established_bytes() -> Result<()> {
    // -- Setup & Fixtures: one session per shape the money text distinguishes.
    let cases: [Case<'_>; 10] = [
        (&[(Some(0.001), true), (Some(0.002), true)], Some("$0.003")),
        (&[(Some(0.001), true), (None, false)], Some("$0.001+")),
        (&[(None, false), (None, false)], None),
        (
            &[(Some(0.001), true), (Some(0.004), false)],
            Some("$0.005+"),
        ),
        (&[(Some(0.004), false)], Some("$0.004+")),
        (
            &[(Some(0.001), false), (Some(0.002), false)],
            Some("$0.003+"),
        ),
        (&[(Some(0.0), false)], None),
        (&[], None),
        (&[(Some(0.0), true)], Some("$0.000")),
        (&[(Some(1.5), false)], Some("$1.50+")),
    ];

    // -- Exec & Check
    for (records, expected) in cases {
        let mut cost = SessionCost::default();
        for (total, complete) in records {
            cost.record(*total, *complete);
        }
        assert_eq!(
            crate::test_support::cost_label(&cost).as_deref(),
            expected,
            "records={records:?}"
        );
    }
    Ok(())
}
