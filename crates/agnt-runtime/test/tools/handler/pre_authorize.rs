use serde_json::json;

use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn test_pre_authorize_fs_tool_nu_preview_is_the_command() -> Result<()> {
    // -- Setup & Fixtures: a nu call whose command is in the arguments. The
    // producer computes the card from it at gate time, so the surface never
    // reads the call's arguments for the command. A nu call without a
    // non-empty command has no card at all.
    let cases: Vec<(&str, serde_json::Value, Option<&str>)> = vec![
        (
            "string command",
            json!({"command": "ls | where size > 1mb"}),
            Some("ls | where size > 1mb"),
        ),
        ("missing command", json!({}), None),
        ("non-string command", json!({"command": 42}), None),
        ("empty command", json!({"command": ""}), None),
    ];

    // -- Exec & Check
    for (name, arguments, expected) in cases {
        let args = arguments
            .as_object()
            .ok_or("case arguments must be an object")?;
        let output =
            pre_authorize_fs_tool(Some(BuiltinKind::Nu), args, std::path::Path::new("/tmp"));

        let Some(expected) = expected else {
            assert!(
                output.is_none(),
                "case '{name}': a nu call without a non-empty command has no card"
            );
            continue;
        };
        let output = output.ok_or("a nu call with a command must carry a card")?;
        assert_eq!(
            output.preview.as_deref(),
            Some(expected),
            "case '{name}': the producer computes the command as the card"
        );
        assert_eq!(
            output.ask_context.preview.as_deref(),
            Some(expected),
            "case '{name}': the ask context carries the same command"
        );
        assert!(
            output.ask_context.shows_preview,
            "case '{name}': a card with content is a card"
        );
    }
    Ok(())
}

#[test]
fn test_pre_authorize_fs_tool_edit_path_unchanged_missing_command() -> Result<()> {
    // The edit path returns None when the arguments do not form a valid
    // apply plan. These arguments fail validation (no operation), so the
    // unchanged None path runs without touching disk.
    // -- Setup & Fixtures
    let arguments = json!({"path": "nonexistent-file.txt"});
    let args = arguments
        .as_object()
        .ok_or("edit arguments must be an object")?;

    // -- Exec
    let output = pre_authorize_fs_tool(Some(BuiltinKind::Edit), args, std::path::Path::new("/tmp"));

    // -- Check
    assert!(
        output.is_none(),
        "edit path behavior must stay unchanged (no card for a non-applicable edit)"
    );
    Ok(())
}

#[test]
fn test_pre_authorize_from_call_arguments_unparseable_answers_none() -> Result<()> {
    // -- Setup & Fixtures: every way the entry's two parses can fail — the raw
    // arguments are not a JSON object, and the name is not a builtin.
    let cwd = std::path::Path::new("/tmp");
    let cases = [
        ("malformed json", "edit", r#"{"path": "t.rs""#),
        ("json array", "edit", r#"["t.rs"]"#),
        ("json null", "edit", "null"),
        ("non-builtin name", "mcp__list_prs", r#"{"path":"t.rs"}"#),
        ("empty name", "", r#"{"path":"t.rs"}"#),
    ];

    // -- Exec & Check
    for (name, tool_name, arguments) in cases {
        assert!(
            pre_authorize_from_call_arguments(tool_name, arguments, cwd).is_none(),
            "case '{name}': no card is derivable"
        );
    }
    Ok(())
}

#[test]
fn test_pre_authorize_from_call_arguments_nu_command() -> Result<()> {
    // -- Setup & Fixtures
    let cwd = std::path::Path::new("/tmp");

    // -- Exec
    let output = pre_authorize_from_call_arguments("nu", r#"{"command":"ls | sort"}"#, cwd);

    // -- Check: the card is the command the raw arguments name, and the ask
    // context mirrors it.
    let output = output.ok_or("a nu call with a non-empty command has a card")?;
    assert_eq!(output.preview.as_deref(), Some("ls | sort"));
    assert_eq!(output.ask_context.preview.as_deref(), Some("ls | sort"));
    assert!(output.ask_context.shows_preview);

    // -- Check: a command-less call has no card, as the parsed entry answers.
    for arguments in [r#"{}"#, r#"{"command":""}"#, r#"{"command":42}"#] {
        assert!(
            pre_authorize_from_call_arguments("nu", arguments, cwd).is_none(),
            "no non-empty command, no card: {arguments}"
        );
    }
    Ok(())
}

#[test]
fn test_pre_authorize_from_call_arguments_edit_plan_resolves_against_cwd() -> Result<()> {
    // -- Setup & Fixtures: a relative path, so only the cwd can resolve it.
    let tmp = tempfile::tempdir()?;
    let arguments = r#"{"path":"new.txt","operation":{"type":"create","content":"hello\n"}}"#;

    // -- Exec
    let output = pre_authorize_from_call_arguments("edit", arguments, tmp.path());

    // -- Check: the diff plans the create, and planning writes nothing.
    let preview = output
        .ok_or("an edit apply plan has a card")?
        .preview
        .ok_or("an edit apply plan carries its diff")?;
    assert!(
        preview.contains("+hello"),
        "the diff plans the create: {preview:?}"
    );
    assert!(
        !tmp.path().join("new.txt").exists(),
        "planning writes nothing"
    );
    Ok(())
}

#[test]
fn test_pre_authorize_from_call_arguments_other_kinds_have_no_card() -> Result<()> {
    // -- Setup & Fixtures
    let cwd = std::path::Path::new("/tmp");
    let cases = [
        ("read", "read", r#"{"path":"t.rs"}"#),
        ("glob", "glob", r#"{"pattern":"*.rs"}"#),
        ("grep", "grep", r#"{"pattern":"fn main"}"#),
        ("edit with no operation", "edit", r#"{"path":"t.rs"}"#),
        (
            "edit in preview mode",
            "edit",
            r#"{"path":"t.rs","mode":"preview","operation":{"type":"create","content":"x"}}"#,
        ),
    ];

    // -- Exec & Check
    for (name, tool_name, arguments) in cases {
        assert!(
            pre_authorize_from_call_arguments(tool_name, arguments, cwd).is_none(),
            "case '{name}': no card"
        );
    }
    Ok(())
}

#[test]
fn test_pre_authorize_fs_tool_edit_preview_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        seed: Option<&'static str>,
        build_args: fn(&std::path::Path) -> serde_json::Value,
        expected_diff: Option<(&'static str, &'static str)>,
    }

    let cases = vec![
        Case {
            name: "create apply produces a diff preview",
            seed: None,
            build_args: |target| {
                json!({
                    "path": target.to_string_lossy(),
                    "operation": {"type": "create", "content": "hello\n"}
                })
            },
            expected_diff: Some(("+hello", "+hello")),
        },
        Case {
            name: "search_replace without expected_version produces a diff preview",
            seed: Some("hello\nworld\n"),
            build_args: |target| {
                json!({
                    "path": target.to_string_lossy(),
                    "mode": "apply",
                    "operation": {
                        "type": "search_replace",
                        "search": "world",
                        "replacement": "there"
                    }
                })
            },
            expected_diff: Some(("-world", "+there")),
        },
        Case {
            name: "stale expected_version produces no preview",
            seed: Some("hello\nworld\n"),
            build_args: |target| {
                json!({
                    "path": target.to_string_lossy(),
                    "mode": "apply",
                    "expected_version": "deadbeef",
                    "operation": {
                        "type": "search_replace",
                        "search": "world",
                        "replacement": "there"
                    }
                })
            },
            expected_diff: None,
        },
        Case {
            name: "noop produces no preview",
            seed: Some("hello\nworld\n"),
            build_args: |target| {
                json!({
                    "path": target.to_string_lossy(),
                    "mode": "apply",
                    "operation": {
                        "type": "search_replace",
                        "search": "world",
                        "replacement": "world"
                    }
                })
            },
            expected_diff: None,
        },
    ];

    // -- Exec & Check
    for case in cases {
        let tmp = tempfile::tempdir()?;
        let target = tmp.path().join("target.txt");
        if let Some(seed) = case.seed {
            std::fs::write(&target, seed)?;
        }
        let arguments = (case.build_args)(&target);
        let args = arguments
            .as_object()
            .ok_or("case arguments must be an object")?;

        let output = pre_authorize_fs_tool(Some(BuiltinKind::Edit), args, tmp.path());

        match case.expected_diff {
            Some((removed, added)) => {
                let output = output.ok_or("a valid edit plan must produce a card")?;
                let preview = output
                    .preview
                    .ok_or("a valid edit plan must produce the proposed diff")?;
                assert!(
                    preview.contains(removed) && preview.contains(added),
                    "case '{}': diff must contain {removed} and {added}, got: {preview:?}",
                    case.name
                );
                let ask_preview = output
                    .ask_context
                    .preview
                    .ok_or("edit apply must populate ask_context.preview")?;
                assert_eq!(
                    ask_preview, preview,
                    "case '{}': the ask context mirrors the preview",
                    case.name
                );
            }
            None => {
                assert!(
                    output.is_none(),
                    "case '{}': no diff to approve; pre-authorize must produce no card",
                    case.name
                );
            }
        }
    }
    Ok(())
}
