//! The drawer's tool-name label: `name(key=value, …)` for the call's own
//! arguments.
//!
//! The rendering is the drawer's, derived from the call the record carries:
//! arguments sorted alphabetically, nulls skipped, long values cut at 60
//! characters with an ellipsis, and the plain name when there is nothing to
//! show.

use crate::tool_view::ToolView;
use crate::transcript::ir::{ContentKind, StyleHint};
use agnt_kernel::{ToolCall, ToolSource, ToolStatus};

// region:    --- Modules

#[path = "tool_view/call_line.rs"]
mod call_line;

#[path = "tool_view/call_rows.rs"]
mod call_rows;

#[path = "tool_view/edit.rs"]
mod edit;

// endregion: --- Modules

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A call whose arguments are the JSON `arguments` spells.
fn call(name: &str, arguments: &str) -> ToolCall {
    ToolCall::new(name, ToolSource::Unknown, arguments)
}

#[test]
fn test_tool_view_display_name_renders_args_table() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, &str, &str, &str)> = vec![
        ("no args", "skill", "{}", "skill"),
        (
            "single arg",
            "skill",
            r#"{"name":"nushell-shell"}"#,
            "skill(name=nushell-shell)",
        ),
        (
            "multiple args sorted alphabetically",
            "edit",
            r#"{"filePath":"src/foo.rs","oldString":"foo","newString":"bar"}"#,
            "edit(filePath=src/foo.rs, newString=bar, oldString=foo)",
        ),
        (
            "skips null values",
            "edit",
            r#"{"filePath":"test.rs","mode":null,"content":"hello"}"#,
            "edit(content=hello, filePath=test.rs)",
        ),
        (
            "all null args",
            "test",
            r#"{"arg1":null,"arg2":null}"#,
            "test",
        ),
        (
            "array as compact json",
            "list",
            r#"{"items":[1,2,3]}"#,
            "list(items=[1,2,3])",
        ),
        (
            "boolean values",
            "flag",
            r#"{"enabled":true,"verbose":false}"#,
            "flag(enabled=true, verbose=false)",
        ),
        (
            "number values",
            "config",
            r#"{"count":42,"ratio":2.72}"#,
            "config(count=42, ratio=2.72)",
        ),
    ];

    // -- Exec & Check
    for (name, tool_name, arguments, expected) in cases {
        assert_eq!(
            call(tool_name, arguments).display_name(),
            expected,
            "case '{name}' must render the expected display name"
        );
    }
    Ok(())
}

#[test]
fn test_tool_view_display_name_non_object_args_returns_tool_name_only() -> Result<()> {
    // -- Setup & Fixtures
    let arguments = ["string", "123", "true", "null", "[]", "not json"];

    // -- Exec & Check
    for arguments in arguments {
        assert_eq!(
            call("test", arguments).display_name(),
            "test",
            "non-object arguments '{arguments}' must render the bare name"
        );
    }
    Ok(())
}

#[test]
fn test_tool_view_display_name_truncates_long_values() -> Result<()> {
    // -- Setup & Fixtures
    let long_value = "a".repeat(70);
    let long_object = r#"{"key1":"value1","key2":"value2","key3":"value3","key4":"value4","key5":"value5","key6":"value6"}"#;
    let long_array = format!(
        r#"{{"values":[{}]}}"#,
        (0..100)
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );

    // -- Exec & Check
    let truncated_string =
        call("read", &format!(r#"{{"filePath":"{long_value}"}}"#)).display_name();
    assert_eq!(
        truncated_string,
        format!("read(filePath={}…)", "a".repeat(60)),
        "a long string must be cut at 60 characters"
    );

    let truncated_object = call("tool", &format!(r#"{{"data":{long_object}}}"#)).display_name();
    assert!(
        truncated_object.starts_with("tool(data=") && truncated_object.ends_with("…)"),
        "a long object must be cut with an ellipsis: {truncated_object}"
    );

    let truncated_array = call("batch", &long_array).display_name();
    assert!(
        truncated_array.starts_with("batch(values=") && truncated_array.ends_with("…)"),
        "a long array must be cut with an ellipsis: {truncated_array}"
    );
    Ok(())
}

#[test]
fn test_tool_view_display_name_shows_nested_object_as_compact_json() -> Result<()> {
    // -- Setup & Fixtures
    let rendered = call(
        "complex",
        r#"{"config":{"key":"value","nested":{"deep":true}}}"#,
    )
    .display_name();

    // -- Check
    assert!(
        rendered.starts_with("complex(config=") && rendered.contains(r#"{"key":"value""#),
        "a nested object must render as compact JSON: {rendered}"
    );
    Ok(())
}

#[test]
fn test_tool_view_identity_rail_replaces_the_generic_summary_only() -> Result<()> {
    // -- Setup & Fixtures: every kind a rail can print for, with and without
    // content under it.
    let cases = [
        (
            "a plugin tool carrying its card",
            "write_diagram",
            true,
            Some("write_diagram"),
        ),
        (
            "an MCP tool carrying its card",
            "mcp__docs__search",
            true,
            Some("mcp__docs__search"),
        ),
        (
            "a plugin tool with no content",
            "write_diagram",
            false,
            None,
        ),
        ("edit keeps its path line", "edit", true, None),
        ("nu keeps its command line", "nu", true, None),
        ("read keeps its window line", "read", true, None),
    ];

    // -- Exec & Check
    for (case, name, carries_content, expected) in cases {
        let rail = call(name, r#"{"path":"a.rs","command":"ls"}"#).identity_rail(carries_content);
        assert_eq!(
            rail.as_deref(),
            expected,
            "{case}: the rail decision must follow the kind and the content"
        );
    }
    Ok(())
}

#[test]
fn test_tool_view_call_text_derives_every_tools_summary() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        ("read on a path", "read", r#"{"path":"a.rs"}"#, "a.rs"),
        (
            "read on a window",
            "read",
            r#"{"path":"a.rs","offset":10,"limit":5}"#,
            "a.rs:10-14",
        ),
        (
            "read on an offset alone",
            "read",
            r#"{"path":"a.rs","offset":7}"#,
            "a.rs:7",
        ),
        (
            "read with a zero limit",
            "read",
            r#"{"path":"a.rs","offset":7,"limit":0}"#,
            "a.rs:7",
        ),
        ("edit", "edit", r#"{"path":"a.rs"}"#, "a.rs (diff)"),
        ("glob at the root", "glob", r#"{"pattern":"*.rs"}"#, "*.rs"),
        (
            "glob in a directory",
            "glob",
            r#"{"pattern":"*.rs","path":"src"}"#,
            "src/*.rs",
        ),
        (
            "grep with no location",
            "grep",
            r#"{"pattern":"foo"}"#,
            r#""foo""#,
        ),
        (
            "grep with a path",
            "grep",
            r#"{"pattern":"foo","path":"src"}"#,
            r#""foo" src"#,
        ),
        (
            "grep with a glob",
            "grep",
            r#"{"pattern":"foo","glob":"*.rs"}"#,
            r#""foo" *.rs"#,
        ),
        (
            "http defaults to GET",
            "http",
            r#"{"url":"https://x.dev"}"#,
            "GET https://x.dev",
        ),
        (
            "http with a method",
            "http",
            r#"{"url":"https://x.dev","method":"POST"}"#,
            "POST https://x.dev",
        ),
        (
            "nu naming a command has no call text of its own",
            "nu",
            r#"{"command":"ls"}"#,
            "",
        ),
        (
            "nu with a named timeout has no call text either",
            "nu",
            r#"{"command":"ls","timeout_seconds":5}"#,
            "",
        ),
        (
            "an unknown name falls back to the JSON summary",
            "k8s__list_pods",
            r#"{"namespace":"prod"}"#,
            r#"{"namespace":"prod"}"#,
        ),
        ("unparseable arguments fall back", "read", "a.rs", "a.rs"),
    ];

    // -- Exec & Check
    for (case, name, arguments, expected) in cases {
        assert_eq!(
            call(name, arguments).call_text(),
            expected,
            "case '{case}' must derive its own text"
        );
    }
    Ok(())
}

#[test]
fn test_tool_view_call_line_draws_each_tools_own_prefix() -> Result<()> {
    // -- Setup & Fixtures: (case, name, arguments, expected line).
    //
    // The arrow is the drawer's decision per tool, not a uniform prefix: a
    // `nu` call naming a command takes none and answers no text of its own,
    // because the command itself renders in the preview block and the rail's
    // timing comes from the producer's measure alone.
    let cases = [
        ("read", "read", r#"{"path":"a.rs"}"#, "→ a.rs"),
        (
            "read on a window",
            "read",
            r#"{"path":"a.rs","offset":1,"limit":9}"#,
            "→ a.rs:1-9",
        ),
        ("edit", "edit", r#"{"path":"a.rs"}"#, "→ a.rs (diff)"),
        ("glob", "glob", r#"{"pattern":"*.rs"}"#, "→ *.rs"),
        ("grep", "grep", r#"{"pattern":"fn"}"#, "→ \"fn\""),
        (
            "http",
            "http",
            r#"{"url":"https://x.dev"}"#,
            "→ GET https://x.dev",
        ),
        (
            "nu naming a command takes no arrow and no text",
            "nu",
            r#"{"command":"ls"}"#,
            "",
        ),
        (
            "nu with a named timeout takes no arrow and no text either",
            "nu",
            r#"{"command":"ls","timeout_seconds":5}"#,
            "",
        ),
        (
            "nu with no command has no clock and takes the arrow",
            "nu",
            r#"{"timeout_seconds":5}"#,
            r#"→ {"timeout_seconds":5}"#,
        ),
        (
            "an unknown name takes the arrow",
            "k8s__list_pods",
            r#"{"namespace":"prod"}"#,
            r#"→ {"namespace":"prod"}"#,
        ),
        ("empty arguments take the arrow", "read", "{}", "→ {}"),
        (
            "unparseable arguments take the arrow",
            "read",
            "not json",
            "→ not json",
        ),
    ];

    // -- Exec & Check
    for (case, name, arguments, expected) in cases {
        let rendered = call(name, arguments);
        let text = rendered.call_text();
        assert!(
            !text.starts_with('→'),
            "case '{case}' must carry no arrow of its own: {text}"
        );
        assert_eq!(rendered.call_line(), expected, "case '{case}'");
    }
    Ok(())
}

// region:    --- Plugin preview and result

/// WHEN a plugin tool's gate record carries preview content, THE `preview_body`
/// SHALL answer one verbatim section carrying exactly that text.
#[test]
fn test_tool_view_plugin_preview_body_carries_the_rendering() -> Result<()> {
    // -- Setup & Fixtures
    let rendered = "graph TD\nnodes: a, b\nedges:\n  a --> b";
    let drawn = call(
        "write_diagram",
        r#"{"content":"graph TD; a-->b","path":"diagram.md"}"#,
    );

    // -- Exec
    let display = drawn
        .preview_body(Some(rendered))
        .ok_or("a plugin preview must draw a card")?;

    // -- Check
    assert_eq!(display.sections.len(), 1, "the card is one section");
    let section = &display.sections[0];
    assert_eq!(
        section.kind,
        ContentKind::Verbatim,
        "a plugin's own rendering is verbatim, not code and not prose"
    );
    assert_eq!(
        section.content, rendered,
        "the card must carry the producer's text unchanged"
    );
    assert!(section.stats.is_none(), "a plugin card reports no stats");
    Ok(())
}

/// WHEN the tool carries no preview content, THE `preview_body` SHALL answer no
/// card: an MCP or closure tool keeps today's call rail.
#[test]
fn test_tool_view_plugin_preview_body_absent_answers_no_card() -> Result<()> {
    // -- Exec
    let drawn = call("k8s__list_pods", r#"{"namespace":"prod"}"#).preview_body(None);

    // -- Check
    assert!(
        drawn.is_none(),
        "a call with no preview content must draw no card"
    );
    Ok(())
}

/// WHEN a plugin tool's result text is JSON carrying a string `display`, THE
/// `result_body` SHALL answer one verbatim section carrying that field.
#[test]
fn test_tool_view_plugin_result_body_carries_the_display_field() -> Result<()> {
    // -- Setup & Fixtures
    let content = r#"{"result":"wrote diagram.md","display":"graph TD\n  a --> b"}"#;

    // -- Exec
    let display = call("write_diagram", r#"{"path":"diagram.md"}"#)
        .result_body(Some(content), ToolStatus::Success)
        .ok_or("a result carrying a display must draw a body")?;

    // -- Check
    let [section] = display.sections.as_slice() else {
        return Err(format!("the body is one section: {display:?}").into());
    };
    assert_eq!(section.kind, ContentKind::Verbatim);
    assert_eq!(
        section.content, "graph TD\n  a --> b",
        "the body must carry the `display` field, not the whole result"
    );
    Ok(())
}

/// WHEN the result text is not a JSON object, or carries no string `display`,
/// THE `result_body` SHALL answer no body: `display`'s presence is the whole
/// visual-versus-silent signal.
#[test]
fn test_tool_view_plugin_result_body_silent_shapes_answer_no_body() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        ("no display field", r#"{"result":"ok"}"#),
        ("null display", r#"{"result":"ok","display":null}"#),
        ("non-string display", r#"{"result":"ok","display":42}"#),
        ("json array", "[1,2,3]"),
        ("json string", r#""just text""#),
        ("plain text", "diagram written"),
    ];

    // -- Exec & Check
    for (case, content) in cases {
        let drawn = call("write_diagram", r#"{"path":"diagram.md"}"#)
            .result_body(Some(content), ToolStatus::Success);
        assert!(drawn.is_none(), "case '{case}' must draw no body");
    }
    Ok(())
}

/// THE verbatim section SHALL project one unhighlighted row per source line, so
/// the plugin's own columns survive and nothing is recoloured or reflowed.
#[test]
fn test_tool_view_verbatim_projects_one_unhighlighted_row_per_line() -> Result<()> {
    // -- Setup & Fixtures
    let display = call("write_diagram", "{}")
        .preview_body(Some("graph TD\n  a --> b\n  b --> c"))
        .ok_or("a plugin preview must draw a card")?;

    // -- Exec
    let lines = display.project_lines();

    // -- Check
    let rows: Vec<String> = lines
        .iter()
        .map(|line| line.spans.iter().map(|span| span.text.as_str()).collect())
        .collect();
    assert_eq!(
        rows,
        vec!["graph TD", "  a --> b", "  b --> c"],
        "one row per source line, with the producer's own spacing"
    );
    assert!(
        lines
            .iter()
            .flat_map(|line| &line.spans)
            .all(|span| span.hint == StyleHint::Normal),
        "verbatim content carries no syntax highlight"
    );
    assert!(
        lines.iter().all(|line| line.diff_tint.is_none()),
        "verbatim content carries no diff tint"
    );
    Ok(())
}

// endregion: --- Plugin preview and result
