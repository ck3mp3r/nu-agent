//! The mode/flag pairs the `agent` entry point refuses before the runtime build.

use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// Every flag a test leaves unset; `mode` stays absent so each test hands the
/// resolved mode to the method it exercises.
fn args(log_format: Option<agnt_tty::LogFormat>) -> AgentArgs {
    AgentArgs {
        mode: None,
        model: None,
        api_key: None,
        base_url: None,
        plugin_path: None,
        temperature: None,
        max_context_tokens: None,
        max_output_tokens: None,
        max_turns: None,
        session: None,
        tool_timeout: None,
        repetition_guard: None,
        store: None,
        verbose: 0,
        quiet: false,
        log_format,
        log_level: None,
        agent: None,
        name: None,
    }
}

// region:    --- Log format

/// WHEN `--log-format` accompanies `--mode tty`, THEN the run is refused: the
/// flag selects the headless log's shape and the transcript is text.
#[test]
fn test_dispatch_agent_ensure_log_format_served_refuses_tty() -> Result<()> {
    // -- Setup & Fixtures
    let args = args(Some(agnt_tty::LogFormat::Json));

    // -- Exec
    let result = args.ensure_log_format_served(AgentMode::Tty);

    // -- Check
    let error = result.err().ok_or("the pair must be refused")?;
    assert_eq!(
        error.to_string(),
        "--log-format serves the headless log; it cannot accompany --mode tty"
    );
    Ok(())
}

/// WHEN the TTY run passes no `--log-format`, THEN it is served: the transcript
/// is the one shape that surface has.
#[test]
fn test_dispatch_agent_ensure_log_format_served_accepts_tty_without_the_flag() -> Result<()> {
    // -- Exec
    args(None).ensure_log_format_served(AgentMode::Tty)?;

    // -- Check
    Ok(())
}

/// WHEN a mode with a log surface passes `--log-format`, THEN it is served: the
/// flag is the headless log's own.
#[test]
fn test_dispatch_agent_ensure_log_format_served_accepts_headless() -> Result<()> {
    // -- Exec
    args(Some(agnt_tty::LogFormat::Json)).ensure_log_format_served(AgentMode::Headless)?;

    // -- Check
    Ok(())
}

// endregion: --- Log format
