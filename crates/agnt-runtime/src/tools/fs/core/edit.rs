//! Planning and applying an edit to a file's text: the search_replace form.

use std::fs;
use std::path::Path;

use regex::Regex;

use super::support::{atomic_overwrite, split_lines_preserving_terminators, version_token};
use super::types::{
    EditMatchMode, EditOccurrence, EditOperation, EditPlan, EditSummary, MutateError,
};

/// Apply the search_replace form: run the search against the file as it is now,
/// splice, and write atomically.
///
/// The search is the guard. A file that changed such that the search no longer
/// matches refuses the write, and the answer is a no-op summary rather than an
/// error: the caller reads the file it just observed to say why.
pub fn apply_search_replace_edit(
    path: &Path,
    operation: &EditOperation,
) -> Result<EditSummary, MutateError> {
    let current_content = fs::read_to_string(path)?;
    let current_version = version_token(&current_content);
    let (new_content, replacements) = compute_edit_result(&current_content, operation)?;
    let would_change = replacements > 0 && new_content != current_content;

    if !would_change {
        return Ok(EditSummary {
            replacements,
            wrote: false,
            changed: false,
            noop: true,
            conflict: false,
            expected_version: String::new(),
            previous_version: current_version.clone(),
            new_version: current_version,
        });
    }

    atomic_overwrite(path, new_content.as_bytes())?;

    Ok(EditSummary {
        replacements,
        wrote: true,
        changed: true,
        noop: false,
        conflict: false,
        expected_version: String::new(),
        previous_version: current_version,
        new_version: version_token(&new_content),
    })
}

pub fn plan_search_replace_edit(
    path: &Path,
    operation: &EditOperation,
) -> Result<EditPlan, MutateError> {
    let current_content = fs::read_to_string(path)?;
    plan_search_replace_from_content(&current_content, operation)
}

pub fn plan_search_replace_from_content(
    content: &str,
    operation: &EditOperation,
) -> Result<EditPlan, MutateError> {
    let current_version = version_token(content);
    let previous_lines = split_lines_preserving_terminators(content).len();
    let previous_bytes = content.len();

    let (new_content, replacements) = compute_edit_result(content, operation)?;
    let new_lines = split_lines_preserving_terminators(&new_content).len();
    let new_bytes = new_content.len();
    let would_change = new_content != content;

    Ok(EditPlan {
        replacements,
        would_change,
        noop: !would_change,
        conflict: false,
        expected_version: String::new(),
        previous_version: current_version.clone(),
        new_version: if would_change {
            version_token(&new_content)
        } else {
            current_version
        },
        previous_bytes,
        new_bytes,
        previous_lines,
        new_lines,
        previous_content: content.to_string(),
        new_content,
    })
}

fn compile_regex(pattern: &str) -> Result<Regex, MutateError> {
    Regex::new(pattern).map_err(|error| MutateError::InvalidRegexPattern {
        pattern: pattern.to_string(),
        message: error.to_string(),
    })
}

fn compute_edit_result(
    content: &str,
    operation: &EditOperation,
) -> Result<(String, usize), MutateError> {
    match (operation.match_mode, operation.occurrence) {
        (EditMatchMode::Literal, EditOccurrence::First) => {
            if let Some(start) = content.find(&operation.search) {
                let end = start + operation.search.len();
                let mut edited = String::with_capacity(content.len());
                edited.push_str(&content[..start]);
                edited.push_str(&operation.replacement);
                edited.push_str(&content[end..]);
                Ok((edited, 1))
            } else {
                Ok((content.to_string(), 0))
            }
        }
        (EditMatchMode::Literal, EditOccurrence::All) => {
            let replacements = content.matches(&operation.search).count();
            if replacements == 0 {
                Ok((content.to_string(), 0))
            } else {
                Ok((
                    content.replace(&operation.search, &operation.replacement),
                    replacements,
                ))
            }
        }
        (EditMatchMode::Regex, EditOccurrence::First) => {
            let regex = compile_regex(&operation.search)?;
            if !regex.is_match(content) {
                Ok((content.to_string(), 0))
            } else {
                Ok((
                    regex
                        .replacen(content, 1, &operation.replacement)
                        .into_owned(),
                    1,
                ))
            }
        }
        (EditMatchMode::Regex, EditOccurrence::All) => {
            let regex = compile_regex(&operation.search)?;
            let replacements = regex.find_iter(content).count();
            if replacements == 0 {
                Ok((content.to_string(), 0))
            } else {
                Ok((
                    regex
                        .replace_all(content, &operation.replacement)
                        .into_owned(),
                    replacements,
                ))
            }
        }
    }
}
