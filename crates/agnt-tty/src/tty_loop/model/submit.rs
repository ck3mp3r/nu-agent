//! A submission's outward path: what a typed line or a confirmed row asks for, and
//! whether the running turn holds it back.
//!
//! Both parses are the runtime's own grammar, read once here at the boundary that
//! owns the draft, so no consumer re-derives a command from a rendered label. The
//! three submissions the documentation defers (`/new`, a model switch, and an agent
//! switch — :952) are named once, here, and the status line is told what waits when a
//! turn that owns the line carries one out.
//!
//! Nothing is queued: the submission leaves for the mode on the spot, and the mode's
//! select order is the queue — it applies each one the moment that turn finishes, in
//! the order it arrived. What the loop keeps is the announcement alone.

// region:    --- Modules

use agnt_runtime::protocol::slash::{
    SlashCommand, SlashParseResult, extract_session_id, parse_slash_command,
};

use crate::tty_loop::effect::{Effect, Selection};
use crate::tty_loop::selector::SelectorKind;
use crate::tty_loop::status::{Deferred, StatusNote};

use super::LoopModel;

// endregion: --- Modules

// region:    --- Methods

impl LoopModel {
    /// Hand a submission to the mode, announcing the wait when a turn owns the line.
    ///
    /// A submission the documentation defers is answered with the note that names it,
    /// because the apply lands at the turn's finish and not before. The submission
    /// leaves either way: a dropped one would be a confirmed row that cleared itself
    /// in silence.
    pub(super) fn hand_over(&mut self, selection: Selection) -> Effect {
        if self.composer.locked()
            && let Some(deferred) = deferral(&selection)
        {
            self.write_note(StatusNote::Deferred(deferred));
        }
        Effect::Select(selection)
    }
}

// endregion: --- Methods

// region:    --- Support

/// The switch a typed submission names, when its argument is one the runtime's own
/// grammar reads.
///
/// A submission whose argument names no switch is no answer of this function's: the
/// palette's rows decide it.
pub(super) fn named_switch(draft: &str) -> Option<Selection> {
    let id = extract_session_id(draft)?;
    Some(Selection {
        kind: SelectorKind::Session,
        label: id.to_string(),
    })
}

/// The answer to a palette submission no row covers.
///
/// The draft leaves as the line the palette states it does not run: a cleared line
/// would read as silence, and the typed command is the one thing the row must keep.
pub(super) fn unrun_submission(draft: &str) -> Selection {
    Selection {
        kind: SelectorKind::Palette,
        label: draft.to_string(),
    }
}

/// What `selection` waits for the running turn to finish with, if it waits at all.
///
/// A pool names its own switch, so the fact is the kind's; a palette row can be any
/// command, so the runtime's own parse answers it — a typed `/new` and the palette's
/// row say the same thing.
fn deferral(selection: &Selection) -> Option<Deferred> {
    match selection.kind {
        SelectorKind::Model | SelectorKind::ModelLevel => Some(Deferred::Model),
        SelectorKind::Agent => Some(Deferred::Agent),
        SelectorKind::Palette => match parse_slash_command(&selection.label) {
            SlashParseResult::Command(SlashCommand::New) => Some(Deferred::New),
            _ => None,
        },
        // A launcher action is no switch of its own: its command opens a panel or a
        // picker, which applies nothing the running turn would hold back.
        SelectorKind::Launcher => None,
        SelectorKind::Session | SelectorKind::Theme => None,
    }
}

// endregion: --- Support
