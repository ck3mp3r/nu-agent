use agnt_media::{MediaKind, MediaType};
use serde_json::Value as JsonValue;
use std::path::Path;

use super::builtin_tool::{BlockingTool, CancelProbe};
use super::{ErrorRecord, ToolErrorKind};
use crate::tools::fs::core::{numbered_lines, split_lines_preserving_terminators};
use crate::types::{ToolOutput, ToolResultContent};

#[derive(Debug, serde::Deserialize)]
struct ReadArgs {
    path: String,
    #[serde(default)]
    offset: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

pub struct ReadTool;

impl BlockingTool for ReadTool {
    const NAME: &'static str = "read";

    fn run(args: &JsonValue, cwd: &Path, _stop: &CancelProbe) -> Result<ToolOutput, ErrorRecord> {
        let args: ReadArgs = serde_json::from_value(args.clone()).map_err(|e| {
            ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                format!("Invalid read arguments: {e}"),
            )
        })?;

        if args.offset == Some(0) {
            return Err(ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                "Invalid read arguments: offset must be 1 or greater (line numbers are 1-based); omit offset to start at the first line",
            ));
        }

        let resolved_path = super::resolve_fs_path(&args.path, cwd);

        use crate::tools::fs::core::{ReadRequest, read_file};
        let response = read_file(
            &resolved_path,
            ReadRequest {
                offset: args.offset,
                limit: args.limit,
            },
        )
        .map_err(|e| ErrorRecord::new(ToolErrorKind::Other, format!("read failed: {e}")))?;

        let answer = match response.kind {
            MediaKind::Text => ToolOutput::json(serde_json::json!({
                "path": args.path,
                "content": response.content.unwrap_or_default(),
                "total_lines": response.total_lines.unwrap_or_default(),
                "offset": response.offset,
                "limit": response.limit,
                "version": response.version.unwrap_or_default(),
            })),
            MediaKind::Image => {
                let json = serde_json::json!({
                    "path": args.path,
                    "kind": "image",
                    "width": response.width.unwrap_or_default(),
                    "height": response.height.unwrap_or_default(),
                    "bytes": response.bytes.unwrap_or_default(),
                    "media_type": response
                        .media_type
                        .map(media_type_label)
                        .unwrap_or_default(),
                });
                let mut blocks = vec![ToolResultContent::json(json)];
                if let Some(bytes) = response.image {
                    let media_type = response.media_type.map(super::image_emit::rig_media_type);
                    blocks.push(ToolResultContent::image_raw(bytes, media_type, None));
                }
                ToolOutput::content(blocks)
                    .map_err(|e| ErrorRecord::new(ToolErrorKind::Other, e.to_string()))?
            }
            MediaKind::Unsupported => ToolOutput::json(serde_json::json!({
                "path": args.path,
                "kind": "unsupported",
                "reason": response.reason.unwrap_or_default(),
            })),
        };
        Ok(answer)
    }

    /// The call's face answers by content kind.
    ///
    /// A text window is the window header — the path, the shown line range,
    /// the file's total lines, and the token of the window shown — then a blank
    /// line and the content it read, each line numbered from the window's first
    /// line. Line numbers are 1-based: the window runs from the offset to the
    /// offset plus the lines shown, less one. An empty window names its cause in
    /// place of the range. An image is one line naming the path, the format, the
    /// pixel size and the byte count. A refusal is one line naming the path and
    /// the reason.
    ///
    /// The payload is read by parsing it, never by searching its text. Any shape
    /// the handler never produces falls back to the blocks' own face.
    fn model_face(content: &[ToolResultContent]) -> String {
        let Some(payload) = read_shape(content) else {
            return crate::tools::limits::blocks_face(content).unwrap_or_default();
        };
        match payload {
            ReadPayload::Text(text) => text.face(),
            ReadPayload::Image(image) => image.face(),
            ReadPayload::Unsupported(unsupported) => unsupported.face(),
        }
    }
}

// region:    --- Support

/// The read answer's payload: the three shapes the handler produces, told apart
/// by the `kind` the block carries, or by its absence for a text window.
#[derive(Debug)]
enum ReadPayload {
    Text(TextPayload),
    Image(ImagePayload),
    Unsupported(UnsupportedPayload),
}

/// A text window's payload: the path the caller asked for, the window it holds,
/// the token that guards that window, and the file's total line count.
#[derive(Debug, serde::Deserialize)]
struct TextPayload {
    path: String,
    content: String,
    total_lines: usize,
    version: String,
    #[serde(default)]
    offset: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

/// An image answer's payload: the path, the header's pixel size, the file's byte
/// length and the format name.
#[derive(Debug, serde::Deserialize)]
struct ImagePayload {
    path: String,
    width: u32,
    height: u32,
    bytes: u64,
    media_type: String,
}

/// A refusal's payload: the path and why the bytes are neither text nor a
/// readable image.
#[derive(Debug, serde::Deserialize)]
struct UnsupportedPayload {
    path: String,
    reason: String,
}

impl TextPayload {
    /// The face of a text window: its header then its numbered lines, or the
    /// cause when the window showed none.
    fn face(&self) -> String {
        let lines = split_lines_preserving_terminators(&self.content);
        let first = self.offset.unwrap_or(1);
        if lines.is_empty() {
            return self.empty_window_face(first);
        }
        let last = first.saturating_add(lines.len() - 1);
        let header = format!(
            "{}: lines {first}..{last} of {} (version {})",
            self.path, self.total_lines, self.version
        );
        format!("{header}\n\n{}", numbered_lines(&lines, first))
    }

    /// The face of a window that showed no line: the cause, checked in the order
    /// the causes can be told apart.
    fn empty_window_face(&self, first: usize) -> String {
        let total = self.total_lines;
        let cause = if self.offset.is_some_and(|offset| offset > total) {
            format!("offset {first} is past end of file (has {total} lines)")
        } else if self.limit == Some(0) {
            format!("limit 0 requested (has {total} lines)")
        } else if total == 0 {
            "the file is empty".to_string()
        } else {
            return format!("{}: 0 lines shown of {total}", self.path);
        };
        format!("{}: 0 lines shown: {cause}", self.path)
    }
}

impl ImagePayload {
    /// The face of an image answer: one line naming the path, the format, the
    /// pixel size and the byte count.
    fn face(&self) -> String {
        format!(
            "{}: image {} {}x{} ({} bytes)",
            self.path, self.media_type, self.width, self.height, self.bytes
        )
    }
}

impl UnsupportedPayload {
    /// The face of a refusal: one line naming the path and the reason, with no
    /// line count.
    fn face(&self) -> String {
        format!("{}: unsupported: {}", self.path, self.reason)
    }
}

/// The wire name of an image format.
fn media_type_label(media_type: MediaType) -> &'static str {
    match media_type {
        MediaType::Png => "png",
        MediaType::Jpeg => "jpeg",
        MediaType::Gif => "gif",
        MediaType::Webp => "webp",
    }
}

/// Parse the one JSON block into the answer shape its `kind` names; a block
/// with no `kind` is a text window, and any other shape is `None`.
///
/// An image answer carries its JSON block first and its image blocks after it,
/// so the parse reads the first block and requires the rest to be images.
fn read_shape(content: &[ToolResultContent]) -> Option<ReadPayload> {
    let [first, rest @ ..] = content else {
        return None;
    };
    let ToolResultContent::Json { value } = first else {
        return None;
    };
    if !rest
        .iter()
        .all(|block| matches!(block, ToolResultContent::Image(_)))
    {
        return None;
    }
    match value.get("kind") {
        None => serde_json::from_value(value.clone())
            .ok()
            .map(ReadPayload::Text),
        Some(JsonValue::String(kind)) if kind == "image" => serde_json::from_value(value.clone())
            .ok()
            .map(ReadPayload::Image),
        Some(JsonValue::String(kind)) if kind == "unsupported" => {
            serde_json::from_value(value.clone())
                .ok()
                .map(ReadPayload::Unsupported)
        }
        Some(_) => None,
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/tools/handler/read/support.rs"]
mod read_support;

#[cfg(test)]
#[path = "../../../test/tools/handler/read/execute.rs"]
mod execute_test;

#[cfg(test)]
#[path = "../../../test/tools/handler/read/face.rs"]
mod face_test;

// endregion: --- Tests
