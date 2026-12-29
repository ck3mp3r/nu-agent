//! The session's system preamble in the summary requests: one
//! `# Session instructions` block ahead of the conversation, and none when the
//! run carries no preamble.

use super::summary_support_test::{
    assert_in_order, history_request, history_request_with_preamble, prompt_text,
    turn_prefix_request, turn_prefix_request_with_preamble,
};

/// Test result alias per AGENTS.md: tests use `.ok_or("...")?`.
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the run holds a preamble, THEN the history request SHALL lead its prompt
/// with one `# Session instructions` block carrying that text, ahead of the
/// `<conversation>` frame.
#[test]
fn test_conversation_compaction_summary_history_request_leads_with_the_preamble() -> Result<()> {
    // -- Setup & Fixtures
    let request = history_request_with_preamble("PREAMBLEMARK: no force pushes")?;

    // -- Exec
    let prompt = prompt_text(&request)?;

    // -- Check
    assert!(
        prompt.starts_with(
            "# Session instructions\nPREAMBLEMARK: no force pushes\n\n<conversation>\n"
        ),
        "the preamble must open the prompt, got: {prompt}"
    );
    assert_in_order(
        &prompt,
        &[
            "# Session instructions",
            "PREAMBLEMARK",
            "<conversation>",
            "[User]: first question",
        ],
    )?;
    Ok(())
}

/// WHEN the run holds a preamble, THEN the turn-prefix request SHALL lead its
/// prompt with one `# Session instructions` block carrying that text, ahead of
/// the conversation frame.
#[test]
fn test_conversation_compaction_summary_turn_prefix_request_leads_with_the_preamble() -> Result<()>
{
    // -- Setup & Fixtures
    let request = turn_prefix_request_with_preamble("PREAMBLEMARK: no force pushes")?;

    // -- Exec
    let prompt = prompt_text(&request)?;

    // -- Check
    assert!(
        prompt.starts_with(
            "# Session instructions\nPREAMBLEMARK: no force pushes\n\n# Conversation\n"
        ),
        "the preamble must open the prompt, got: {prompt}"
    );
    Ok(())
}

/// WHEN the run holds no preamble, or a blank one, THEN both requests SHALL send
/// the prompt they sent before the preamble was wired in.
#[test]
fn test_conversation_compaction_summary_blank_preamble_adds_no_section() -> Result<()> {
    // -- Setup & Fixtures
    let blank_history = history_request_with_preamble("   \n")?;
    let blank_prefix = turn_prefix_request_with_preamble("   \n")?;

    // -- Exec
    let blank_history_prompt = prompt_text(&blank_history)?;
    let blank_prefix_prompt = prompt_text(&blank_prefix)?;
    let history_prompt = prompt_text(&history_request()?)?;
    let prefix_prompt = prompt_text(&turn_prefix_request()?)?;

    // -- Check
    assert_eq!(
        blank_history_prompt, history_prompt,
        "a blank preamble adds no section to the history request"
    );
    assert_eq!(
        blank_prefix_prompt, prefix_prompt,
        "a blank preamble adds no section to the turn-prefix request"
    );
    for prompt in [&history_prompt, &prefix_prompt] {
        assert!(
            !prompt.contains("# Session instructions"),
            "no preamble means no instructions section, got: {prompt}"
        );
    }
    Ok(())
}
