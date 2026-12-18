//! The view's reading of the arguments: the generic JSON summary, its field
//! reads, and the `nu` command the arguments name.
//!
//! The summary is the arrow-free text a call shows when no tailored line exists;
//! the drawer's arrow is added on top of it by `call_line`.

use super::*;

use agnt_kernel::ToolSource;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A call whose raw arguments are `arguments`: the reads below look at the
/// arguments alone.
fn call(arguments: &str) -> ToolCall {
    ToolCall::new("read", ToolSource::Unknown, arguments)
}

/// The fallback summary is the normalized arguments, with no arrow of its own.
#[test]
fn arguments_summary_normalizes_the_arguments() {
    // -- Setup & Fixtures
    let table = [
        ("{}", "{}"),
        (r#"{"path":"a.rs"}"#, r#"{"path":"a.rs"}"#),
        ("", ""),
    ];

    // -- Exec & Check
    for (arguments, expected) in table {
        assert_eq!(
            call(arguments).arguments_summary(),
            expected,
            "summary for {arguments:?}"
        );
    }
}

/// The summary normalizes whitespace: runs of whitespace collapse and a comma
/// takes exactly one trailing space.
#[test]
fn arguments_summary_normalizes_whitespace_and_commas() {
    // -- Setup & Fixtures
    let table = [
        ("{\n  \"a\":   1\n}", "{ \"a\": 1 }"),
        (r#"{"a":1,"b":2}"#, r#"{"a":1, "b":2}"#),
        (r#"{"a":1,   "b":2}"#, r#"{"a":1, "b":2}"#),
    ];

    // -- Exec & Check
    for (arguments, expected) in table {
        assert_eq!(
            call(arguments).arguments_summary(),
            expected,
            "summary for {arguments:?}"
        );
    }
}

/// Over-long arguments truncate at 120 characters and gain an ellipsis; the
/// exact limit keeps every character and no ellipsis.
#[test]
fn arguments_summary_truncates_at_120_characters() {
    // -- Setup & Fixtures
    let at_limit = "x".repeat(120);
    let over_limit = "x".repeat(200);

    // -- Exec
    let at_limit_summary = call(&at_limit).arguments_summary();
    let over_limit_summary = call(&over_limit).arguments_summary();

    // -- Check
    assert_eq!(at_limit_summary, at_limit);
    assert_eq!(over_limit_summary, format!("{}…", "x".repeat(120)));
}

/// The `nu` command reads only from a non-empty string `command`, with CRLF
/// normalized to LF.
#[test]
fn nu_command_table() {
    // -- Setup & Fixtures
    let cases: &[(&str, Option<&str>)] = &[
        (
            r#"{"command":"ls | select name type size"}"#,
            Some("ls | select name type size"),
        ),
        (r#"{"command":"ls\r\n| get name"}"#, Some("ls\n| get name")),
        (r#"{"path":"a.rs"}"#, None),
        (r#"{"command":42}"#, None),
        ("not-json", None),
        (r#"{"command":""}"#, None),
    ];

    // -- Exec & Check
    for (args, expected) in cases {
        assert_eq!(call(args).nu_command().as_deref(), *expected, "args={args}");
    }
}

/// A field reads as text or as a number, and answers `None` when the value is
/// another shape.
#[test]
fn argument_field_table() -> Result<()> {
    // -- Setup & Fixtures
    let all = call(r#"{"path":"a.rs","limit":10,"paths":["a.rs","b.rs","c.rs"]}"#);

    // -- Exec & Check
    assert_eq!(all.argument_text("path").as_deref(), Some("a.rs"));
    assert_eq!(call(r#"{"path":42}"#).argument_text("path"), None);
    assert_eq!(all.argument_number("limit"), Some(10));
    assert_eq!(call(r#"{"limit":"ten"}"#).argument_number("limit"), None);
    Ok(())
}
