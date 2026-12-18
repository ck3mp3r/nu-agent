//! Wrap-budget utilities shared by the transcript widgets and the visual-row
//! accounting in [`TranscriptStore`].
//!
//! The widgets derive their wrap budget from
//! [`content_wrap_width`], and the height index measures those same widgets, so
//! the measured row count and the painted row count agree by construction.

/// Effective wrap budget for a ContentLine's text given the pane width, whether
/// a status indicator is rendered on row 0, and the block's lane prefix width
/// ([`crate::tui_renderer::lane_prefix_width`]). Both the renderer and the
/// visual-row accounting derive their wrap width from this so row counts agree
/// by construction: the prefix and the indicator occupy columns on row 0, and
/// the right margin stays clear, so the content budget must shrink by all three
/// or the row overflows the pane and ratatui re-wraps it into an extra visual
/// row the accounting misses.
pub fn content_wrap_width(width: usize, has_status: bool, prefix_width: usize) -> usize {
    agnt_render::catalog::content_wrap_width(width, has_status, prefix_width)
}
