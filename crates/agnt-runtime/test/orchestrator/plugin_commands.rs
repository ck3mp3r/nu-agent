use super::*;

use std::collections::BTreeMap;

use agnt_kernel::plugin::PluginCommand;

/// WHEN a loop's configuration carries a command registry, THE loop SHALL hand
/// it to the submit stage, so a submission naming a registered command runs the
/// composed text as its turn.
///
/// The stage's own tests prove the resolution; this one proves the seam that
/// carries the session's registry from the composition root to the stage.
#[tokio::test]
async fn loop_config_command_registry_resolves_a_submission() -> TResult {
    // -- Setup & Fixtures
    let bus = Bus::default();
    let runtime = FakeRuntime {
        bus: bus.clone(),
        ..Default::default()
    };
    let ui = FakeInteractiveUi::with_prompts(&["/team go"]).with_bus(bus.clone());
    let spawner = ui.make_event_spawner();

    // -- Exec
    let (_runtime, result) = drive_loop(
        runtime,
        LoopConfig::default()
            .with_bus(bus)
            .with_event_sink(spawner)
            .with_plugin_commands(Arc::new(team_registry())),
        Span::test_data(),
    )
    .await;
    let runtime = handed_back(_runtime)?;
    let value = result.map_err(|e| format!("interactive loop: {e}"))?;

    // -- Check
    assert!(value.is_nothing());
    assert_eq!(
        runtime.prompts,
        vec!["Coordinate the team on the request.\n\ngo".to_string()],
        "the composed text is the prompt the turn ran"
    );
    Ok(())
}

/// WHEN a loop's configuration carries no registry, THE stage SHALL keep
/// treating an unmatched slash submission as the unknown command it is.
#[tokio::test]
async fn loop_without_a_command_registry_warns_unknown() -> TResult {
    // -- Setup & Fixtures
    let bus = Bus::default();
    let runtime = FakeRuntime {
        bus: bus.clone(),
        ..Default::default()
    };
    let ui = FakeInteractiveUi::with_prompts(&["/team go"]).with_bus(bus.clone());
    let spawner = ui.make_event_spawner();

    // -- Exec
    let (_runtime, result) = drive_loop(
        runtime,
        LoopConfig::default().with_bus(bus).with_event_sink(spawner),
        Span::test_data(),
    )
    .await;
    let runtime = handed_back(_runtime)?;
    let value = result.map_err(|e| format!("interactive loop: {e}"))?;

    // -- Check
    assert!(value.is_nothing());
    assert!(
        runtime.prompts.is_empty(),
        "an unregistered command runs no turn"
    );
    assert!(
        ui.warnings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|entry| entry == "Unknown slash command: /team go"),
        "the unknown-command warning is what the surface shows"
    );
    Ok(())
}

// -- Test Support

/// A registry holding `team`, the command both tests submit.
fn team_registry() -> BTreeMap<String, PluginCommand> {
    let command = PluginCommand {
        name: "team".to_string(),
        description: "Coordinate the team".to_string(),
        instruction: "Coordinate the team on the request.".to_string(),
        tools: Vec::new(),
    };
    BTreeMap::from([(command.name.clone(), command)])
}
