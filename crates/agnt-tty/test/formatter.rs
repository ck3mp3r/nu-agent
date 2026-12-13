//! The tool detail view: what hangs below the call row, per verbosity. The row
//! itself is the shared projection's and is passed in, never rebuilt here.

use crate::formatter::ToolEndView;
use crate::policy::Verbosity;

const ROW: &str = "[tool] ✓ gh__list_prs → prs";

/// WHEN the level is the default, THEN the row stands alone and the result
/// block follows it, truncated.
#[test]
fn default_level_shows_the_row_and_the_result_block() {
    let view = ToolEndView {
        row: ROW,
        verbosity: Verbosity::Normal,
        shows_result: true,
        success: true,
        arguments: "{}",
        result: "[]",
        error_kind: None,
        message: None,
    };

    assert_eq!(view.format(), "[tool] ✓ gh__list_prs → prs\n[]");
}

/// WHEN the level is the default and the result is empty, THEN the view is the
/// row alone: no trailing blank line.
#[test]
fn default_level_without_a_result_is_the_row() {
    let view = ToolEndView {
        row: ROW,
        verbosity: Verbosity::Normal,
        shows_result: true,
        success: true,
        arguments: "{}",
        result: "",
        error_kind: None,
        message: None,
    };

    assert_eq!(view.format(), ROW);
}

/// WHEN the level is verbose, THEN the whole result follows the row,
/// untruncated.
#[test]
fn verbose_level_shows_the_full_result() {
    let long_result = "x".repeat(500);
    let view = ToolEndView {
        row: ROW,
        verbosity: Verbosity::Verbose,
        shows_result: true,
        success: true,
        arguments: "{}",
        result: &long_result,
        error_kind: None,
        message: None,
    };

    let formatted = view.format();
    assert!(formatted.starts_with(ROW), "got {formatted:?}");
    assert!(formatted.contains(&long_result), "untruncated at verbose");
    assert!(!formatted.contains("args:"), "no argument dump at verbose");
}

/// WHEN a call failed, THEN its classification and sentence ride the row.
#[test]
fn failure_carries_the_kind_and_sentence_on_the_row() {
    let view = ToolEndView {
        row: "[tool] ✕ k8s__list_pods → pods",
        verbosity: Verbosity::Normal,
        shows_result: true,
        success: false,
        arguments: "{}",
        result: "{}",
        error_kind: Some("permission"),
        message: Some("rbac denied"),
    };

    assert_eq!(
        view.format(),
        "[tool] ✕ k8s__list_pods → pods kind=permission message=rbac denied\n{}"
    );
}

/// WHEN the level is very verbose or trace, THEN the raw arguments follow the
/// row, truncated at that level's limit, and nothing is invented for an empty
/// argument string.
#[test]
fn very_verbose_and_trace_dump_the_arguments_with_truncation() {
    let huge = "x".repeat(20_000);
    let vv = ToolEndView {
        row: ROW,
        verbosity: Verbosity::VeryVerbose,
        shows_result: true,
        success: true,
        arguments: &huge,
        result: "",
        error_kind: None,
        message: None,
    }
    .format();
    let vvv = ToolEndView {
        row: ROW,
        verbosity: Verbosity::Trace,
        shows_result: true,
        success: true,
        arguments: &huge,
        result: "",
        error_kind: None,
        message: None,
    }
    .format();
    let empty = ToolEndView {
        row: ROW,
        verbosity: Verbosity::VeryVerbose,
        shows_result: true,
        success: true,
        arguments: "",
        result: "",
        error_kind: None,
        message: None,
    }
    .format();

    assert!(vv.contains("\nargs:\n"), "got {vv:?}");
    assert!(vv.ends_with('…'), "truncated at the very-verbose limit");
    assert!(
        vv.chars().count() < vvv.chars().count(),
        "trace allows more"
    );
    assert!(vvv.chars().count() < huge.chars().count());
    assert_eq!(empty, ROW, "an empty argument string dumps nothing");
}

/// WHEN the content gate is closed, THEN the result text stays off the row
/// whatever the level says: the surface decided, and the view only honours it.
#[test]
fn closed_gate_keeps_the_result_off_the_row() {
    let view = ToolEndView {
        row: ROW,
        verbosity: Verbosity::Verbose,
        shows_result: false,
        success: true,
        arguments: "{}",
        result: "[]",
        error_kind: None,
        message: None,
    };

    assert_eq!(view.format(), ROW);
}

/// WHEN the level is the default, THEN a long result is truncated with an
/// ellipsis and never exceeds the normal limit.
#[test]
fn default_level_truncates_long_result_output() {
    let long_result = "x".repeat(500);
    let view = ToolEndView {
        row: ROW,
        verbosity: Verbosity::Normal,
        shows_result: true,
        success: true,
        arguments: "{}",
        result: &long_result,
        error_kind: None,
        message: None,
    };

    let lines: Vec<String> = view.format().lines().map(str::to_string).collect();
    assert_eq!(lines.first().map(String::as_str), Some(ROW));
    assert!(lines.get(1).is_some_and(|line| line.ends_with('…')));
    assert!(lines.get(1).is_some_and(|line| line.chars().count() <= 121));
}
