//! The pane's boot chrome: the banner the session opened with.
//!
//! The banner is not a transcript item. The manager never sees it, no pair rule
//! spaces it, and it carries no record: it is the surface's own opening block,
//! painted above the plan, and it owns the one empty row that closes it.

use agnt_render::catalog::RowHead;
use agnt_render::transcript::entry::BannerEntry;
use agnt_render::transcript::ir::ContentLine;
use agnt_render::transcript::render::{FamilyRender, RowContext, RowIR};

// region:    --- Types

/// The banner a session opened with, or nothing when it opened on no logo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct BootChrome {
    banner: Option<BannerEntry>,
}

// endregion: --- Types

// region:    --- BootChrome

impl BootChrome {
    /// Show `text` as the banner: the opening block of the session that just
    /// started.
    pub(crate) fn show(&mut self, text: impl Into<String>) {
        self.banner = Some(BannerEntry { text: text.into() });
    }

    /// Drop the banner: the block belongs to the session that showed it.
    pub(crate) fn clear(&mut self) {
        self.banner = None;
    }

    /// The rows the chrome occupies above the plan at `ctx`: the banner's own rows
    /// and the one empty row the block closes on.
    ///
    /// The empty row is the block's own. The plan's first row stands clear of the
    /// logo because this row said so, and no transcript rule owes it a row.
    pub(crate) fn rows(&self, ctx: &RowContext) -> Vec<RowIR> {
        let Some(banner) = self.banner.as_ref() else {
            return Vec::new();
        };
        let mut rows = banner.rows(ctx);
        rows.push(RowIR {
            lane: None,
            head: RowHead::none(),
            line: ContentLine::default(),
            wrapped: false,
        });
        rows
    }
}

// endregion: --- BootChrome
