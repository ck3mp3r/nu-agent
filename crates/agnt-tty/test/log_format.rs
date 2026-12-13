use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN a flag value names a format, THEN the parse answers that format.
#[test]
fn test_log_format_from_name_names_each_format() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [("text", LogFormat::Text), ("json", LogFormat::Json)];

    // -- Exec & Check
    for (name, expected) in cases {
        assert_eq!(LogFormat::from_name(name), Some(expected), "value: {name}");
    }
    Ok(())
}

/// WHEN a flag value names no format, THEN the parse answers none: the caller's
/// rule decides what an unknown value is.
#[test]
fn test_log_format_from_name_unknown_answers_none() -> Result<()> {
    // -- Setup & Fixtures
    let cases = ["", "TEXT", "yaml", "jsonl"];

    // -- Exec & Check
    for name in cases {
        assert_eq!(LogFormat::from_name(name), None, "value: {name}");
    }
    Ok(())
}

/// WHEN a surface is built, THEN it reports the terminal, the format, and the kind
/// of log it paints.
#[test]
fn test_log_format_surface_carries_its_three_facts() -> Result<()> {
    // -- Setup & Fixtures
    let standing = LogSurface::standing(true, LogFormat::Json);
    let single = LogSurface::single_turn(false, LogFormat::Text);

    // -- Exec & Check
    assert!(standing.is_tty(), "the terminal the surface writes to");
    assert_eq!(standing.format(), LogFormat::Json, "the shape it writes");
    assert!(
        standing.kind().is_standing(),
        "the standing log's own surface"
    );
    assert!(!single.is_tty(), "a container paints no escape");
    assert_eq!(single.format(), LogFormat::Text, "the rows a human reads");
    assert!(
        !single.kind().is_standing(),
        "one turn's paint, not the log"
    );
    Ok(())
}
