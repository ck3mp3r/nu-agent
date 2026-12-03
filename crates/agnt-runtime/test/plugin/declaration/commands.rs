//! The declared slash commands: a manifest that lists them answers them in order,
//! and every shape the host cannot render or register is a load failure.
//!
//! The declaration source and the record builders are the ones `declaration.rs`
//! uses, so these cases read the same manifest the host reads.

use agnt_kernel::plugin::PluginCommand;
use nu_protocol::{Value, record};

use crate::plugin::declaration::{DeclarationError, PluginDeclaration};

use super::declaration_test::{FixedSource, declaration, script};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The commands the script defines: the manifest plus the command of its one tool.
const TEAM_COMMANDS: &[&str] = &["plugin_manifest", "roster"];

/// A declaration record carrying `tools` and `commands`.
fn command_declaration(tools: Value, commands: Value) -> Value {
    Value::test_record(record! {
        "name" => Value::test_string("team"),
        "version" => Value::test_string("0.1.0"),
        "capabilities" => Value::test_list(vec![]),
        "tools" => tools,
        "commands" => commands,
    })
}

/// The tool the declared commands name.
fn roster_tool() -> Value {
    Value::test_record(record! {
        "name" => Value::test_string("roster"),
        "description" => Value::test_string("List the team roster."),
        "parameters" => Value::test_record(record! { "type" => Value::test_string("object") }),
    })
}

/// One declared command named `name`, naming `tools`.
fn command(name: &str, tools: &[&str]) -> Value {
    Value::test_record(record! {
        "name" => Value::test_string(name),
        "description" => Value::test_string("Show the team roster."),
        "instruction" => Value::test_string("List the team roster and summarize it."),
        "tools" => Value::test_list(tools.iter().map(|tool| Value::test_string(*tool)).collect()),
    })
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN `plugin_manifest` returns two commands, THE declaration parse SHALL answer
/// both, in declaration order, with the name, description, instruction and tools
/// each declares.
#[test]
fn test_plugin_declaration_declares_its_commands() -> Result<()> {
    // -- Setup & Fixtures
    let manifest = command_declaration(
        Value::test_list(vec![roster_tool()]),
        Value::test_list(vec![
            command("team", &["roster"]),
            command("team-roster", &[]),
        ]),
    );
    let source = FixedSource::new(manifest, TEAM_COMMANDS);

    // -- Exec
    let declaration = PluginDeclaration::load(&source, &script())?;

    // -- Check
    assert_eq!(
        declaration.manifest().commands,
        vec![
            PluginCommand {
                name: "team".to_string(),
                description: "Show the team roster.".to_string(),
                instruction: "List the team roster and summarize it.".to_string(),
                tools: vec!["roster".to_string()],
            },
            PluginCommand {
                name: "team-roster".to_string(),
                description: "Show the team roster.".to_string(),
                instruction: "List the team roster and summarize it.".to_string(),
                tools: vec![],
            },
        ],
        "the manifest must carry exactly the declared commands, in declaration order"
    );
    Ok(())
}

/// WHEN `plugin_manifest` returns no `commands` key, THE declaration parse SHALL
/// answer no command and the plugin SHALL load: a plugin written before commands
/// existed declares none.
#[test]
fn test_plugin_declaration_absent_commands_parse_to_none() -> Result<()> {
    // -- Setup & Fixtures: the record a pre-commands plugin returns.
    let source = FixedSource::new(declaration(&[], Value::test_list(vec![])), TEAM_COMMANDS);

    // -- Exec
    let declaration = PluginDeclaration::load(&source, &script())?;

    // -- Check
    assert!(
        declaration.manifest().commands.is_empty(),
        "a manifest with no `commands` key must declare no command"
    );
    Ok(())
}

/// IF `commands` is present but is not a list, THEN THE declaration parse SHALL
/// fail: a mistyped command list is never a plugin with no commands.
#[test]
fn test_plugin_declaration_rejects_commands_that_are_not_a_list() -> Result<()> {
    // -- Setup & Fixtures
    let source = FixedSource::new(
        command_declaration(
            Value::test_list(vec![roster_tool()]),
            Value::test_string("team"),
        ),
        TEAM_COMMANDS,
    );

    // -- Exec
    let error = PluginDeclaration::load(&source, &script())
        .err()
        .ok_or("a `commands` key carrying text must not load")?;

    // -- Check
    assert!(
        matches!(&error, DeclarationError::Field { field, .. } if *field == "commands"),
        "the failure must name the `commands` field; got {error}"
    );
    Ok(())
}

/// IF two declared commands share a name, THEN THE declaration parse SHALL fail:
/// the registry would otherwise receive one command twice.
#[test]
fn test_plugin_declaration_rejects_a_duplicate_command() -> Result<()> {
    // -- Setup & Fixtures
    let source = FixedSource::new(
        command_declaration(
            Value::test_list(vec![roster_tool()]),
            Value::test_list(vec![command("team", &[]), command("team", &[])]),
        ),
        TEAM_COMMANDS,
    );

    // -- Exec
    let error = PluginDeclaration::load(&source, &script())
        .err()
        .ok_or("a manifest naming `team` twice must not load")?;

    // -- Check
    assert!(
        matches!(&error, DeclarationError::DuplicateCommand { name } if name == "team"),
        "the failure must name the repeated command; got {error}"
    );
    Ok(())
}

/// IF a declared command names a tool the manifest does not declare, THEN THE
/// declaration parse SHALL fail naming both: the command would advertise a
/// capability the plugin does not have.
#[test]
fn test_plugin_declaration_rejects_a_command_naming_an_undeclared_tool() -> Result<()> {
    // -- Setup & Fixtures: the command names `roster`, the manifest declares none.
    let source = FixedSource::new(
        command_declaration(
            Value::test_list(vec![]),
            Value::test_list(vec![command("team", &["roster"])]),
        ),
        TEAM_COMMANDS,
    );

    // -- Exec
    let error = PluginDeclaration::load(&source, &script())
        .err()
        .ok_or("a command naming an undeclared tool must not load")?;

    // -- Check
    assert!(
        matches!(
            &error,
            DeclarationError::UnknownCommandTool { command, tool }
                if command == "team" && tool == "roster"
        ),
        "the failure must name the command and the tool it cannot find; got {error}"
    );
    Ok(())
}

/// IF a command's name is empty or carries the `/` the surface renders, THEN THE
/// declaration parse SHALL fail: the label would be one the user cannot type.
#[test]
fn test_plugin_declaration_rejects_a_name_the_surface_cannot_render() -> Result<()> {
    // -- Setup & Fixtures
    let names = ["", "/team"];

    // -- Exec & Check
    for name in names {
        let source = FixedSource::new(
            command_declaration(
                Value::test_list(vec![roster_tool()]),
                Value::test_list(vec![command(name, &[])]),
            ),
            TEAM_COMMANDS,
        );
        let error = PluginDeclaration::load(&source, &script())
            .err()
            .ok_or_else(|| format!("the command name `{name}` must not load"))?;
        assert!(
            matches!(&error, DeclarationError::InvalidCommandName { name: declared } if declared == name),
            "the failure must name the command the surface cannot render; got {error}"
        );
    }
    Ok(())
}

/// IF a command's name carries whitespace, THEN THE declaration parse SHALL fail
/// naming the command: the resolver keys the first whitespace-delimited token, so
/// the registered name is one no invocation can reach.
#[test]
fn test_plugin_declaration_rejects_a_name_carrying_whitespace() -> Result<()> {
    // -- Setup & Fixtures: `/my team` keys the token `my`, so this name never resolves.
    let names = ["my team", "my\tteam"];

    // -- Exec & Check
    for name in names {
        let source = FixedSource::new(
            command_declaration(
                Value::test_list(vec![roster_tool()]),
                Value::test_list(vec![command(name, &[])]),
            ),
            TEAM_COMMANDS,
        );
        let error = PluginDeclaration::load(&source, &script())
            .err()
            .ok_or_else(|| format!("the command name `{name}` must not load"))?;
        assert!(
            matches!(&error, DeclarationError::InvalidCommandName { name: declared } if declared == name),
            "the failure must name the command carrying whitespace; got {error}"
        );
    }
    Ok(())
}

// endregion: --- Tests
