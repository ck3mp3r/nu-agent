use super::*;

use agnt_runtime::bus::FactRecord;

#[test]
fn inline_slash_suggestions_open_and_close_table() {
    // Suggestions open on a leading slash.
    let mut state = AppState::default();
    state.check_inline_slash("/");
    assert_eq!(
        state.picker.render_kind(),
        Some(PickerRenderKind::InlineSlash)
    );
    assert_ne!(
        state.picker.render_kind(),
        Some(PickerRenderKind::CommandPalette)
    );

    // Suggestions close when the prefix is removed.
    state.check_inline_slash("");
    assert_ne!(
        state.picker.render_kind(),
        Some(PickerRenderKind::InlineSlash)
    );
    assert_ne!(
        state.picker.render_kind(),
        Some(PickerRenderKind::CommandPalette)
    );
}

#[test]
fn inline_slash_command_routing_table() {
    // Enter on /compact triggers the compaction path once the runtime offers it.
    let mut state = AppState {
        input: InputState::default().with_pending_submit_text("/compact".to_string()),
        ..Default::default()
    };
    assert!(
        state
            .status
            .reduce_fact_record(FactRecord::CommandAvailability(
                crate::test_support::both_commands_available()
            ))
    );
    let changed = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Enter), None);
    assert!(changed);
    assert!(state.transcript.entries().is_empty());
    assert_eq!(
        state.take_next_command_for_execution(),
        Some("/compact".to_string())
    );
    assert_ne!(
        state.picker.render_kind(),
        Some(PickerRenderKind::InlineSlash)
    );
    assert_ne!(
        state.picker.render_kind(),
        Some(PickerRenderKind::CommandPalette)
    );

    // Immediate slash commands do not set busy or the spinner.
    for command in [
        "/compact",
        "/uncompact",
        "/mcp",
        "/help",
        "/stats",
        "/status",
        "/skills",
    ] {
        let mut state = AppState {
            input: InputState::default().with_pending_submit_text(command.to_string()),
            ..Default::default()
        };
        assert!(
            state
                .status
                .reduce_fact_record(FactRecord::CommandAvailability(
                    crate::test_support::both_commands_available()
                ))
        );

        let changed = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Enter), None);
        assert!(changed);
        assert_eq!(state.phase, UiPhase::Idle);
        assert!(!state.is_active_cycle());
        assert_eq!(state.pending_prompt_count(), 0);
        assert!(state.prompt_items().is_empty());
        assert!(state.status.message.status_line() != "Thinking...");
    }

    // Tab on a real inline-slash selection submits the highlighted command.
    let mut state = AppState::default();
    assert!(
        state
            .status
            .reduce_fact_record(FactRecord::CommandAvailability(
                crate::test_support::both_commands_available()
            ))
    );
    state.check_inline_slash("/");
    for _ in 0..5 {
        if let Some(s) = state.picker.active_state_mut() {
            s.move_down();
        }
    }
    assert_eq!(
        state.picker.selected_slash_label(),
        Some("/status".to_string())
    );
    let changed = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Tab), None);
    assert!(changed);
    assert_eq!(
        state.take_next_command_for_execution(),
        Some("/status".to_string())
    );
    assert_eq!(state.picker.active(), None);
    assert!(state.transcript.entries().is_empty());
}

/// WHEN the typed query is a subsequence rather than a prefix, THE popup SHALL
/// offer the commands it spells, and THE accept SHALL submit the whole label the
/// highlighted row names — never the typed fragment.
#[test]
fn test_interaction_inline_slash_accepts_a_subsequence_match() -> Result<()> {
    // -- Setup & Fixtures: `/cmp` spells the two compaction commands.
    let mut state = AppState::default();
    assert!(
        state
            .status
            .reduce_fact_record(FactRecord::CommandAvailability(
                crate::test_support::both_commands_available()
            ))
    );
    state.check_inline_slash("/cmp");
    assert_eq!(
        state.picker.render_kind(),
        Some(PickerRenderKind::InlineSlash)
    );
    let ids: Vec<String> = state
        .picker
        .active_state()
        .ok_or("picker should be open")?
        .options
        .iter()
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(ids, vec!["/compact", "/uncompact"]);
    assert_eq!(
        state.picker.selected_slash_label().as_deref(),
        Some("/compact"),
        "the first row of the narrowed list is highlighted"
    );

    // -- Exec: accept the highlighted row.
    let changed = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Tab), None);

    // -- Check: the full label runs, never the typed fragment.
    assert!(changed);
    assert_eq!(
        state.take_next_command_for_execution(),
        Some("/compact".to_string())
    );
    assert_eq!(state.picker.active(), None, "the accept closes the popup");
    Ok(())
}

/// WHEN a submission's first token names a folded plugin command, THE submit
/// boundary SHALL enqueue it on the prompt lane: the turn is the command's, and
/// the transcript takes the user's row. Any other unmatched slash SHALL keep the
/// command lane, where the stage drops it with a warning.
#[test]
fn test_interaction_inline_slash_plugin_command_rides_the_prompt_lane() -> Result<()> {
    // -- Setup & Fixtures: a loaded plugin declaring `team`.
    let mut state = AppState::default();
    state
        .status
        .reduce_fact_record(crate::test_support::plugin_loaded(
            "greeter",
            &[("team", crate::test_support::TEAM_DESCRIPTION)],
        ));
    state.input =
        InputState::default().with_pending_submit_text("/team refactor the parser".to_string());

    // -- Exec
    let changed = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Enter), None);

    // -- Check: the prompt lane owns it, and the user's row reaches the transcript.
    assert!(changed);
    assert_eq!(
        state.take_next_command_for_execution(),
        None,
        "a plugin command owns a turn, so the command lane stays empty"
    );
    assert_eq!(
        state.take_next_prompt_for_execution().as_deref(),
        Some("/team refactor the parser")
    );
    let texts = state
        .transcript
        .entries()
        .iter()
        .map(crate::test_support::entry_text)
        .collect::<Vec<_>>();
    assert_eq!(texts, vec!["/team refactor the parser"]);

    // -- Setup & Fixtures: a longer word is not the command.
    let mut unknown = AppState::default();
    unknown
        .status
        .reduce_fact_record(crate::test_support::plugin_loaded(
            "greeter",
            &[("team", crate::test_support::TEAM_DESCRIPTION)],
        ));
    unknown.input = InputState::default().with_pending_submit_text("/teamwork go".to_string());

    // -- Exec
    let changed = unknown.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Enter), None);

    // -- Check: the command lane keeps it, and nothing queues a turn.
    assert!(changed);
    assert_eq!(
        unknown.take_next_command_for_execution().as_deref(),
        Some("/teamwork go"),
        "/teamwork names no command"
    );
    assert_eq!(unknown.take_next_prompt_for_execution(), None);
    assert!(unknown.transcript.entries().is_empty());
    Ok(())
}

/// WHEN the slash list is open on a running turn, one Esc SHALL close the list
/// and SHALL end there: no arm, no message, the draft and the mode untouched,
/// no deadline stamped.
#[test]
fn test_interaction_inline_slash_esc_closes_only_while_busy() -> Result<()> {
    // -- Setup & Fixtures: a running turn with the slash list open.
    let (mut state, cancel_controller) = busy_state_with_controller();
    state.check_inline_slash("/");
    assert_eq!(state.picker.active(), Some(ActivePicker::InlineSlash));
    assert_eq!(state.phase, UiPhase::Busy);
    assert_eq!(state.input.mode, InputMode::Insert);

    // -- Exec: one Esc.
    let changed = state.reduce_terminal_event(
        &TerminalEvent::Key(TerminalKey::Esc),
        Some(&cancel_controller),
    );

    // -- Check: the list is gone and the press ended at the surface.
    assert!(changed);
    assert_eq!(state.picker.active(), None, "the list closes");
    assert_eq!(state.phase, UiPhase::Busy, "the press does not arm");
    assert!(!state.abort.pending, "the press does not arm");
    assert!(state.abort.armed_at.is_none(), "no deadline is stamped");
    assert_eq!(
        state.input.mode,
        InputMode::Insert,
        "the draft keeps its mode"
    );
    assert!(
        state.status.message.status_line().is_empty(),
        "no arm message"
    );
    assert!(!cancel_controller.is_cancel_requested());
    Ok(())
}
