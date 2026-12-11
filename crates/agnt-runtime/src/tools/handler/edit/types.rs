//! The edit arguments and the operation they resolve to.

use std::path::Path;

use super::super::{ErrorRecord, ToolErrorKind};

#[derive(Debug, serde::Deserialize)]
pub(super) struct EditArgs {
    pub(super) path: String,
    #[serde(default)]
    pub(super) expected_version: Option<String>,
    #[serde(default)]
    pub(super) mode: Option<String>,
    pub(super) operation: EditOperationArgs,
}

#[derive(Debug, serde::Deserialize, Clone)]
pub(super) struct EditOperationArgs {
    #[serde(default)]
    #[serde(rename = "type")]
    pub(super) operation_type: Option<String>,
    #[serde(default)]
    pub(super) search: Option<String>,
    #[serde(default)]
    pub(super) replacement: Option<String>,
    #[serde(default)]
    pub(super) range: Option<String>,
    #[serde(default)]
    pub(super) match_mode: Option<String>,
    #[serde(default)]
    pub(super) occurrence: Option<String>,
    #[serde(default)]
    pub(super) content: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) enum ResolvedEditOperation {
    SearchReplace(crate::tools::fs::core::EditOperation),
    Create {
        content: String,
    },
    Range {
        range: crate::tools::fs::core::LineRange,
        replacement: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditToolMode {
    Preview,
    Apply,
}

impl EditToolMode {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Preview => "preview",
            Self::Apply => "apply",
        }
    }
}

pub(super) fn parse_edit_match_mode(
    value: Option<&str>,
) -> Result<crate::tools::fs::core::EditMatchMode, ErrorRecord> {
    match value.unwrap_or("literal") {
        "literal" => Ok(crate::tools::fs::core::EditMatchMode::Literal),
        "regex" => Ok(crate::tools::fs::core::EditMatchMode::Regex),
        other => Err(ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!("Invalid edit.match_mode '{other}': expected 'literal' or 'regex'"),
        )),
    }
}

pub(super) fn parse_edit_occurrence(
    value: Option<&str>,
) -> Result<crate::tools::fs::core::EditOccurrence, ErrorRecord> {
    match value.unwrap_or("first") {
        "first" => Ok(crate::tools::fs::core::EditOccurrence::First),
        "all" => Ok(crate::tools::fs::core::EditOccurrence::All),
        other => Err(ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!("Invalid edit.occurrence '{other}': expected 'first' or 'all'"),
        )),
    }
}

/// Parse the `range` argument: `"X-Y"`, digits only, with spaces allowed around
/// the dash. The numbers are 1-based and inclusive; whether they name lines the
/// file has is the plan's question, and its error states the total.
pub(super) fn parse_line_range(
    value: &str,
    path: &Path,
) -> Result<crate::tools::fs::core::LineRange, ErrorRecord> {
    let parsed = value.split_once('-').and_then(|(start, end)| {
        let start = start.trim().parse::<usize>().ok()?;
        let end = end.trim().parse::<usize>().ok()?;
        Some(crate::tools::fs::core::LineRange { start, end })
    });

    parsed.ok_or_else(|| {
        ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!(
                "Invalid edit.operation.range '{value}': expected 'X-Y' with 1-based line \
                 numbers (digits only, spaces around the dash allowed){}",
                total_lines_note(path)
            ),
        )
    })
}

/// The sentence a range argument error carries when the file can be counted.
fn total_lines_note(path: &Path) -> String {
    match std::fs::read_to_string(path) {
        Ok(content) => format!(
            "; the file has {} lines",
            crate::tools::fs::core::split_lines_preserving_terminators(&content).len()
        ),
        Err(_) => String::new(),
    }
}

pub fn parse_edit_mode(value: Option<&str>) -> Result<EditToolMode, ErrorRecord> {
    match value.unwrap_or("apply") {
        "preview" => Ok(EditToolMode::Preview),
        "apply" => Ok(EditToolMode::Apply),
        other => Err(ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!("Invalid edit.mode '{other}': expected 'preview' or 'apply'"),
        )),
    }
}
