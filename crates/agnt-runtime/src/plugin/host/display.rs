//! The display context: the two values a plugin's render reads that the session
//! cannot fix at load — the viewport width and the resolved palette.
//!
//! Neither belongs to the configuration: the config is read once and never
//! changes, while both of these change while the session runs. One context is
//! shared by every engine the session builds, so a plugin reading `agent-config`
//! sees the width and the palette the surface is painting with right now.
//!
//! The palette crosses this boundary as opaque data. The surface resolves its own
//! theme and serializes it into a `Value`, so this crate never learns a theme or a
//! palette type — it stores what it was handed and relays it verbatim.

use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, RwLock};

use nu_protocol::{Span, Value};

// region:    --- Types

/// The viewport width and the resolved palette, shared by the session's engines
/// and kept current by the surface.
///
/// A clone is another handle on the same two cells, so the surface that writes and
/// the engines that read never hold separate copies: the surface clones the handle
/// it was given, and every `agent-config` read sees its last write.
#[derive(Clone, Debug)]
pub struct DisplayContext {
    width: Arc<AtomicU16>,
    palette: Arc<RwLock<Value>>,
}

// endregion: --- Types

// region:    --- DisplayContext: Constructors

impl DisplayContext {
    /// A context holding `width` and `palette`.
    pub fn new(width: u16, palette: Value) -> Self {
        Self {
            width: Arc::new(AtomicU16::new(width)),
            palette: Arc::new(RwLock::new(palette)),
        }
    }
}

impl Default for DisplayContext {
    /// A context a surface has published nothing to: no width, no palette. A
    /// surface fills it as its session starts.
    fn default() -> Self {
        Self::new(0, Value::nothing(Span::unknown()))
    }
}

// endregion: --- DisplayContext: Constructors

// region:    --- DisplayContext: Accessors

impl DisplayContext {
    /// The column width the surface last reported.
    ///
    /// Read inside this crate: the `agent-config` bridge answers it, and a
    /// surface publishes rather than reads back.
    pub(crate) fn width(&self) -> u16 {
        self.width.load(Ordering::Relaxed)
    }

    /// The palette the surface last published, as the value it serialized.
    ///
    /// Read inside this crate, for the reason [`Self::width`] states.
    pub(crate) fn palette(&self) -> Value {
        self.palette
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

// endregion: --- DisplayContext: Accessors

// region:    --- DisplayContext: Eq

impl PartialEq for DisplayContext {
    /// Two handles are one publish when they answer the same width and the same
    /// palette. A handle is a view of one cell, so equality is what the cell holds
    /// rather than which `Arc` reaches it.
    fn eq(&self, other: &Self) -> bool {
        self.width() == other.width() && self.palette() == other.palette()
    }
}

// endregion: --- DisplayContext: Eq

// region:    --- DisplayContext: Setters

impl DisplayContext {
    /// Publish `width` as the terminal's current column width.
    pub fn set_width(&self, width: u16) {
        self.width.store(width, Ordering::Relaxed);
    }

    /// Publish `palette` as the session's resolved palette.
    pub fn set_palette(&self, palette: Value) {
        *self
            .palette
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = palette;
    }
}

// endregion: --- DisplayContext: Setters
