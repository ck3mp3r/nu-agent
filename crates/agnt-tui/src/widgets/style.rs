//! The lane and status vocabulary in the TUI's styles.
//!
//! The shared IR names a lane, a status and a surface; these impls resolve those
//! names onto this surface's palette. What a row's gutter wears and what a settled
//! call's glyph wears are the only two the family stream reads back, and both live
//! here so the encoder owns no colour of its own. A lane's *text* ink is not
//! resolved here: both surfaces take it from `RowIR::base_ink`, so the roles that
//! inherit their lane cannot be painted in two different inks.
//!
//! Nor is a gutter's ink invented here. Its head names what it wears — the lane
//! accent and the rail's one dim — and the entry below only translates that answer,
//! so the pane cannot keep a modifier the drawer's ink does not carry.

use agnt_render::catalog::RowHead;
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{Color, Theme};
use ratatui::style::Style;

use super::text::{fg, hint_style};
use crate::view::TuiView;

// region:    --- TuiView

impl TuiView for RowHead {
    /// The ink this row's gutter wears, as the head's compositor answered it: the
    /// role it named, resolved through the one map a span role and a gutter share.
    /// The dim that keeps the rail chrome is part of that answer, so this surface
    /// adds no modifier of its own.
    fn marker_style(&self, theme: &Theme, base: Color) -> Style {
        hint_style(&self.marker_hint, base, theme)
    }
}

impl TuiView for ItemStatus {
    /// The bright status colors, with the cancelled mark carrying the idle
    /// muted style and no crossing.
    fn status_style(&self, theme: &Theme) -> Style {
        match self {
            ItemStatus::InProgress => fg(theme.running),
            ItemStatus::Done => fg(theme.success),
            ItemStatus::Failed => fg(theme.error),
            ItemStatus::Cancelled => fg(theme.idle),
            ItemStatus::Queued | ItemStatus::Unknown => fg(theme.idle),
        }
    }
}

// endregion: --- TuiView
