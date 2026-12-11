//! The hints a search_replace miss carries, so the model reconciles without a
//! re-read.

use super::super::{ErrorRecord, ToolErrorKind};
use crate::tools::fs::core::{EditMatchMode, EditOperation, split_lines_preserving_terminators};

/// The error a search_replace that matched nothing answers with.
///
/// The replacement is checked first: when it is already in the file the edit has
/// landed, and the message names the line it landed on. Otherwise a literal miss
/// carries the closest lines, numbered as the read face numbers them. A regex
/// miss keeps the plain sentence: a pattern that matched nothing names no line.
pub(super) fn search_miss_error(
    path: &str,
    operation: &EditOperation,
    content: &str,
) -> ErrorRecord {
    let message = if let Some(line) = replacement_line(content, &operation.replacement) {
        format!(
            "edit no change: the replacement is already present at line {line} — the edit is already applied"
        )
    } else if operation.match_mode == EditMatchMode::Literal
        && let Some(excerpt) = closest_lines_excerpt(content, &operation.search)
    {
        format!("search string not found; closest lines: {excerpt}")
    } else {
        format!("edit no change: search string not found in '{path}'")
    };

    ErrorRecord::new(ToolErrorKind::InvalidArgs, message)
}

/// The 1-based line the replacement first occurs on, when it occurs at all.
fn replacement_line(content: &str, replacement: &str) -> Option<usize> {
    if replacement.is_empty() {
        return None;
    }

    let index = content.find(replacement)?;
    Some(content[..index].matches('\n').count() + 1)
}

/// Up to three lines of `content` that share the most with `search`, numbered in
/// the read face's gutter and joined as one excerpt. A blank line is never a
/// candidate, and neither is a line that shares nothing with the search.
fn closest_lines_excerpt(content: &str, search: &str) -> Option<String> {
    let lines = split_lines_preserving_terminators(content);
    let mut scored: Vec<(usize, usize)> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| (literal_overlap(line, search), index))
        .filter(|(score, _)| *score > 0)
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.truncate(3);
    if scored.is_empty() {
        return None;
    }

    let width = scored
        .iter()
        .map(|(_, index)| index + 1)
        .max()
        .unwrap_or(1)
        .to_string()
        .len();
    let rows: Vec<String> = scored
        .iter()
        .map(|(_, index)| {
            let text = lines[*index].trim_end_matches(['\n', '\r']);
            let number = index + 1;
            format!("{number:>width$}: {text}")
        })
        .collect();

    Some(rows.join(" | "))
}

/// The longest run of characters `line` shares with `search`: how close a line is
/// to the search string. Case-sensitive, as the match itself is.
fn literal_overlap(line: &str, search: &str) -> usize {
    let line: Vec<char> = line.chars().collect();
    let search: Vec<char> = search.chars().collect();
    if line.is_empty() || search.is_empty() {
        return 0;
    }

    let mut best = 0;
    let mut previous = vec![0usize; search.len() + 1];
    let mut current = vec![0usize; search.len() + 1];
    for character in &line {
        for (index, candidate) in search.iter().enumerate() {
            current[index + 1] = if character == candidate {
                previous[index] + 1
            } else {
                0
            };
            best = best.max(current[index + 1]);
        }
        std::mem::swap(&mut previous, &mut current);
        current.fill(0);
    }

    best
}
