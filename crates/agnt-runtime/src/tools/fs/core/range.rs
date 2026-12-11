//! Planning and applying the line-range form: replace lines X–Y, guarded by the
//! token of exactly those lines.

use std::fs;
use std::path::Path;

use super::support::{
    atomic_overwrite, numbered_lines, split_lines_preserving_terminators, version_token,
};
use super::types::{EditPlan, EditSummary, LineRange, MutateError};

/// Plan the replacement of lines `range` with `replacement`.
///
/// The guard is the token of exactly those current lines: it must equal
/// `expected_version`, which is the `version` a read returned for the same
/// window. A mismatch is an error, and its message carries the current lines
/// with their numbers, so the caller reconciles without reading again.
pub fn plan_line_range_edit(
    path: &Path,
    expected_version: Option<&str>,
    range: LineRange,
    replacement: &str,
) -> Result<EditPlan, MutateError> {
    let expected = expected_version.ok_or(MutateError::MissingExpectedVersion)?;
    let current_content = fs::read_to_string(path)?;
    let lines = split_lines_preserving_terminators(&current_content);
    let window = window_lines(&lines, range)?;
    let window_text: String = window.iter().copied().collect();
    let current_version = version_token(&window_text);

    if current_version != expected {
        return Err(MutateError::RangeConflict {
            start: range.start,
            end: range.end,
            expected_version: expected.to_string(),
            current_version,
            numbered_lines: numbered_lines(window, range.start),
        });
    }

    let previous_lines = lines.len();
    let new_window = window_replacement(replacement, range.end < previous_lines);
    let prefix: String = lines[..range.start - 1].iter().copied().collect();
    let suffix: String = lines[range.end..].iter().copied().collect();
    let new_content = format!("{prefix}{new_window}{suffix}");
    let new_lines = split_lines_preserving_terminators(&new_content).len();
    let would_change = new_content != current_content;

    Ok(EditPlan {
        replacements: 1,
        would_change,
        noop: !would_change,
        conflict: false,
        expected_version: expected.to_string(),
        previous_version: current_version.clone(),
        new_version: if would_change {
            version_token(&new_window)
        } else {
            current_version
        },
        previous_bytes: current_content.len(),
        new_bytes: new_content.len(),
        previous_lines,
        new_lines,
        previous_content: current_content,
        new_content,
    })
}

/// Apply a plan for lines `range`, after re-checking its guard against the file
/// as it is now.
///
/// The window can change between the plan and the write. The write happens only
/// when the token of the current lines still equals the plan's expected token;
/// otherwise the call is refused with the current numbered lines, and the file is
/// left as it stands.
pub fn apply_line_range_edit(
    path: &Path,
    range: LineRange,
    plan: &EditPlan,
) -> Result<EditSummary, MutateError> {
    let current_content = fs::read_to_string(path)?;
    let lines = split_lines_preserving_terminators(&current_content);
    let window = window_lines(&lines, range)?;
    let window_text: String = window.iter().copied().collect();
    let current_version = version_token(&window_text);

    if current_version != plan.expected_version {
        return Err(MutateError::RangeConflict {
            start: range.start,
            end: range.end,
            expected_version: plan.expected_version.clone(),
            current_version,
            numbered_lines: numbered_lines(window, range.start),
        });
    }

    if !plan.would_change {
        return Ok(EditSummary {
            replacements: plan.replacements,
            wrote: false,
            changed: false,
            noop: true,
            conflict: false,
            expected_version: plan.expected_version.clone(),
            previous_version: plan.previous_version.clone(),
            new_version: plan.new_version.clone(),
        });
    }

    atomic_overwrite(path, plan.new_content.as_bytes())?;

    Ok(EditSummary {
        replacements: plan.replacements,
        wrote: true,
        changed: true,
        noop: false,
        conflict: false,
        expected_version: plan.expected_version.clone(),
        previous_version: plan.previous_version.clone(),
        new_version: plan.new_version.clone(),
    })
}

// region:    --- Support

/// The lines `range` names, or the error that states why no such lines exist.
fn window_lines<'a>(lines: &'a [&'a str], range: LineRange) -> Result<&'a [&'a str], MutateError> {
    let total_lines = lines.len();
    let fits = range.start >= 1 && range.start <= range.end && range.end <= total_lines;
    if !fits {
        return Err(MutateError::InvalidLineRange {
            start: range.start,
            end: range.end,
            total_lines,
        });
    }

    Ok(&lines[range.start - 1..range.end])
}

/// The text the range becomes: the caller's replacement, carrying the terminator
/// its neighbours expect. A replacement that leaves lines after it must end with
/// a line terminator, or those lines would join its last line. An empty
/// replacement stays empty: it deletes the range.
fn window_replacement(replacement: &str, has_following_lines: bool) -> String {
    if !replacement.is_empty() && has_following_lines && !replacement.ends_with('\n') {
        return format!("{replacement}\n");
    }

    replacement.to_string()
}

// endregion: --- Support
