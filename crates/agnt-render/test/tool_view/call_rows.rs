//! The rows a surface draws for a tool call: the name line and, under it, the
//! arrowed payload line.
//!
//! Every rail that carries a timing puts the measure behind the name as one
//! `· `-separated muted segment: a tailored call splits into the name line and
//! the payload line, a `nu` rail naming a command keeps one line and takes the
//! bullet in place of the prefix, and an identity rail carries the measure
//! beside the name. A rail the entry gave no summary — an unmeasured `nu` call
//! among them — is the name line alone. An anonymous call has no name for a
//! bullet to sit beside, so it keeps one arrowed row.

use crate::tool_view::ToolView;
use crate::transcript::ir::{ContentLine, StyleHint};
use agnt_kernel::ToolCall;
use agnt_kernel::ToolSource;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A call whose name is `name` and whose arguments are the JSON `arguments`.
fn call(name: &str, arguments: &str) -> ToolCall {
    ToolCall::new(name, ToolSource::Builtin, arguments)
}

/// One row of a `call_rows` answer, its spans joined in order.
fn row_text(line: &ContentLine) -> String {
    line.spans.iter().map(|span| span.text.as_str()).collect()
}

/// Every row of `rows`, each as its joined span text.
fn texts(rows: &[ContentLine]) -> Vec<String> {
    rows.iter().map(row_text).collect()
}

/// WHEN a tailored call carries a display body, THE `call_rows` answer SHALL be
/// the name line with the measure and the arrowed payload line under it.
#[test]
fn test_tool_view_call_rows_splits_a_tailored_call_over_its_body() -> Result<()> {
    // -- Setup & Fixtures: (case, name, arguments, measure, expected rows).
    let cases = [
        (
            "a read over its window",
            "read",
            r#"{"path":"a.rs"}"#,
            Some("⏱ 3ms"),
            ["read · ⏱ 3ms", "→ a.rs"],
        ),
        (
            "an edit over its diff",
            "edit",
            r#"{"path":"src/render.rs"}"#,
            Some("⏱ 40ms"),
            ["edit · ⏱ 40ms", "→ src/render.rs (diff)"],
        ),
        (
            "an unmeasured glob",
            "glob",
            r#"{"pattern":"*.rs"}"#,
            None,
            ["glob", "→ *.rs"],
        ),
        (
            "a grep over its pattern",
            "grep",
            r#"{"pattern":"fn"}"#,
            Some("⏱ 7ms"),
            ["grep · ⏱ 7ms", "→ \"fn\""],
        ),
        (
            "an unmeasured http call",
            "http",
            r#"{"url":"https://x.dev"}"#,
            None,
            ["http", "→ GET https://x.dev"],
        ),
    ];

    // -- Exec & Check
    for (case, name, arguments, measure, expected) in cases {
        let rendered = call(name, arguments);
        let summary = rendered.call_text();
        let rows = texts(&rendered.call_rows(true, &summary, measure));
        assert_eq!(rows, expected, "case '{case}' must split over its body");
    }
    Ok(())
}

/// WHEN a tailored call carries no display body under its rail, THE `call_rows`
/// answer SHALL keep the same two rows, with the name alone on the first.
#[test]
fn test_tool_view_call_rows_splits_a_tailored_call_without_a_body() -> Result<()> {
    // -- Setup & Fixtures
    let read = call("read", r#"{"path":"a.rs"}"#);
    let plugin = call("k8s__list_pods", r#"{"namespace":"prod"}"#);

    // -- Exec
    let measured = texts(&read.call_rows(false, "a.rs", Some("⏱ 3ms")));
    let unmeasured = texts(&read.call_rows(false, "a.rs", None));
    let without_card = texts(&plugin.call_rows(false, &plugin.call_text(), Some("⏱ 12ms")));

    // -- Check
    assert_eq!(
        measured,
        ["read · ⏱ 3ms", "→ a.rs"],
        "a measured read splits into the name line and the payload line"
    );
    assert_eq!(
        unmeasured,
        ["read", "→ a.rs"],
        "an unmeasured read leaves no dangling separator behind"
    );
    assert_eq!(
        without_card,
        ["k8s__list_pods · ⏱ 12ms", r#"→ {"namespace":"prod"}"#],
        "a call with no card under it splits the same way"
    );
    Ok(())
}

/// WHEN a `nu` call names a command, THE `call_rows` answer SHALL be the one
/// line `nu · ⏱ {timing}` when the rail carries one, whatever the entry carries
/// under it, and the name line alone when the call has no timing to show.
#[test]
fn test_tool_view_call_rows_nu_command_rail_takes_the_bullet() -> Result<()> {
    // -- Setup & Fixtures
    let rendered = call("nu", r#"{"command":"ls"}"#);

    // -- Exec
    let settled = rendered.call_rows(false, "⏱ 5ms", None);
    let with_card = rendered.call_rows(true, "⏱ 5ms", None);
    let unmeasured = rendered.call_rows(false, "", None);
    let unmeasured_with_card = rendered.call_rows(true, "", None);

    // -- Check
    assert_eq!(
        texts(&settled),
        ["nu · ⏱ 5ms"],
        "the `nu` rail names its command on one line, the measure behind the bullet"
    );
    assert_eq!(
        texts(&with_card),
        ["nu · ⏱ 5ms"],
        "the `nu` rail keeps one line under its card too"
    );
    assert_eq!(
        texts(&unmeasured),
        ["nu"],
        "an unmeasured `nu` rail is the name line alone, with no separator"
    );
    assert_eq!(
        texts(&unmeasured_with_card),
        ["nu"],
        "an unmeasured `nu` rail under its card is the name line alone too"
    );
    let measure = settled
        .first()
        .and_then(|line| line.spans.last())
        .ok_or("the measure is a span")?;
    assert_eq!(
        measure.text, " · ⏱ 5ms",
        "the measure rides the `nu` rail as one `· `-separated segment"
    );
    assert_eq!(
        measure.hint,
        StyleHint::Muted,
        "the measure segment is muted"
    );
    Ok(())
}

/// WHEN a `nu` call names no command, THE `call_rows` answer SHALL render the
/// name and the arrowed arguments summary, with no bullet and no timer.
#[test]
fn test_tool_view_call_rows_nu_without_a_command_splits() -> Result<()> {
    // -- Setup & Fixtures
    let rendered = call("nu", r#"{"script":"ls"}"#);

    // -- Exec & Check
    for carries_content in [false, true] {
        let rows = rendered.call_rows(carries_content, &rendered.call_text(), None);
        assert_eq!(
            texts(&rows),
            ["nu", r#"→ {"script":"ls"}"#],
            "a command-less `nu` splits, carrying no bullet and no timer"
        );
    }
    Ok(())
}

/// WHEN a call carries a card under an identity rail, THE `call_rows` answer
/// SHALL be the one row `name · ⏱ {measure}`, and the name alone when unmeasured.
#[test]
fn test_tool_view_call_rows_identity_rail_carries_the_bullet() -> Result<()> {
    // -- Setup & Fixtures
    let rendered = call("render_mermaid", r#"{"content":"graph TD"}"#);

    // -- Exec
    let measured = rendered.call_rows(true, "⏱ 40ms", Some("⏱ 40ms"));
    let unmeasured = rendered.call_rows(true, "⏱ 40ms", None);

    // -- Check
    assert_eq!(
        texts(&measured),
        ["render_mermaid · ⏱ 40ms"],
        "the identity rail carries the measure behind the bullet"
    );
    let measure = measured
        .first()
        .and_then(|line| line.spans.last())
        .ok_or("the measure is a span")?;
    assert_eq!(
        measure.text, " · ⏱ 40ms",
        "the measure rides the identity rail as one `· `-separated segment"
    );
    assert_eq!(
        measure.hint,
        StyleHint::Muted,
        "the measure segment is muted"
    );
    assert_eq!(
        texts(&unmeasured),
        ["render_mermaid"],
        "an unmeasured identity rail renders the name alone"
    );
    Ok(())
}

/// WHEN a call carries no name, THE `call_rows` answer SHALL stay the one arrowed
/// row the anonymous rail has always drawn, with no bullet and no split — the
/// timer stands directly behind the arrow.
#[test]
fn test_tool_view_call_rows_anonymous_row_carries_no_bullet() -> Result<()> {
    // -- Setup & Fixtures
    let anonymous = call("", r#"{"target":"coder"}"#);

    // -- Exec
    let measured = anonymous.call_rows(false, r#"{"target":"coder"}"#, Some("⏱ 40ms"));
    let unmeasured = anonymous.call_rows(false, r#"{"target":"coder"}"#, None);

    // -- Check
    assert_eq!(
        texts(&measured),
        [r#"→ ⏱ 40ms {"target":"coder"}"#],
        "an anonymous measured row keeps the timer directly after the arrow"
    );
    assert_eq!(
        texts(&unmeasured),
        [r#"→ {"target":"coder"}"#],
        "an anonymous unmeasured row keeps the arrowed summary alone"
    );
    Ok(())
}
