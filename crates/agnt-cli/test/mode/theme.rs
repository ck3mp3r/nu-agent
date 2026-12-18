//! The theme switch the mode applies: what a confirmed theme row persists, and
//! what it answers the loop with.
//!
//! The apply is the mode's because the runtime holds the path the preference lands
//! in and the mode holds the ink the session paints with. A confirmed row therefore
//! leaves as the theme now active, or as the reason nothing was applied.

use std::sync::mpsc::Receiver;

use agnt_render::ThemeName;
use agnt_runtime::theme_pref::ThemePreference;
use agnt_tty::SwitchReport;

use super::*;

use crate::mode::tty_loop::selection::apply_theme;

use super::support::*;

// region:    --- Fixtures

/// The report and the stored preference one theme submission left.
///
/// Each test owns a preference path of its own, so a stored theme and an empty file
/// are told apart by what the test wrote rather than by test order.
fn applied(dir: &str, name: &str) -> Result<(SwitchReport, Option<String>)> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new());
    runtime.paths.theme_path = std::env::temp_dir()
        .join("agnt-cli-theme")
        .join(dir)
        .join("theme");
    let mut options = options();
    let (tx, rx) = std::sync::mpsc::channel::<SwitchReport>();

    // -- Exec
    apply_theme(&runtime, &mut options, name, &tx);
    drop(tx);

    // -- Check
    let report = drained(&rx)?;
    let stored = ThemePreference::load_from(&runtime.paths.theme_path)
        .map_err(|err| format!("the preference should be readable: {err}"))?
        .theme;
    Ok((report, stored))
}

/// The one report a channel holds.
fn drained(rx: &Receiver<SwitchReport>) -> Result<SwitchReport> {
    let reports: Vec<SwitchReport> = rx.try_iter().collect();
    if reports.len() != 1 {
        return Err(format!("one submission, one report: {reports:?}").into());
    }
    reports
        .into_iter()
        .next()
        .ok_or_else(|| "the report should be there".into())
}

// endregion:    --- Fixtures

// region:    --- Tests

/// WHEN a theme row is confirmed, THEN the mode persists the preference in its
/// canonical spelling and answers with the theme now active.
#[test]
fn test_mode_theme_applies_and_persists_the_named_theme() -> Result<()> {
    // -- Exec
    let (report, stored) = applied("named", "catppuccin-frappe")?;

    // -- Check
    assert_eq!(report, SwitchReport::Theme(Ok(ThemeName::CatppuccinFrappe)));
    assert_eq!(
        stored.as_deref(),
        Some("catppuccin-frappe"),
        "the preference file holds the canonical name"
    );
    Ok(())
}

/// WHEN the row names a theme the render layer does not resolve, THEN the row
/// states the reason and nothing is persisted: a refused apply is never silent.
#[test]
fn test_mode_theme_refuses_a_name_no_theme_answers() -> Result<()> {
    // -- Exec
    let (report, stored) = applied("refused", "midnight")?;

    // -- Check
    let SwitchReport::Theme(Err(reason)) = report else {
        return Err(format!("the answer should be a refusal: {report:?}").into());
    };
    assert!(
        reason.contains("midnight"),
        "the reason names the row: {reason}"
    );
    assert_eq!(stored, None, "a refused apply writes no preference");
    Ok(())
}

// endregion:    --- Tests
