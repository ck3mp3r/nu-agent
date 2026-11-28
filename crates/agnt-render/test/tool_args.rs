//! Direct tests for the JSON fallback summary: normalization and truncation.
//!
//! The summary is the arrow-free text a call shows when no tailored summary
//! exists; the drawer's arrow is added on top of it by `call_line`.

use super::summarize_tool_arguments;

/// The fallback summary is the normalized arguments, with no arrow of its own.
#[test]
fn from_json_summary_normalizes_the_arguments() {
    // -- Setup & Fixtures
    let table = [
        ("{}", "{}"),
        ("{\"path\":\"a.rs\"}", "{\"path\":\"a.rs\"}"),
        ("", ""),
    ];

    // -- Exec & Check
    for (arguments, expected) in table {
        assert_eq!(
            summarize_tool_arguments(arguments),
            expected,
            "summary for {arguments:?}"
        );
    }
}

/// The summary normalizes whitespace: runs of whitespace collapse and a comma
/// takes exactly one trailing space.
#[test]
fn from_json_summary_normalizes_whitespace_and_commas() {
    // -- Setup & Fixtures
    let table = [
        ("{\n  \"a\":   1\n}", "{ \"a\": 1 }"),
        ("{\"a\":1,\"b\":2}", "{\"a\":1, \"b\":2}"),
        ("{\"a\":1,   \"b\":2}", "{\"a\":1, \"b\":2}"),
    ];

    // -- Exec & Check
    for (arguments, expected) in table {
        assert_eq!(
            summarize_tool_arguments(arguments),
            expected,
            "summary for {arguments:?}"
        );
    }
}

/// Over-long arguments truncate at 120 characters and gain an ellipsis; the
/// exact limit keeps every character and no ellipsis.
#[test]
fn from_json_summary_truncates_at_120_characters() {
    // -- Setup & Fixtures
    let at_limit = "x".repeat(120);
    let over_limit = "x".repeat(200);

    // -- Exec
    let at_limit_summary = summarize_tool_arguments(&at_limit);
    let over_limit_summary = summarize_tool_arguments(&over_limit);

    // -- Check
    assert_eq!(at_limit_summary, at_limit);
    assert_eq!(over_limit_summary, format!("{}…", "x".repeat(120)));
}
