use super::*;

#[test]
fn test_task_state_can_transition_to_all_valid() {
    // Test every valid transition
    assert!(TaskState::Submitted.can_transition_to(&TaskState::Working));
    assert!(TaskState::Submitted.can_transition_to(&TaskState::Canceled));
    assert!(TaskState::Submitted.can_transition_to(&TaskState::Rejected));
    assert!(TaskState::Working.can_transition_to(&TaskState::InputRequired));
    assert!(TaskState::Working.can_transition_to(&TaskState::Completed));
    assert!(TaskState::Working.can_transition_to(&TaskState::Failed));
    assert!(TaskState::Working.can_transition_to(&TaskState::Canceled));
    assert!(TaskState::Working.can_transition_to(&TaskState::Rejected));
    assert!(TaskState::InputRequired.can_transition_to(&TaskState::Working));
    assert!(TaskState::InputRequired.can_transition_to(&TaskState::Canceled));
}

#[test]
fn test_task_state_can_transition_to_all_invalid() {
    // Terminal states reject everything
    for terminal in &[
        TaskState::Completed,
        TaskState::Failed,
        TaskState::Canceled,
        TaskState::Rejected,
    ] {
        for target in &[
            TaskState::Submitted,
            TaskState::Working,
            TaskState::InputRequired,
            TaskState::Completed,
            TaskState::Failed,
            TaskState::Canceled,
            TaskState::Rejected,
        ] {
            assert!(
                !terminal.can_transition_to(target),
                "{:?} -> {:?} should be invalid",
                terminal,
                target
            );
        }
    }
    // Explicit invalid: Working -> Submitted
    assert!(!TaskState::Working.can_transition_to(&TaskState::Submitted));
}
