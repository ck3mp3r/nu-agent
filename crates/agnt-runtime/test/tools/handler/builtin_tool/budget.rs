//! The tool budget handle: the resolved config's caps, the defaults an unset
//! key takes, and the call-time read a registered tool makes.

use super::*;
use crate::config::{Config, defaults};
use crate::tools::handler::builtin_tool::ToolBudget;

use std::sync::atomic::Ordering;

/// An unset key takes its built-in default: 20_000 text bytes, 1_000_000 image
/// bytes, 1568 pixels on the longer edge and 1_150_000 pixels of area.
#[test]
fn test_builtin_tool_budget_defaults_when_no_key_is_set() -> TestResult<()> {
    // -- Setup & Fixtures
    let config = Config::default();

    // -- Exec
    let budget = ToolBudget::from_config(&config);

    // -- Check
    assert_eq!(
        budget.text_bytes.load(Ordering::Relaxed),
        defaults::MAX_TOOL_RESULT_BYTES
    );
    assert_eq!(budget.image_bytes.load(Ordering::Relaxed), 1_000_000);
    assert_eq!(budget.image_edge_px.load(Ordering::Relaxed), 1568);
    assert_eq!(budget.image_pixels.load(Ordering::Relaxed), 1_150_000);
    Ok(())
}

/// Every cap the config resolves to lands on the handle.
#[test]
fn test_builtin_tool_budget_takes_the_config_keys() -> TestResult<()> {
    // -- Setup & Fixtures
    let config = Config {
        max_tool_result_bytes: Some(500),
        max_image_bytes: Some(2_000_000),
        max_image_edge_px: Some(800),
        max_image_pixels: Some(640_000),
        ..Config::default()
    };

    // -- Exec
    let budget = ToolBudget::from_config(&config);

    // -- Check
    assert_eq!(budget.text_bytes.load(Ordering::Relaxed), 500);
    assert_eq!(budget.image_bytes.load(Ordering::Relaxed), 2_000_000);
    assert_eq!(budget.image_edge_px.load(Ordering::Relaxed), 800);
    assert_eq!(budget.image_pixels.load(Ordering::Relaxed), 640_000);
    Ok(())
}

/// A zero text budget disables text truncation only: the image caps the handle
/// carries stay as the config names them, or at their defaults.
#[test]
fn test_builtin_tool_budget_zero_text_keeps_the_image_budget() -> TestResult<()> {
    // -- Setup & Fixtures
    let config = Config {
        max_tool_result_bytes: Some(0),
        ..Config::default()
    };

    // -- Exec
    let budget = ToolBudget::from_config(&config);

    // -- Check
    assert_eq!(budget.text_bytes.load(Ordering::Relaxed), 0);
    assert_eq!(budget.image_bytes.load(Ordering::Relaxed), 1_000_000);
    assert_eq!(budget.image_edge_px.load(Ordering::Relaxed), 1568);
    assert_eq!(budget.image_pixels.load(Ordering::Relaxed), 1_150_000);
    Ok(())
}
