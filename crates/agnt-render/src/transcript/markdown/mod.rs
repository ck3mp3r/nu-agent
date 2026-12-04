mod code_blocks;
mod projector;
mod render;
mod sanitize;
mod unified;

#[cfg(test)]
#[path = "../../../test/transcript/markdown/test.rs"]
mod test;

/// The section projections the display's own render composes: a backend draws a
/// `Display`, never a section.
pub(crate) use render::{project_code_block_lines, project_diff_lines, project_verbatim_lines};
pub use render::{
    project_markdown_to_lines, rendered_line_to_plain_text, unwrap_single_fenced_block,
};
pub use unified::render_markdown_lines;
