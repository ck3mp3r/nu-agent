//! Tests for the conversation builder helpers and `AgentRuntimeBuilder`.
//!
//! The suite is split into topical sub-files. Shared imports live here; each
//! sub-file pulls them in with `use super::*;`.

// region:    --- Modules

#[path = "builder/runtime_builder.rs"]
mod runtime_builder;

// endregion: --- Modules

use super::builtin_tool_definitions;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ── builtin_tool_definitions ─────────────────────────────────────────────────

#[test]
fn builtin_tool_registration_contains_exact_unprefixed_names() -> Result<()> {
    let names = builtin_tool_definitions()?
        .into_iter()
        .map(|tool| tool.name)
        .collect::<Vec<_>>();

    assert_eq!(
        names,
        vec!["read", "edit", "skill", "http", "grep", "glob", "nu", "ast"]
    );
    Ok(())
}

#[test]
fn builtin_ast_definition_exposes_one_tool_with_six_modes() -> Result<()> {
    // -- Setup & Fixtures
    let defs = builtin_tool_definitions()?;

    // -- Exec
    let ast = defs
        .iter()
        .find(|tool| tool.name == "ast")
        .ok_or("should have ast tool definition")?;

    // -- Check
    let modes = ast.parameters["properties"]["mode"]["enum"]
        .as_array()
        .ok_or("should have mode enum")?
        .iter()
        .filter_map(|value| value.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        modes,
        vec!["query", "nodes", "refs", "tree", "outline", "definitions"]
    );

    let required = ast.parameters["required"]
        .as_array()
        .ok_or("should have required array")?
        .iter()
        .filter_map(|value| value.as_str())
        .collect::<Vec<_>>();
    assert_eq!(required, vec!["mode", "path", "language"]);
    Ok(())
}

#[test]
fn builtin_tool_registration_explicitly_rejects_prefixed_names() -> Result<()> {
    let names = builtin_tool_definitions()?
        .into_iter()
        .map(|tool| tool.name)
        .collect::<Vec<_>>();

    assert!(!names.iter().any(|name| name.starts_with("fs__")));
    assert!(!names.iter().any(|name| name.starts_with("tool__")));
    Ok(())
}

#[test]
fn builtin_read_definition_scopes_version_to_the_returned_window() -> Result<()> {
    // -- Setup & Fixtures
    let read = builtin_tool_definitions()?
        .into_iter()
        .find(|tool| tool.name == "read")
        .ok_or("read tool definition")?;

    // -- Exec & Check
    assert!(
        read.description.contains("returned window"),
        "the version note must scope the token to the window the read returned, got: {}",
        read.description
    );
    assert!(
        read.description.contains("whole file"),
        "the version note must name the full-read case, got: {}",
        read.description
    );
    Ok(())
}

#[test]
fn builtin_edit_definition_scopes_expected_version_to_range() -> Result<()> {
    // -- Setup & Fixtures
    let edit = builtin_tool_definitions()?
        .into_iter()
        .find(|tool| tool.name == "edit")
        .ok_or("edit tool definition")?;

    // -- Exec & Check
    let types = edit.parameters["properties"]["operation"]["properties"]["type"]["enum"]
        .as_array()
        .ok_or("the operation type enum")?
        .iter()
        .filter_map(|value| value.as_str())
        .collect::<Vec<_>>();
    assert!(
        types.contains(&"range"),
        "the operation type enum must offer the range form, got: {types:?}"
    );

    let version = edit.parameters["properties"]["expected_version"]["description"]
        .as_str()
        .ok_or("the expected_version description")?;
    assert!(
        version.contains("Required for operation.type = 'range'"),
        "the expected_version note must scope the token to range, got: {version}"
    );
    assert!(
        version.contains("An error for search_replace"),
        "the expected_version note must state the search_replace rule, got: {version}"
    );
    Ok(())
}

#[test]
fn builtin_edit_definition_uses_mode_and_operation_contract_with_compat_fields() -> Result<()> {
    let edit = builtin_tool_definitions()?
        .into_iter()
        .find(|tool| tool.name == "edit")
        .ok_or("edit tool definition")?;

    let required = edit.parameters["required"]
        .as_array()
        .ok_or("required array")?
        .iter()
        .filter_map(|v| v.as_str())
        .collect::<Vec<_>>();
    assert_eq!(required, vec!["path", "operation"]);

    assert_eq!(edit.parameters["properties"]["mode"]["enum"][0], "preview");
    assert_eq!(edit.parameters["properties"]["mode"]["enum"][1], "apply");

    // Operation types include both search_replace and create
    let op_types = &edit.parameters["properties"]["operation"]["properties"]["type"]["enum"];
    assert_eq!(op_types[0], "search_replace");
    assert_eq!(op_types[1], "create");

    // Content field exists for create operations
    assert!(
        edit.parameters["properties"]["operation"]["properties"]["content"]["description"]
            .as_str()
            .unwrap_or_default()
            .contains("create")
    );
    Ok(())
}

#[test]
fn builtin_path_and_directory_parameters_mention_relative_paths() -> Result<()> {
    let tools = builtin_tool_definitions()?;

    for tool in &tools {
        let properties = tool.parameters["properties"]
            .as_object()
            .ok_or("properties object")?;

        for key in ["path", "directory"] {
            let Some(param) = properties.get(key) else {
                continue;
            };
            let description = param["description"]
                .as_str()
                .ok_or("parameter description")?;
            assert!(
                description.contains("relative to the working directory"),
                "{}.{key} description must mention relative paths, got: {description}",
                tool.name
            );
        }
    }

    Ok(())
}

// ── AgentRuntimeBuilder::build ───────────────────────────────────────────────
//
// The builder tests live in `builder/runtime_builder.rs`; the module is
// declared at the top of this file.
