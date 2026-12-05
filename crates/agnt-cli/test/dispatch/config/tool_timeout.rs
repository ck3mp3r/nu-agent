use super::*;

use super::config_support_test::{Result, parse_args};

#[test]
fn test_dispatch_config_tool_timeout_default() -> Result<()> {
    // -- Setup & Fixtures
    let args = parse_args(&[])?;

    // -- Exec
    let timeout = extract_tool_timeout_from_clap(&args)?;

    // -- Check
    assert_eq!(timeout, Duration::from_secs(30));
    Ok(())
}

#[test]
fn test_dispatch_config_tool_timeout_units() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        ("500ms", Duration::from_millis(500)),
        ("30sec", Duration::from_secs(30)),
        ("2min", Duration::from_secs(120)),
        ("1h", Duration::from_secs(3600)),
        ("1d", Duration::from_secs(86_400)),
        ("1w", Duration::from_secs(604_800)),
        ("10", Duration::from_secs(10)),
        ("1.5s", Duration::from_millis(1500)),
        ("1000us", Duration::from_millis(1)),
        ("1000000000ns", Duration::from_secs(1)),
    ];

    // -- Exec & Check
    for (input, expected) in cases {
        let arg = format!("--tool-timeout={input}");
        let args = parse_args(&[&arg])?;
        assert_eq!(
            extract_tool_timeout_from_clap(&args)?,
            expected,
            "input={input}"
        );
    }
    Ok(())
}

#[test]
fn test_dispatch_config_tool_timeout_invalid_errors() -> Result<()> {
    // -- Setup & Fixtures
    let cases = ["abc", "5fortnight", "-5s"];

    // -- Exec & Check
    for input in cases {
        let arg = format!("--tool-timeout={input}");
        let args = parse_args(&[&arg])?;
        let err = extract_tool_timeout_from_clap(&args)
            .err()
            .ok_or("should reject invalid duration")?;
        assert!(err.to_string().contains("duration"), "input={input}");
    }
    Ok(())
}
