use agnt_runtime::RuntimeError;
use nu_protocol::Span;

use crate::error::plugin_error;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN the runtime carried a message alone, THE plugin error SHALL print that
/// message and carry no label.
#[test]
fn test_error_plugin_error_custom_keeps_the_message_alone() -> Result<()> {
    // -- Setup & Fixtures
    let error = RuntimeError::Custom("the plugin script could not be read".to_string());

    // -- Exec
    let labeled = plugin_error(error, Span::unknown());

    // -- Check
    assert_eq!(labeled.msg, "the plugin script could not be read");
    assert!(
        labeled.labels.is_empty(),
        "a custom failure carries no label"
    );
    Ok(())
}

/// WHEN the runtime carried a detail sentence beside the message, THE plugin
/// error SHALL carry it as the label at the caller's span.
#[test]
fn test_error_plugin_error_labeled_carries_the_label_at_the_span() -> Result<()> {
    // -- Setup & Fixtures
    let span = Span::new(4, 12);
    let error = RuntimeError::Labeled {
        message: "Invalid agent permissions: bad rule".to_string(),
        label: Some("bad rule".to_string()),
        help: None,
    };

    // -- Exec
    let labeled = plugin_error(error, span);

    // -- Check
    assert_eq!(labeled.msg, "Invalid agent permissions: bad rule");
    assert!(
        labeled
            .labels
            .iter()
            .any(|label| label.text == "bad rule" && label.span == span),
        "the detail sentence must label the caller's span: {:?}",
        labeled.labels
    );
    Ok(())
}

/// WHEN the runtime carried a remedy sentence, THE plugin error SHALL keep it as
/// the error's help.
#[test]
fn test_error_plugin_error_labeled_carries_the_help_sentence() -> Result<()> {
    // -- Setup & Fixtures
    let error = RuntimeError::Labeled {
        message: "Unsupported provider: 'bedrock'".to_string(),
        label: None,
        help: Some("Supported: copilot, openai, anthropic, ollama.".to_string()),
    };

    // -- Exec
    let labeled = plugin_error(error, Span::unknown());

    // -- Check
    assert_eq!(labeled.msg, "Unsupported provider: 'bedrock'");
    assert_eq!(
        labeled.help.as_deref(),
        Some("Supported: copilot, openai, anthropic, ollama.")
    );
    Ok(())
}

// endregion: --- Tests
