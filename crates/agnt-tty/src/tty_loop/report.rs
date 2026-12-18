//! What the mode did with a confirmed picker row, in the loop's own vocabulary.
//!
//! The loop hands the mode the runtime request a row named and reads the answer
//! here: one variant per switch, so the row the loop paints and the switch the
//! mode applied name the same choice. The answer is total — a switch that applied
//! nothing carries its reason — so a confirmed row never clears the line in
//! silence.

use super::status::LoopStatus;

use agnt_render::ThemeName;

// region:    --- Types

/// What a confirmed picker row's switch did.
///
/// Each arm answers with the session the runtime now runs as, or the reason
/// nothing became active. A session switch also answers with the transcript it
/// attached, because the surface it moved to is content the status line cannot
/// name; every other applied switch is read off the status line it moved.
#[derive(Debug, Clone, PartialEq)]
pub enum SwitchReport {
    /// The model switch's answer: the session as it runs now, or the reason the
    /// switch applied nothing.
    Model(core::result::Result<LoopStatus, String>),
    /// The agent switch's answer: the session as it runs now, or the reason the
    /// switch applied nothing.
    Agent(core::result::Result<LoopStatus, String>),
    /// The session switch's answer: the session now attached and its transcript,
    /// or the reason the attach applied nothing.
    Session(core::result::Result<AttachedSession, String>),
    /// The theme switch's answer: the theme now active, or the reason nothing was
    /// applied.
    ///
    /// The name is the render layer's, so the loop rebuilds its own ink from it
    /// and no second parse of a spelling sits between the two.
    Theme(core::result::Result<ThemeName, String>),
}

/// The session a session switch attached to, and the transcript it carries.
#[derive(Debug, Clone, PartialEq)]
pub struct AttachedSession {
    /// The attached session's transcript, as the drawer planned it. Empty when
    /// the attach created a fresh session rather than reopening a stored one.
    pub transcript: Vec<String>,
    /// The facts the attached session runs as: its model, its persona, the window
    /// that model was resolved with, and where the session runs.
    status: LoopStatus,
}

// endregion: --- Types

// region:    --- Constructors

impl AttachedSession {
    /// The session `transcript` belongs to, with the facts it runs as.
    pub fn new(transcript: Vec<String>, status: LoopStatus) -> Self {
        Self { transcript, status }
    }
}

// endregion: --- Constructors

// region:    --- Accessors

impl AttachedSession {
    /// The facts the attached session runs as.
    pub(crate) fn status(&self) -> &LoopStatus {
        &self.status
    }
}

// endregion: --- Accessors
