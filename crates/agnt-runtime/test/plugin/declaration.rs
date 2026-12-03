//! The plugin declaration contract: the record a plugin script declares becomes
//! the manifest the host registers, its declared handlers are checked against the
//! commands the script defines, and the script is read once.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use agnt_kernel::plugin::PluginCapability;
use nu_protocol::{Value, record};

use crate::plugin::declaration::{
    DeclarationError, DeclarationSource, PluginDeclaration, ScriptDeclarations,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The commands `tools.nu` defines: the manifest plus one command per declared
/// tool.
const TOOLS_COMMANDS: &[&str] = &["plugin_manifest", "greet", "add"];

/// The commands `on-prompt.nu` defines: the manifest plus its one handler.
const ON_PROMPT_COMMANDS: &[&str] = &["plugin_manifest", "on_prompt"];

/// The script path a test loads. The declaration source reads it, not this file.
pub(super) fn script() -> PathBuf {
    PathBuf::from("test/plugin/fixtures/plugins/tools/greeter/mod.nu")
}

/// The record `tools.nu`'s `plugin_manifest` returns.
fn tools_declaration() -> Value {
    let greet = Value::test_record(record! {
        "name" => Value::test_string("greet"),
        "description" => Value::test_string("Greet someone by name."),
        "parameters" => Value::test_record(record! {
            "type" => Value::test_string("object"),
            "properties" => Value::test_record(record! {
                "name" => Value::test_record(record! {
                    "type" => Value::test_string("string"),
                    "description" => Value::test_string("The name to greet."),
                }),
            }),
            "required" => Value::test_list(vec![Value::test_string("name")]),
        }),
    });
    let add = Value::test_record(record! {
        "name" => Value::test_string("add"),
        "description" => Value::test_string("Add two integers."),
        "parameters" => Value::test_record(record! {
            "type" => Value::test_string("object"),
            "properties" => Value::test_record(record! {
                "x" => Value::test_record(record! { "type" => Value::test_string("integer") }),
                "y" => Value::test_record(record! { "type" => Value::test_string("integer") }),
            }),
            "required" => Value::test_list(vec![
                Value::test_string("x"),
                Value::test_string("y"),
            ]),
        }),
    });
    declaration(&[], Value::test_list(vec![greet, add]))
}

/// The record `on-prompt.nu`'s `plugin_manifest` returns.
fn on_prompt_declaration() -> Value {
    declaration(&["on_prompt"], Value::test_list(vec![]))
}

/// A declaration record carrying `capabilities` and `tools`.
pub(super) fn declaration(capabilities: &[&str], tools: Value) -> Value {
    Value::test_record(record! {
        "name" => Value::test_string("greeter"),
        "version" => Value::test_string("0.1.0"),
        "capabilities" => Value::test_list(
            capabilities
                .iter()
                .map(|name| Value::test_string(*name))
                .collect(),
        ),
        "tools" => tools,
    })
}

/// A declaration source that hands over fixed declarations and counts the reads.
///
/// The counter is the observation: a host that re-reads the script per call shows
/// a count above one.
pub(super) struct FixedSource {
    manifest: Value,
    commands: Vec<String>,
    reads: Cell<usize>,
}

impl FixedSource {
    /// Declarations with `manifest` and the `commands` the script defines.
    pub(super) fn new(manifest: Value, commands: &[&str]) -> Self {
        Self {
            manifest,
            commands: commands.iter().map(|name| (*name).to_string()).collect(),
            reads: Cell::new(0),
        }
    }
}

impl DeclarationSource for FixedSource {
    fn declare(
        &self,
        _script: &Path,
    ) -> core::result::Result<ScriptDeclarations, DeclarationError> {
        self.reads.set(self.reads.get() + 1);
        Ok(ScriptDeclarations {
            manifest: self.manifest.clone(),
            commands: self.commands.clone(),
        })
    }
}

// endregion: --- Fixtures

// region:    --- Tests

/// Every tool the script declares becomes one plugin tool, with the name, the
/// description and the JSON schema the script declared for it.
#[test]
fn test_plugin_declaration_two_declared_tools_become_two_plugin_tools() -> Result<()> {
    // -- Setup & Fixtures
    let source = FixedSource::new(tools_declaration(), TOOLS_COMMANDS);

    // -- Exec
    let declaration = PluginDeclaration::load(&source, &script())?;
    let manifest = declaration.manifest();

    // -- Check
    assert_eq!(manifest.name, "greeter", "the declared name must survive");
    assert_eq!(
        manifest.version, "0.1.0",
        "the declared version must survive"
    );
    assert!(
        manifest.capabilities.is_empty(),
        "a plugin that declares only tools must carry no capability"
    );
    let names: Vec<&str> = manifest
        .tools
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["greet", "add"],
        "two declared tools must become two plugin tools"
    );
    let greet = manifest
        .tools
        .first()
        .ok_or("the greeter must declare `greet`")?;
    assert_eq!(greet.description, "Greet someone by name.");
    assert_eq!(
        greet.parameters["properties"]["name"]["type"],
        serde_json::json!("string"),
        "the nested parameter schema must survive the conversion"
    );
    assert_eq!(
        greet.parameters["required"],
        serde_json::json!(["name"]),
        "the declared required list must survive the conversion"
    );
    let add = manifest
        .tools
        .get(1)
        .ok_or("the greeter must declare `add`")?;
    assert_eq!(
        add.parameters["properties"]["x"]["type"],
        serde_json::json!("integer"),
        "every declared tool's schema must survive"
    );
    Ok(())
}

/// A plugin that declares `on_prompt` and no tool declares that capability.
#[test]
fn test_plugin_declaration_declares_on_prompt() -> Result<()> {
    // -- Setup & Fixtures
    let source = FixedSource::new(on_prompt_declaration(), ON_PROMPT_COMMANDS);

    // -- Exec
    let declaration = PluginDeclaration::load(&source, &script())?;

    // -- Check
    assert_eq!(
        declaration.manifest().capabilities,
        vec![PluginCapability::OnPrompt],
        "an `on_prompt` declaration must yield that capability"
    );
    assert!(
        declaration.manifest().tools.is_empty(),
        "a plugin that declares no tool must carry no tool"
    );
    Ok(())
}

/// The host reads the script once, at load: reading the manifest afterwards never
/// re-enters the source.
#[test]
fn test_plugin_declaration_reads_the_script_once() -> Result<()> {
    // -- Setup & Fixtures
    let source = FixedSource::new(tools_declaration(), TOOLS_COMMANDS);

    // -- Exec
    let declaration = PluginDeclaration::load(&source, &script())?;
    // Every later read is the host's per-call access: it must find the manifest
    // already parsed.
    let first_tool = declaration
        .manifest()
        .tools
        .first()
        .map(|tool| tool.name.clone());
    let tool_count = declaration.manifest().tools.len();

    // -- Check
    assert_eq!(
        source.reads.get(),
        1,
        "the script must be read once, at load, not per call"
    );
    assert_eq!(first_tool.as_deref(), Some("greet"));
    assert_eq!(
        tool_count, 2,
        "the manifest parsed at load must retain every declared tool"
    );
    Ok(())
}

/// A capability name the manifest does not know is a load failure, not a
/// capability the host silently drops.
#[test]
fn test_plugin_declaration_rejects_an_unknown_capability() -> Result<()> {
    // -- Setup & Fixtures
    let source = FixedSource::new(
        declaration(&["telepathy"], Value::test_list(vec![])),
        &["plugin_manifest"],
    );

    // -- Exec
    let error = PluginDeclaration::load(&source, &script())
        .err()
        .ok_or("a manifest declaring `telepathy` must not load")?;

    // -- Check
    assert!(
        matches!(error, DeclarationError::Capability(_)),
        "the failure must be the unknown capability; got {error}"
    );
    Ok(())
}

/// A declared capability whose handler command the script does not define is a
/// load failure: the host would otherwise call a command that is not there.
#[test]
fn test_plugin_declaration_rejects_a_capability_without_its_handler() -> Result<()> {
    // -- Setup & Fixtures
    let source = FixedSource::new(
        declaration(&["on_prompt"], Value::test_list(vec![])),
        &["plugin_manifest"],
    );

    // -- Exec
    let error = PluginDeclaration::load(&source, &script())
        .err()
        .ok_or("a declared `on_prompt` without its handler must not load")?;

    // -- Check
    assert!(
        matches!(
            &error,
            DeclarationError::MissingHandler { command, .. } if *command == "on_prompt"
        ),
        "the failure must name the missing handler; got {error}"
    );
    Ok(())
}

/// A declared tool the script defines no command for is a load failure: the
/// catalog would otherwise offer a tool that runs nothing.
#[test]
fn test_plugin_declaration_rejects_a_tool_without_its_command() -> Result<()> {
    // -- Setup & Fixtures
    let tool = Value::test_record(record! {
        "name" => Value::test_string("add"),
        "description" => Value::test_string("Add two integers."),
        "parameters" => Value::test_record(record! { "type" => Value::test_string("object") }),
    });
    let source = FixedSource::new(
        declaration(&[], Value::test_list(vec![tool])),
        &["plugin_manifest"],
    );

    // -- Exec
    let error = PluginDeclaration::load(&source, &script())
        .err()
        .ok_or("a declared tool without its command must not load")?;

    // -- Check
    assert!(
        matches!(&error, DeclarationError::MissingTool { tool } if tool == "add"),
        "the failure must name the tool that has no command; got {error}"
    );
    Ok(())
}

/// A manifest that repeats a capability is a load failure: the manifest is
/// faithful data, so the seam that iterates the list would run twice per turn.
#[test]
fn test_plugin_declaration_rejects_a_duplicate_capability() -> Result<()> {
    // -- Setup & Fixtures: the handler is defined, so only the repetition can fail.
    let source = FixedSource::new(
        declaration(&["on_prompt", "on_prompt"], Value::test_list(vec![])),
        ON_PROMPT_COMMANDS,
    );

    // -- Exec
    let error = PluginDeclaration::load(&source, &script())
        .err()
        .ok_or("a manifest naming `on_prompt` twice must not load")?;

    // -- Check
    assert!(
        matches!(
            &error,
            DeclarationError::DuplicateCapability { capability } if *capability == "on_prompt"
        ),
        "the failure must name the repeated capability; got {error}"
    );
    Ok(())
}

/// `plugin_manifest` must return a record. Anything else is a load failure — the
/// first thing a broken script hits — not an empty manifest.
#[test]
fn test_plugin_declaration_rejects_a_manifest_that_is_not_a_record() -> Result<()> {
    // -- Setup & Fixtures
    let source = FixedSource::new(Value::test_string("greeter"), &["plugin_manifest"]);

    // -- Exec
    let error = PluginDeclaration::load(&source, &script())
        .err()
        .ok_or("a `plugin_manifest` returning text must not load")?;

    // -- Check
    assert!(
        matches!(error, DeclarationError::NotARecord),
        "the failure must be the manifest's shape; got {error}"
    );
    Ok(())
}

/// A manifest field that is missing is a load failure naming that field: the host
/// never registers a manifest with an absent identity.
#[test]
fn test_plugin_declaration_rejects_a_missing_field() -> Result<()> {
    // -- Setup & Fixtures: a declaration with no `version`.
    let manifest = Value::test_record(record! {
        "name" => Value::test_string("greeter"),
        "capabilities" => Value::test_list(vec![]),
        "tools" => Value::test_list(vec![]),
    });
    let source = FixedSource::new(manifest, &["plugin_manifest"]);

    // -- Exec
    let error = PluginDeclaration::load(&source, &script())
        .err()
        .ok_or("a manifest with no `version` must not load")?;

    // -- Check
    assert!(
        matches!(&error, DeclarationError::Field { field, .. } if *field == "version"),
        "the failure must name the missing field; got {error}"
    );
    Ok(())
}

/// A declared tool whose parameters have no JSON form is a load failure naming the
/// tool: the catalog cannot hand the model a schema that does not serialize.
#[test]
fn test_plugin_declaration_rejects_parameters_without_a_json_form() -> Result<()> {
    // -- Setup & Fixtures: a `binary` parameter value, which JSON has no form for.
    let tool = Value::test_record(record! {
        "name" => Value::test_string("add"),
        "description" => Value::test_string("Add two integers."),
        "parameters" => Value::test_binary(vec![0x00, 0x01]),
    });
    let source = FixedSource::new(
        declaration(&[], Value::test_list(vec![tool])),
        TOOLS_COMMANDS,
    );

    // -- Exec
    let error = PluginDeclaration::load(&source, &script())
        .err()
        .ok_or("a tool whose parameters are not JSON must not load")?;

    // -- Check
    assert!(
        matches!(&error, DeclarationError::Parameters { tool } if tool == "add"),
        "the failure must name the tool whose parameters are unusable; got {error}"
    );
    Ok(())
}

// endregion: --- Tests
