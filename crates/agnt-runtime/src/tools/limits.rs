use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::types::{ToolExecutionError, ToolOutput, ToolResultContent};

/// Maximum byte length of a tool result returned to the LLM before truncation.
/// No provider documents a per-result limit; this guards against total request body
/// size causing gateway rejections. Reference: opencode uses 50 KB, goose ~195 KB.
/// Kept as a reference constant and for use in tests; the runtime default is 20_000.
pub const MAX_TOOL_OUTPUT_BYTES: usize = 50_000;

/// Maximum byte size of one line in a spill file: the JSON-encoded chunk plus
/// its surrounding quotes, excluding the line terminator. Chunk boundaries fall
/// on UTF-8 character boundaries, so JSON-parsing every line and joining the
/// parsed strings in order reconstructs the original output byte for byte.
/// Crate-private: the ARCH-6 census fails a `pub` item with no consumer outside
/// agnt-runtime, and no crate outside consumes this constant.
const SPILL_CHUNK_BYTES: usize = 1000;

/// Maximum age of a spill file before a prune run deletes it, in seconds.
/// The age comes from the millisecond timestamp embedded in the filename, so
/// pruning needs no stat syscall. Crate-private for the same ARCH-6 reason.
const SPILL_MAX_AGE_SECS: u64 = 86_400;

/// Grace floor for the count cap, in seconds: a count-cap deletion never
/// touches a spill file younger than this. The temp directory is shared
/// across nu-agent processes, so a burst could otherwise delete another
/// agent's unread spill mid-recovery. An excess young file waits for a
/// later prune run instead of a hard cap at delete time.
const SPILL_GRACE_SECS: u64 = 3_600;

/// Maximum number of spill files kept after age pruning. Files beyond this
/// count are deleted oldest-first, bounded by [`SPILL_GRACE_SECS`].
const SPILL_MAX_FILES: usize = 64;

/// If `output` exceeds `max_bytes`, writes the full content to a temp file as
/// one JSON-encoded string chunk per line (see `SPILL_CHUNK_BYTES`) and
/// returns the first `max_bytes` bytes (at a valid UTF-8 char boundary) plus a
/// message telling the LLM the file path and how to recover the full output:
/// read the file in line windows, JSON-parse each line, and join the parsed
/// strings in order. Otherwise returns `output` unchanged.
///
/// Special case: if `max_bytes == 0`, truncation is disabled and `output` is
/// returned unchanged.
pub fn truncate_tool_output(output: String, max_bytes: usize) -> String {
    if max_bytes == 0 {
        return output;
    }

    let original_len = output.len();
    if original_len <= max_bytes {
        return output;
    }

    // Find the largest valid UTF-8 char boundary at or before max_bytes.
    let boundary = output.floor_char_boundary(max_bytes);
    let truncated_prefix = &output[..boundary];

    // Write full content to a uniquely-named temp file.
    // Combine a millisecond timestamp with a random 32-bit value to avoid
    // collisions when multiple tools complete within the same millisecond.
    let timestamp_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let random_suffix: u32 = rand::random();
    let file_name = format!("nu-agent-tool-output-{timestamp_ms}-{random_suffix:08x}.txt");
    let file_path = std::env::temp_dir().join(&file_name);

    let saved = spill_file_body(&output)
        .ok()
        .map(|body| std::fs::write(&file_path, body).is_ok());

    let suffix = match saved {
        Some(true) => {
            log::warn!(
                "Tool output truncated: original={}b limit={}b saved_to={:?}",
                original_len,
                max_bytes,
                file_path
            );
            // Hygiene: the temp dir is shared, so every successful write
            // prunes old and excess spills. Best-effort: it never changes
            // the message returned below.
            prune_spill_files(&std::env::temp_dir(), SystemTime::now());
            let path_str = file_path.display();
            format!(
                "\n[output truncated: {original_len} bytes total, showing first {max_bytes} bytes. \
Full output saved to: {path_str}. \
Use the `read` tool with offset and limit parameters to read the file in windows. \
The file holds one JSON-encoded string per line. \
To reconstruct the full output, JSON-parse each line and join the parsed strings in order.]"
            )
        }
        _ => {
            log::warn!(
                "Tool output truncated, temp file write failed: original={}b limit={}b",
                original_len,
                max_bytes
            );
            format!(
                "\n[output truncated: {original_len} bytes total, showing first {max_bytes} bytes. \
Full output could not be saved.]"
            )
        }
    };

    format!("{truncated_prefix}{suffix}")
}

/// If `content`'s model-visible face exceeds `max_bytes`, returns one text
/// block holding the first `max_bytes` bytes of that face plus the recovery
/// note [`truncate_tool_output`] writes, followed by every image block the
/// content holds, unchanged and in order; otherwise returns the blocks
/// unchanged.
///
/// The face is what a record reader sees: text blocks joined `"\n"` and each
/// JSON block as its serialized value. The size sums those faces alone: an
/// image block counts 0, because the image caps bound it and
/// [`agnt_media::fit`](crate::tools::handler::builtin_tool) resizes it. A
/// truncation therefore never drops an image and never turns one into text.
///
/// Special cases: `max_bytes == 0` disables truncation, and an empty block list
/// keeps [`ToolOutput::content`]'s rejection — a tool output needs at least one
/// block.
pub(crate) fn truncate_tool_output_blocks(
    content: &[ToolResultContent],
    max_bytes: usize,
) -> core::result::Result<ToolOutput, ToolExecutionError> {
    if content.is_empty() || max_bytes == 0 {
        return ToolOutput::content(content.to_vec());
    }

    let size: usize = content.iter().map(block_face_len).sum();
    if size <= max_bytes {
        return ToolOutput::content(content.to_vec());
    }

    let face = blocks_face(content).unwrap_or_default();
    let mut blocks = vec![ToolResultContent::text(truncate_tool_output(
        face, max_bytes,
    ))];
    blocks.extend(
        content
            .iter()
            .filter(|block| matches!(block, ToolResultContent::Image(_)))
            .cloned(),
    );
    ToolOutput::content(blocks)
}

/// The model-visible text face of a block list: each block's face, joined in
/// order with `"\n"`; `None` when no block carries text.
///
/// One derivation for every reader of the face — the settle site that stores a
/// live tool result, the replay that folds a stored one, and the truncation
/// that measures it — so the live record face and the replayed face cannot
/// disagree.
pub(crate) fn blocks_face(content: &[ToolResultContent]) -> Option<String> {
    let parts: Vec<String> = content.iter().filter_map(block_face).collect();
    (!parts.is_empty()).then(|| parts.join("\n"))
}

// region:    --- Support

/// The byte length one content block counts against the text budget: a text or
/// JSON block measures its model-visible face, and an image block counts 0 — it
/// carries no text face, and the image caps bound it.
fn block_face_len(block: &ToolResultContent) -> usize {
    match block {
        ToolResultContent::Text(text) => text.text.len(),
        ToolResultContent::Json { value } => value.to_string().len(),
        ToolResultContent::Image(_) => 0,
    }
}

/// One content block's model-visible face. An image carries no text, so it
/// contributes none.
fn block_face(block: &ToolResultContent) -> Option<String> {
    match block {
        ToolResultContent::Text(text) => Some(text.text.clone()),
        ToolResultContent::Json { value } => Some(value.to_string()),
        ToolResultContent::Image(_) => None,
    }
}

/// Delete spill files in `dir` that are past [`SPILL_MAX_AGE_SECS`], then,
/// while more than [`SPILL_MAX_FILES`] remain, delete the oldest files that
/// are at least [`SPILL_GRACE_SECS`] old. Files inside the grace floor stop
/// the count-cap run: sorted oldest-first, every file after one inside the
/// window is younger, so the excess young files wait for a later prune run.
/// Best-effort: per-file deletion errors log at debug level and never
/// propagate. `dir` and `now` are parameters so tests inject the directory
/// and the clock.
fn prune_spill_files(dir: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    // Collect only files that match the spill filename grammar; anything
    // else in the directory is left alone.
    let mut spills: Vec<(std::path::PathBuf, SystemTime)> = Vec::new();
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(millis) = parse_spill_file_name(name) else {
            continue;
        };
        let stamped = SystemTime::UNIX_EPOCH + Duration::from_millis(millis);
        spills.push((entry.path(), stamped));
    }

    // Age cap: delete files older than SPILL_MAX_AGE_SECS, independent of
    // the count. A timestamp after `now` (clock skew) yields an error age and
    // is kept.
    let mut kept: Vec<(std::path::PathBuf, SystemTime)> = Vec::new();
    for (path, stamped) in spills {
        let past_age = now
            .duration_since(stamped)
            .is_ok_and(|age| age >= Duration::from_secs(SPILL_MAX_AGE_SECS));
        if past_age {
            remove_spill_file(&path);
        } else {
            kept.push((path, stamped));
        }
    }

    // Count cap: oldest-first, never inside the grace floor. A failed
    // deletion keeps its file counted, so the run moves on to the next one.
    if kept.len() > SPILL_MAX_FILES {
        kept.sort_by_key(|(_, stamped)| *stamped);
        let mut excess = kept.len() - SPILL_MAX_FILES;
        for (path, stamped) in &kept {
            if excess == 0 {
                break;
            }
            let within_grace = now
                .duration_since(*stamped)
                .is_ok_and(|age| age < Duration::from_secs(SPILL_GRACE_SECS));
            if within_grace {
                break;
            }
            if remove_spill_file(path) {
                excess -= 1;
            }
        }
    }
}

/// Parse the spill filename grammar
/// `nu-agent-tool-output-{millis}-{8 lowercase hex}.txt` and return the
/// embedded millisecond timestamp. Names outside the grammar return `None` so
/// prune never touches files it does not own.
fn parse_spill_file_name(name: &str) -> Option<u64> {
    let mut parts = name.split('-');
    let prefix_ok = parts.next() == Some("nu")
        && parts.next() == Some("agent")
        && parts.next() == Some("tool")
        && parts.next() == Some("output");
    if !prefix_ok {
        return None;
    }
    let millis = parts.next()?;
    let suffix = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    if millis.is_empty() || !millis.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let millis: u64 = millis.parse().ok()?;
    // The last dash-separated part carries the extension: "{hex}.txt".
    let mut suffix_parts = suffix.split('.');
    let hex = suffix_parts.next()?;
    if suffix_parts.next() != Some("txt") || suffix_parts.next().is_some() {
        return None;
    }
    let hex_ok = hex.len() == 8
        && hex
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c));
    if !hex_ok {
        return None;
    }
    Some(millis)
}

/// Best-effort spill deletion: log at debug level, return whether the file
/// is gone.
fn remove_spill_file(path: &Path) -> bool {
    match std::fs::remove_file(path) {
        Ok(()) => true,
        Err(err) => {
            log::debug!("spill prune: failed to remove {path:?}: {err}");
            false
        }
    }
}

/// Build the spill-file body: `output` split into chunks whose JSON encoding
/// (quotes included) fits in [`SPILL_CHUNK_BYTES`], one encoded chunk per line.
/// Chunk boundaries fall on UTF-8 character boundaries, so parsing every line
/// and joining in order reconstructs `output` byte for byte.
fn spill_file_body(output: &str) -> core::result::Result<String, serde_json::Error> {
    // Each line reserves two bytes for the JSON quotes around the chunk.
    const QUOTE_BYTES: usize = 2;

    let mut body = String::new();
    let mut start = 0;
    while start < output.len() {
        let mut payload_bytes = 0;
        let mut end = start;
        for (idx, c) in output[start..].char_indices() {
            // Encode the single character to measure its exact payload size
            // under serde_json's escaping rules. Encoding a char never fails;
            // the fallback accepts the character so the loop always progresses.
            let encoded_len = serde_json::to_string(&c).map_or(0, |s| s.len() - 2);
            if payload_bytes + encoded_len + QUOTE_BYTES > SPILL_CHUNK_BYTES {
                break;
            }
            payload_bytes += encoded_len;
            end = start + idx + c.len_utf8();
        }
        body.push_str(&serde_json::to_string(&output[start..end])?);
        body.push('\n');
        start = end;
    }
    Ok(body)
}

// endregion: --- Support

#[cfg(test)]
#[path = "../../test/tools/limits.rs"]
mod limits_test;

#[cfg(test)]
#[path = "../../test/tools/limits/prune.rs"]
mod prune_test;
