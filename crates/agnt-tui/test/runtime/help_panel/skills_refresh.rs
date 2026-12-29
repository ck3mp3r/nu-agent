use super::*;

use crate::interaction::cancel::CancelController;
use crate::test_support::deliver_outbound;
use agnt_runtime::orchestrator::events::{
    OrchestratorEvent, PickerReply, RefreshSkillCatalogResult, UiRequest,
};
use agnt_runtime::protocol::contracts::SharedUiAction;
use agnt_runtime::protocol::skills::{DiscoverableSkill as ProtocolDiscoverableSkill, SkillSource};

/// Opening the Skills panel through the shared action queues one refresh hand.
#[test]
fn test_skills_refresh_emits_on_shared_action() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();

    // -- Exec: the action opens the panel and the drain publishes one request.
    assert!(state.execute_shared_ui_action(SharedUiAction::Skills));
    let events = deliver_outbound(&mut state, &CancelController::default());
    let again = deliver_outbound(&mut state, &CancelController::default());

    // -- Check: exactly one request, carrying a reply hand, and no repeat.
    assert_eq!(events.len(), 1);
    assert!(matches!(
        &events[0],
        OrchestratorEvent::UiRequest(UiRequest::RefreshSkillCatalog { reply: Some(_) })
    ));
    assert!(again.is_empty());
    Ok(())
}

/// Confirming the Skills row in the command palette queues the refresh hand too.
#[test]
fn test_skills_refresh_emits_on_palette_confirm() -> Result<()> {
    // -- Setup & Fixtures: Ctrl-P, three rows down, Enter lands on Skills.
    let mut state = AppState::default();
    let _ = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::CtrlP), None);
    for _ in 0..3 {
        let _ = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Down), None);
    }
    let _ = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Enter), None);
    assert_eq!(state.info_panel, Some(InfoPanel::Skills));

    // -- Exec: the drain publishes the hand the palette row queued.
    let events = deliver_outbound(&mut state, &CancelController::default());

    // -- Check
    assert_eq!(events.len(), 1);
    assert!(matches!(
        &events[0],
        OrchestratorEvent::UiRequest(UiRequest::RefreshSkillCatalog { reply: Some(_) })
    ));
    Ok(())
}

/// The other info panels never queue a skill-catalog refresh.
#[test]
fn test_skills_refresh_ignores_other_panels() -> Result<()> {
    for action in [
        SharedUiAction::Help,
        SharedUiAction::Status,
        SharedUiAction::Mcps,
        SharedUiAction::Plugins,
    ] {
        // -- Setup & Fixtures
        let mut state = AppState::default();

        // -- Exec
        assert!(state.execute_shared_ui_action(action));
        let events = deliver_outbound(&mut state, &CancelController::default());

        // -- Check
        assert!(!state.pending_skill_catalog_refresh);
        assert!(events.is_empty());
    }
    Ok(())
}

/// A fresh catalog replaces the rows the Skills panel shows.
#[test]
fn test_skills_refresh_installs_fresh_rows() -> Result<()> {
    // -- Setup & Fixtures: the boot-time rows the refresh replaces.
    let mut state = AppState::default();
    state
        .status
        .mcp
        .set_discoverable_skills(vec![skill_row("stale", "local", 0)]);
    let reply = open_skills_take_hand(&mut state)?;

    // -- Exec: the orchestrator answers with a fresh scan.
    reply.try_send(Ok(vec![protocol_skill(
        "fresh",
        SkillSource::Local,
        Some("Fresh skill"),
    )]))?;
    state.poll_picker_replies();

    // -- Check: the panel renders the fresh row and drops the stale one.
    let rendered = skills_panel_text(&state);
    assert!(rendered.contains("fresh"), "rendered:\n{rendered}");
    assert!(!rendered.contains("stale"), "rendered:\n{rendered}");
    Ok(())
}

/// A failed scan keeps the rows the panel holds and warns the user.
#[test]
fn test_skills_refresh_keeps_rows_on_error() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state
        .status
        .mcp
        .set_discoverable_skills(vec![skill_row("alpha", "local", 0)]);
    let reply = open_skills_take_hand(&mut state)?;

    // -- Exec: the orchestrator answers the scan failed.
    reply.try_send(Err("discovery failed".to_string()))?;
    state.poll_picker_replies();

    // -- Check: the held row stays and the warning carries the message.
    assert!(skills_panel_text(&state).contains("alpha"));
    assert_eq!(state.status.message.status_line(), "discovery failed");
    Ok(())
}

/// The hoisted projection maps the protocol rows exactly as boot did.
#[test]
fn test_skills_projection_hoist_matches_prior_mapping() -> Result<()> {
    // -- Setup & Fixtures
    let skills = vec![
        protocol_skill("alpha", SkillSource::Local, Some("Alpha agent")),
        protocol_skill("zeta", SkillSource::Home, None),
    ];

    // -- Exec
    let rows = crate::runtime::coordinator::projections::skill_rows_projection(skills);

    // -- Check: source priority, source label, name, and description all carry.
    let expected = vec![
        crate::state::DiscoverableSkill {
            source_priority: 0,
            source: "local".to_string(),
            name: "alpha".to_string(),
            description: Some("Alpha agent".to_string()),
        },
        crate::state::DiscoverableSkill {
            source_priority: 1,
            source: "home".to_string(),
            name: "zeta".to_string(),
            description: None,
        },
    ];
    assert_eq!(rows, expected);
    Ok(())
}

// region:    --- Test Support

/// Open the Skills panel through the shared action and take its reply hand.
fn open_skills_take_hand(state: &mut AppState) -> Result<PickerReply<RefreshSkillCatalogResult>> {
    let _ = state.execute_shared_ui_action(SharedUiAction::Skills);
    state
        .take_next_skill_catalog_refresh_request()
        .ok_or_else(|| "the Skills panel queues its refresh hand".into())
}

/// The Skills panel's rendered lines as one text block.
fn skills_panel_text(state: &AppState) -> String {
    let (_title, lines) = state
        .status
        .mcp
        .skills_panel_lines(200, &crate::rendering::theme::TuiTheme::default());
    lines
        .iter()
        .map(|line| line.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

/// One surface skill row with no description.
fn skill_row(name: &str, source: &str, source_priority: u8) -> crate::state::DiscoverableSkill {
    crate::state::DiscoverableSkill {
        source_priority,
        source: source.to_string(),
        name: name.to_string(),
        description: None,
    }
}

/// One protocol skill row.
fn protocol_skill(
    name: &str,
    source: SkillSource,
    description: Option<&str>,
) -> ProtocolDiscoverableSkill {
    ProtocolDiscoverableSkill {
        name: name.to_string(),
        source,
        description: description.map(str::to_string),
    }
}

// endregion: --- Test Support
