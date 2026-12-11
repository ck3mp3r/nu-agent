use super::builtins::{
    BUILTIN_MAKER_CONTENT, BUILTIN_PERSONAS, BUILTIN_PLANNER_CONTENT, is_builtin_persona,
};
use crate::protocol::persona::{
    FrontMatterParser, ParsedPersona, PulldownCmarkFrontMatterParser, interpret_front_matter,
};
use crate::tools::authz::{PermissionAction, PermissionsConfig};
use serde_json::Map as JsonMap;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn builtin_persona_registry_entries() {
    // Builtin contents are non-empty.
    assert!(
        !BUILTIN_PLANNER_CONTENT.is_empty(),
        "planner content must not be empty"
    );
    assert!(
        !BUILTIN_MAKER_CONTENT.is_empty(),
        "maker content must not be empty"
    );

    // Known builtin names are recognized; unknown names are not.
    assert!(is_builtin_persona("planner"));
    assert!(is_builtin_persona("maker"));
    assert!(!is_builtin_persona("custom"));
}

#[test]
fn builtin_personas_parse_with_name_description_icon() -> Result<()> {
    let parser = PulldownCmarkFrontMatterParser;

    // Planner front matter carries a name and a description.
    let planner_raw = parser
        .parse(BUILTIN_PLANNER_CONTENT)
        .map_err(|e| format!("planner content should parse: {e:?}"))?;
    let planner_parsed =
        interpret_front_matter(planner_raw.front_matter.as_ref(), planner_raw.body)
            .map_err(|e| format!("planner front matter should be interpretable: {e:?}"))?;
    assert!(
        planner_parsed.name.is_some(),
        "planner front matter must contain a name"
    );
    assert!(
        planner_parsed.description.is_some(),
        "planner front matter must contain a description"
    );

    // Maker front matter carries a name and a description.
    let maker_raw = parser
        .parse(BUILTIN_MAKER_CONTENT)
        .map_err(|e| format!("maker content should parse: {e:?}"))?;
    let maker_parsed = interpret_front_matter(maker_raw.front_matter.as_ref(), maker_raw.body)
        .map_err(|e| format!("maker front matter should be interpretable: {e:?}"))?;
    assert!(
        maker_parsed.name.is_some(),
        "maker front matter must contain a name"
    );
    assert!(
        maker_parsed.description.is_some(),
        "maker front matter must contain a description"
    );

    // Every builtin persona has an icon.
    for builtin in BUILTIN_PERSONAS {
        let raw = parser
            .parse(builtin.content)
            .map_err(|e| format!("builtin must parse: {e:?}"))?;
        let persona = interpret_front_matter(raw.front_matter.as_ref(), raw.body)
            .map_err(|e| format!("builtin front matter must be valid: {e:?}"))?;
        assert!(
            persona.icon.is_some(),
            "builtin '{}' must have an icon",
            builtin.name
        );
    }
    Ok(())
}

#[test]
fn builtin_persona_planner_permissions_block() -> Result<()> {
    // -- Setup & Fixtures
    let expected: &[(&str, &str)] = &[
        ("*", "ask"),
        ("read", "allow"),
        ("glob", "allow"),
        ("grep", "allow"),
        ("ast", "allow"),
        ("skill", "allow"),
        ("http", "allow"),
    ];

    // -- Exec
    let parsed = parse_persona(BUILTIN_PLANNER_CONTENT)?;
    let entries = permissions_entries(&parsed)?;

    // -- Check
    assert_eq!(
        entries,
        sorted_entries(expected),
        "planner permissions block"
    );
    Ok(())
}

#[test]
fn builtin_persona_maker_permissions_block() -> Result<()> {
    // -- Setup & Fixtures
    let expected: &[(&str, &str)] = &[
        ("*", "ask"),
        ("read", "allow"),
        ("glob", "allow"),
        ("grep", "allow"),
        ("ast", "allow"),
        ("skill", "allow"),
        ("http", "allow"),
        ("edit", "allow"),
        ("nu", "allow"),
    ];

    // -- Exec
    let parsed = parse_persona(BUILTIN_MAKER_CONTENT)?;
    let entries = permissions_entries(&parsed)?;

    // -- Check
    assert_eq!(entries, sorted_entries(expected), "maker permissions block");
    Ok(())
}

#[test]
fn builtin_persona_permissions_overlays_resolve() -> Result<()> {
    // -- Setup & Fixtures
    let read_only_tools = ["read", "glob", "grep", "ast", "skill", "http"];
    type Case = (
        &'static str,
        &'static str,
        PermissionAction,
        PermissionAction,
    );
    let cases: &[Case] = &[
        (
            "planner",
            BUILTIN_PLANNER_CONTENT,
            PermissionAction::Ask,
            PermissionAction::Ask,
        ),
        (
            "maker",
            BUILTIN_MAKER_CONTENT,
            PermissionAction::Allow,
            PermissionAction::Allow,
        ),
    ];

    // -- Exec & Check
    for &(name, content, expected_edit, expected_nu) in cases {
        let parsed = parse_persona(content)?;
        let overlay = parsed
            .permissions_overlay()
            .map_err(|e| format!("{name} permissions must parse into an overlay: {e}"))?
            .ok_or_else(|| format!("{name} must declare a permissions overlay"))?;
        let config = PermissionsConfig::safe_defaults(false).with_overlay(&overlay);

        for tool in read_only_tools {
            assert_eq!(
                config.evaluate(tool, &JsonMap::new()).action,
                PermissionAction::Allow,
                "{name}: '{tool}' must be allowed"
            );
        }
        assert_eq!(
            config.evaluate("edit", &JsonMap::new()).action,
            expected_edit,
            "{name}: 'edit' action"
        );
        assert_eq!(
            config.evaluate("nu", &JsonMap::new()).action,
            expected_nu,
            "{name}: 'nu' action"
        );
        assert_eq!(
            config.evaluate("unlisted_tool", &JsonMap::new()).action,
            PermissionAction::Ask,
            "{name}: unlisted tools must fall back to ask"
        );
    }
    Ok(())
}

#[test]
fn persona_without_permissions_front_matter_has_no_overlay() -> Result<()> {
    // -- Setup & Fixtures
    let content = "---\nname: custom\ndescription: \"Custom persona\"\n---\n\nYou are custom.\n";

    // -- Exec
    let parsed = parse_persona(content)?;
    let overlay = parsed
        .permissions_overlay()
        .map_err(|e| format!("missing permissions must not fail to parse: {e}"))?;

    // -- Check
    assert!(
        parsed.permissions.is_none(),
        "front matter without a permissions key must parse to no permissions"
    );
    assert!(
        overlay.is_none(),
        "front matter without a permissions key must yield no overlay"
    );
    Ok(())
}

// -- Test Support

fn parse_persona(content: &str) -> Result<ParsedPersona> {
    let raw = PulldownCmarkFrontMatterParser
        .parse(content)
        .map_err(|e| format!("persona content should parse: {e:?}"))?;
    Ok(interpret_front_matter(raw.front_matter.as_ref(), raw.body)
        .map_err(|e| format!("persona front matter should be interpretable: {e:?}"))?)
}

fn permissions_entries(parsed: &ParsedPersona) -> Result<Vec<(String, String)>> {
    let mapping = parsed
        .permissions
        .as_ref()
        .ok_or("persona front matter must declare permissions")?;
    let mut entries = mapping
        .iter()
        .map(|(key, value)| {
            let action = value
                .as_str()
                .ok_or_else(|| format!("permission '{}' must be a string action", key.as_str()))?;
            Ok((key.as_str().to_string(), action.to_string()))
        })
        .collect::<Result<Vec<_>>>()?;
    entries.sort();
    Ok(entries)
}

fn sorted_entries(entries: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut sorted = entries
        .iter()
        .map(|(key, action)| ((*key).to_string(), (*action).to_string()))
        .collect::<Vec<_>>();
    sorted.sort();
    sorted
}
