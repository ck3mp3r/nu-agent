//! Reading a window of a file, with the token that guards that window.

use std::fs;
use std::io;
use std::path::Path;

use super::support::{split_lines_preserving_terminators, version_token};
use super::types::{ReadRequest, ReadResponse};

pub fn read_file(path: &Path, request: ReadRequest) -> io::Result<ReadResponse> {
    let full_content = fs::read_to_string(path)?;
    let lines = split_lines_preserving_terminators(&full_content);
    let total_lines = lines.len();
    let start = request.offset.unwrap_or(1).saturating_sub(1);

    let content = match (request.offset, request.limit) {
        (Some(_), Some(limit)) => lines
            .iter()
            .skip(start)
            .take(limit)
            .copied()
            .collect::<String>(),
        (Some(_), None) => lines.iter().skip(start).copied().collect::<String>(),
        (None, Some(limit)) => lines.iter().take(limit).copied().collect::<String>(),
        (None, None) => full_content,
    };
    let version = version_token(&content);

    Ok(ReadResponse {
        content,
        total_lines,
        offset: request.offset,
        limit: request.limit,
        version,
    })
}
