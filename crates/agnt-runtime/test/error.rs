use crate::error::RuntimeError;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN a site carries only a message, THE error's `Display` SHALL print that
/// message alone.
#[test]
fn test_error_custom_display_prints_the_message() -> Result<()> {
    // -- Setup & Fixtures
    let error = RuntimeError::Custom("the provider refused the turn".to_string());

    // -- Exec
    let text = error.to_string();

    // -- Check
    assert_eq!(text, "the provider refused the turn");
    Ok(())
}

/// WHEN a site carried a detail sentence beside the message, THE error's
/// `Display` SHALL print the message alone and the label SHALL carry the detail.
#[test]
fn test_error_labeled_display_prints_the_message_and_keeps_the_label() -> Result<()> {
    // -- Setup & Fixtures
    let error = RuntimeError::Labeled {
        message: "Invalid agent permissions: bad rule".to_string(),
        label: Some("bad rule".to_string()),
        help: None,
    };

    // -- Exec
    let text = error.to_string();

    // -- Check
    assert_eq!(text, "Invalid agent permissions: bad rule");
    let RuntimeError::Labeled { label, .. } = &error else {
        return Err("the labeled failure must keep its variant".into());
    };
    assert_eq!(label.as_deref(), Some("bad rule"));
    Ok(())
}

/// WHEN a site gave a remedy sentence, THE error SHALL keep it beside the label.
#[test]
fn test_error_labeled_keeps_the_help_sentence() -> Result<()> {
    // -- Setup & Fixtures
    let error = RuntimeError::Labeled {
        message: "Unsupported provider: 'bedrock'".to_string(),
        label: None,
        help: Some("Supported: copilot, openai, anthropic, ollama.".to_string()),
    };

    // -- Exec
    let text = error.to_string();

    // -- Check
    assert_eq!(text, "Unsupported provider: 'bedrock'");
    let RuntimeError::Labeled { help, .. } = &error else {
        return Err("the labeled failure must keep its variant".into());
    };
    assert_eq!(
        help.as_deref(),
        Some("Supported: copilot, openai, anthropic, ollama.")
    );
    Ok(())
}

// endregion: --- Tests
