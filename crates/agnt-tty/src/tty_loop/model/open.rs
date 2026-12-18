//! The pools the loop opens, and the palette the draft drives.
//!
//! A picker or the launcher takes the composer's place and the keys; the draft is not
//! these transitions' to touch, except through the palette, which is the draft's own.

// region:    --- Modules

use crate::tty_loop::selector::SelectorKind;

use super::LoopModel;

// endregion: --- Modules

// region:    --- Methods

impl LoopModel {
    /// Open the launcher: the palette's action rows, the surface `Ctrl-P` owns.
    ///
    /// The launcher's query is its own, so the draft the line holds stays where it is and
    /// returns untouched when the block closes. Only a press no open surface claims reaches
    /// this arm: the gate, a panel, and an open selector each answer `Ctrl-P` first.
    pub(super) fn open_launcher(&mut self) {
        self.selector = Some(self.pools.launcher());
    }

    /// Open the picker `kind` over the pool the catalogs hold.
    ///
    /// The pool takes the composer's place and the keys; the draft is not this transition's
    /// to touch. A line a command consumed left with the row that confirmed it, in
    /// [`Self::choose`], so a pool opened from the launcher comes up over the draft the line
    /// still holds.
    pub(super) fn open(&mut self, kind: SelectorKind) {
        self.selector = Some(self.pools.open(kind));
    }

    /// Keep the palette in step with the draft: open it on the trigger,
    /// re-derive its query while the draft is a command, and close it once the
    /// draft is no command any more.
    pub(super) fn sync_palette(&mut self) {
        if !self.composer.draft().starts_with('/') {
            if self.palette_open() {
                self.selector = None;
            }
            return;
        }
        if !self.palette_open() {
            self.selector = Some(self.pools.open(SelectorKind::Palette));
        }
        let query = self.composer.draft().trim_start_matches('/').to_string();
        if let Some(selector) = &mut self.selector {
            selector.set_query(query);
        }
    }

    /// Whether the palette is the open selector. A picker of any other kind owns
    /// its query and is not the composer's to re-derive.
    pub(super) fn palette_open(&self) -> bool {
        self.selector
            .as_ref()
            .is_some_and(|selector| selector.kind() == SelectorKind::Palette)
    }
}

// endregion: --- Methods
