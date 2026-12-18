use super::{AgentMode, should_enter_foreground};

#[test]
fn test_conversation_mode_logic_agent_mode_is_tui() {
    // -- Setup & Fixtures
    let cases = [
        (AgentMode::Tui, true),
        (AgentMode::Tty, false),
        (AgentMode::Headless, false),
    ];

    // -- Exec & Check
    for (mode, expected) in cases {
        assert_eq!(mode.is_tui(), expected, "mode={mode:?}");
    }
}

/// WHEN a run's mode is a terminal mode, THEN it resolves a session of its own;
/// only headless serves a caller's context instead.
#[test]
fn test_conversation_mode_logic_agent_mode_resolves_session() {
    // -- Setup & Fixtures
    let cases = [
        (AgentMode::Tui, true),
        (AgentMode::Tty, true),
        (AgentMode::Headless, false),
    ];

    // -- Exec & Check
    for (mode, expected) in cases {
        assert_eq!(mode.resolves_session(), expected, "mode={mode:?}");
    }
}

#[test]
fn test_conversation_mode_logic_should_enter_foreground_table() {
    // -- Setup & Fixtures
    let cases = [
        (AgentMode::Tui, true),
        (AgentMode::Tty, true),
        (AgentMode::Headless, false),
    ];

    // -- Exec & Check
    for (mode, expected) in cases {
        assert_eq!(should_enter_foreground(mode), expected, "mode={mode:?}");
    }
}
