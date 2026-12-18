use crate::transcript::ir::StyleHint;

/// Spinner animation frames for [`ItemStatus::InProgress`]. The indicator is
/// the status type's own rendering concern, so the frames live with
/// `ItemStatus` rather than with any particular renderer.
const IN_PROGRESS_SPINNER_FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemStatus {
    InProgress,
    Done,
    Failed,
    Queued,
    Cancelled,
    Unknown,
}

impl ItemStatus {
    /// The status a settled call shows, as the record classified it.
    ///
    /// One mapping for every surface: a call that succeeded, failed, or produced
    /// no result settles the same glyph wherever it is drawn.
    pub fn of_tool(status: agnt_kernel::ToolStatus) -> Self {
        match status {
            agnt_kernel::ToolStatus::Success => Self::Done,
            agnt_kernel::ToolStatus::Failed => Self::Failed,
            agnt_kernel::ToolStatus::Cancelled => Self::Cancelled,
        }
    }

    /// The accent a status mark wears: the bright status colors, with the idle
    /// states on the faint slot.
    ///
    /// The mark's ink is the status's own datum, not a surface's: both surfaces
    /// resolve this one hint onto their own vocabulary, so a settled call cannot
    /// wear one accent on the pane and another in the drawer.
    pub fn hint(&self) -> StyleHint {
        match self {
            Self::InProgress => StyleHint::StatusRunning,
            Self::Done => StyleHint::Success,
            Self::Failed => StyleHint::Error,
            Self::Cancelled | Self::Queued | Self::Unknown => StyleHint::StatusIdle,
        }
    }

    /// The indicator character for this status. Terminal statuses are fixed
    /// glyphs; `InProgress` cycles through `IN_PROGRESS_SPINNER_FRAMES`, one
    /// frame every 100 ms of wall-clock time.
    pub fn indicator_char(&self, now_millis: u128) -> &'static str {
        match self {
            ItemStatus::InProgress => {
                let idx = ((now_millis / 100) % IN_PROGRESS_SPINNER_FRAMES.len() as u128) as usize;
                IN_PROGRESS_SPINNER_FRAMES[idx]
            }
            ItemStatus::Done => "✓",
            ItemStatus::Failed => "✕",
            ItemStatus::Queued => "•",
            ItemStatus::Cancelled => "⊘",
            ItemStatus::Unknown => "?",
        }
    }
}
