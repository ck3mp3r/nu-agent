//! The declared tool preview: a tool that declares the command which renders its
//! pre-gate card, and every shape the host cannot call.
//!
//! The declaration source and the record builders are the ones `declaration.rs`
//! uses, so these cases read the same manifest the host reads.

use nu_protocol::{Value, record};

use crate::plugin::declaration::{DeclarationError, PluginDeclaration};

use super::declaration_test::{FixedSource, declaration, script};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The commands the script defines: the manifest, the tool's command, and the
/// command the tool's preview names.
const PREVIEW_COMMANDS: &[&str] = &["plugin_manifest", "diagram", "diagram_preview"];

/// The tool record the preview fixtures declare.
fn diagram_tool(preview: Option<Value>) -> Value {
    let parameters = Value::test_record(record! { "type" => Value::test_string("object") });
    let mut fields = record! {
        "name" => Value::test_string("diagram"),
        "description" => Value::test_string("Write a diagram."),
        "parameters" => parameters,
    };
    if let Some(preview) = preview {
        fields.push("preview", preview);
    }
    Value::test_record(fields)
}

/// A declaration record carrying one `diagram` tool that declares `preview`.
fn preview_declaration(preview: Option<Value>) -> Value {
    declaration(&[], Value::test_list(vec![diagram_tool(preview)]))
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a tool declares a `preview` and the script defines that command, THE
/// declaration parse SHALL carry the command name on the tool.
#[test]
fn test_plugin_declaration_declares_a_tool_preview() -> Result<()> {
    // -- Setup & Fixtures
    let source = FixedSource::new(
        preview_declaration(Some(Value::test_string("diagram_preview"))),
        PREVIEW_COMMANDS,
    );

    // -- Exec
    let declaration = PluginDeclaration::load(&source, &script())?;

    // -- Check
    let tool = declaration
        .manifest()
        .tools
        .first()
        .ok_or("the declaration must carry its one tool")?;
    assert_eq!(
        tool.preview.as_deref(),
        Some("diagram_preview"),
        "the declared preview command must survive the parse"
    );
    Ok(())
}

/// WHEN a tool declares no `preview`, THE declaration parse SHALL answer no
/// preview and the plugin SHALL load: a tool that draws no card is the ordinary
/// case.
#[test]
fn test_plugin_declaration_absent_preview_parses_to_none() -> Result<()> {
    // -- Setup & Fixtures
    let source = FixedSource::new(preview_declaration(None), PREVIEW_COMMANDS);

    // -- Exec
    let declaration = PluginDeclaration::load(&source, &script())?;

    // -- Check
    let tool = declaration
        .manifest()
        .tools
        .first()
        .ok_or("the declaration must carry its one tool")?;
    assert_eq!(
        tool.preview, None,
        "a tool with no `preview` key must declare no preview"
    );
    Ok(())
}

/// IF `preview` names a command the script does not define, THEN THE declaration
/// parse SHALL fail naming the tool and the command: the host would otherwise call
/// a command that is not there.
#[test]
fn test_plugin_declaration_rejects_a_preview_without_its_command() -> Result<()> {
    // -- Setup & Fixtures: the tool's own command is defined, only the preview is not.
    let source = FixedSource::new(
        preview_declaration(Some(Value::test_string("diagram_preview"))),
        &["plugin_manifest", "diagram"],
    );

    // -- Exec
    let error = PluginDeclaration::load(&source, &script())
        .err()
        .ok_or("a preview without its command must not load")?;

    // -- Check
    assert!(
        matches!(
            &error,
            DeclarationError::MissingPreview { tool, command }
                if tool == "diagram" && command == "diagram_preview"
        ),
        "the failure must name the tool and the command it cannot find; got {error}"
    );
    Ok(())
}

/// IF `preview` is present but is not a string, THEN THE declaration parse SHALL
/// fail naming the `preview` field: a mistyped preview never becomes a tool that
/// silently draws nothing.
#[test]
fn test_plugin_declaration_rejects_a_preview_that_is_not_a_string() -> Result<()> {
    // -- Setup & Fixtures: a `preview` carrying a number.
    let source = FixedSource::new(
        preview_declaration(Some(Value::test_int(42))),
        PREVIEW_COMMANDS,
    );

    // -- Exec
    let error = PluginDeclaration::load(&source, &script())
        .err()
        .ok_or("a `preview` carrying a number must not load")?;

    // -- Check
    assert!(
        matches!(
            &error,
            DeclarationError::Field { field, expected }
                if *field == "preview" && *expected == "string"
        ),
        "the failure must be the `preview` field's type; got {error}"
    );
    Ok(())
}

// endregion: --- Tests
