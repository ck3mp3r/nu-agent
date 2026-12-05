use super::*;

use super::config_support_test::{Result, parse_args};

#[test]
fn test_dispatch_config_store_type_from_flags() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (None, StoreType::Sqlite),
        (Some("memory"), StoreType::Memory),
        (Some("SQLITE"), StoreType::Sqlite),
    ];

    // -- Exec & Check
    for (value, expected) in cases {
        let args = match value {
            Some(v) => parse_args(&["--store", v])?,
            None => parse_args(&[])?,
        };
        assert_eq!(
            resolve_store_type_from_clap(&args, None)?,
            expected,
            "value={value:?}"
        );
    }

    let args = parse_args(&["--store", "bogus"])?;
    let err = resolve_store_type_from_clap(&args, None)
        .err()
        .ok_or("should reject unknown store")?;
    assert!(err.to_string().contains("Invalid --store value"));
    Ok(())
}

#[test]
fn test_dispatch_config_store_type_flag_wins_over_config() -> Result<()> {
    // -- Setup & Fixtures
    let args = parse_args(&["--store", "memory"])?;

    // -- Exec
    let store_type = resolve_store_type_from_clap(&args, Some(StoreType::Sqlite))?;

    // -- Check
    assert_eq!(store_type, StoreType::Memory);
    Ok(())
}

#[test]
fn test_dispatch_config_store_type_config_value_when_flag_absent() -> Result<()> {
    // -- Setup & Fixtures
    let args = parse_args(&[])?;

    // -- Exec
    let store_type = resolve_store_type_from_clap(&args, Some(StoreType::Memory))?;

    // -- Check
    assert_eq!(store_type, StoreType::Memory);
    Ok(())
}

#[test]
fn test_dispatch_config_store_type_default_when_both_absent() -> Result<()> {
    // -- Setup & Fixtures
    let args = parse_args(&[])?;

    // -- Exec
    let store_type = resolve_store_type_from_clap(&args, None)?;

    // -- Check
    assert_eq!(store_type, StoreType::default());
    assert_eq!(store_type, StoreType::Sqlite);
    Ok(())
}

#[test]
fn test_dispatch_config_store_type_invalid_flag_errors_with_config_value() -> Result<()> {
    // -- Setup & Fixtures
    let args = parse_args(&["--store", "bogus"])?;

    // -- Exec
    let err = resolve_store_type_from_clap(&args, Some(StoreType::Memory))
        .err()
        .ok_or("should reject unknown store")?;

    // -- Check
    assert!(err.to_string().contains("Invalid --store value"));
    Ok(())
}
