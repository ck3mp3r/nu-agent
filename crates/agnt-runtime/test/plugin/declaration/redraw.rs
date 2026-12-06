//! The declared tool `redraw` opt-in: a tool whose preview re-renders when the
//! viewport changes width, and every shape the host cannot read.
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
const REDRAW_COMMANDS: &[&str] = &["plugin_manifest", "diagram", "diagram_preview"];

/// The tool record the redraw fixtures declare: a `diagram` tool whose preview
/// exists, with the `redraw` entry when the case declares one.
fn diagram_tool(redraw: Option<Value>) -> Value {
    let parameters = Value::test_record(record! { "type" => Value::test_string("object") });
    let mut fields = record! {
        "name" => Value::test_string("diagram"),
        "description" => Value::test_string("Write a diagram."),
        "parameters" => parameters,
        "preview" => Value::test_string("diagram_preview"),
    };
    if let Some(redraw) = redraw {
        fields.push("redraw", redraw);
    }
    Value::test_record(fields)
}

/// A declaration record carrying one `diagram` tool that declares `redraw`.
fn redraw_declaration(redraw: Option<Value>) -> Value {
    declaration(&[], Value::test_list(vec![diagram_tool(redraw)]))
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a tool record declares `redraw: true`, THE PluginTool SHALL carry
/// `redraw: true`, and the preview it declared SHALL survive beside it.
#[test]
fn test_plugin_declaration_declares_a_redrawing_tool() -> Result<()> {
    // -- Setup & Fixtures
    let source = FixedSource::new(
        redraw_declaration(Some(Value::test_bool(true))),
        REDRAW_COMMANDS,
    );

    // -- Exec
    let declaration = PluginDeclaration::load(&source, &script())?;

    // -- Check
    let tool = declaration
        .manifest()
        .tools
        .first()
        .ok_or("the declaration must carry its one tool")?;
    assert!(
        tool.redraw,
        "a tool that declares `redraw: true` must carry the opt-in"
    );
    assert_eq!(
        tool.preview.as_deref(),
        Some("diagram_preview"),
        "the declared preview command must survive beside the opt-in"
    );
    Ok(())
}

/// WHEN a tool record omits `redraw`, THE PluginTool SHALL carry `redraw: false`
/// and the plugin SHALL load: a preview that does not depend on the width is the
/// ordinary case.
#[test]
fn test_plugin_declaration_absent_redraw_parses_to_false() -> Result<()> {
    // -- Setup & Fixtures
    let source = FixedSource::new(redraw_declaration(None), REDRAW_COMMANDS);

    // -- Exec
    let declaration = PluginDeclaration::load(&source, &script())?;

    // -- Check
    let tool = declaration
        .manifest()
        .tools
        .first()
        .ok_or("the declaration must carry its one tool")?;
    assert!(
        !tool.redraw,
        "a tool with no `redraw` key must not re-render on resize"
    );
    Ok(())
}

/// IF `redraw` is present but is not a boolean, THEN THE declaration parse SHALL
/// fail naming the `redraw` field: a mistyped opt-in never becomes a tool that
/// silently never redraws.
#[test]
fn test_plugin_declaration_rejects_a_redraw_that_is_not_a_bool() -> Result<()> {
    // -- Setup & Fixtures: a `redraw` carrying a number.
    let source = FixedSource::new(
        redraw_declaration(Some(Value::test_int(1))),
        REDRAW_COMMANDS,
    );

    // -- Exec
    let error = PluginDeclaration::load(&source, &script())
        .err()
        .ok_or("a `redraw` carrying a number must not load")?;

    // -- Check
    assert!(
        matches!(
            &error,
            DeclarationError::Field { field, expected }
                if *field == "redraw" && *expected == "bool"
        ),
        "the failure must be the `redraw` field's type; got {error}"
    );
    Ok(())
}

// endregion: --- Tests
