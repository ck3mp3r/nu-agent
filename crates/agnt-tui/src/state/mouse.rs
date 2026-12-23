//! The mouse gesture state machine: the press a gesture opened on, the press count
//! a double or triple click needs, and the window both share.
//!
//! One left-button gesture is a press, the motion between, and the release. The
//! press anchors the selection (or extends one, Q21) on the unit the press count
//! matched (Q1, Q12); the motion extends it by that unit (Q13); the release that
//! ends a single press and never moved is a click, which toggles a thinking rail
//! and leaves no selection (Q10), while the release that ends a multi-click keeps
//! the word or row it selected and copies it (Q23). A press that continues a click
//! streak folds back the rail toggle that click made, so a multi-click leaves the
//! rail as it found it (Q23). Nothing here reads or writes the input mode (Q2).

use std::time::{Duration, Instant};

use super::selection::{CellAnchor, CellHit, CellUnit};

// region:    --- Types

/// How long two presses on one cell stay a double click (Q12).
const DOUBLE_CLICK_WINDOW: Duration = Duration::from_millis(350);

/// The mouse gesture state: the press the button is holding, the click streak a
/// double or triple click counts, and the window they share.
#[derive(Debug, Clone, Default)]
pub(crate) struct MouseGesture {
    /// The press the left button is still holding, when it landed on a cell.
    held: Option<HeldPress>,
    /// The last press of the current click streak: the cell it landed on and when.
    streak: Option<ClickStreak>,
    /// The rail a continued click asks the reducer to fold back, waiting to be
    /// taken by the press that retracts it (Q23).
    rail_retraction: Option<usize>,
}

/// What a release ends the gesture with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Release {
    /// The release finalizes a unit selection: the gesture selected cells — by
    /// motion, or by a multi-click that stayed on one cell — so the selection keeps
    /// the unit's cells and extends to the release's (Q13), and the release copies
    /// them (Q3).
    Selection { unit: CellUnit },
    /// A single press released on its own cell with no motion: a click on `entry`,
    /// whose rail it toggles when the row is one (Q10). A multi-click's release is
    /// never a click, so its word or row toggles no rail (Q23).
    Click { entry: usize },
}

/// The terminal cell the held pointer last named, inside the pane or out.
///
/// A pointer that leaves the transcript names no cell of its own, and it is this
/// cell the autoscroll reads: the column the selection extends along and the
/// distance from the edge the tick's speed scales with (Q17, Q20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PointerCell {
    pub(crate) column: u16,
    pub(crate) row: u16,
}

// endregion: --- Types

// region:    --- Support types

/// The press the left button is holding down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HeldPress {
    /// The cell the press landed on: the gesture's origin, which a release must
    /// come back to for the gesture to be a click.
    origin: CellAnchor,
    /// The entry the press landed on.
    entry: usize,
    /// The unit the press matched: motion extends by it (Q13).
    unit: CellUnit,
    /// Whether the pointer has left the origin cell since the press.
    moved: bool,
    /// The terminal cell the pointer reported last, inside the pane or out.
    pointer: PointerCell,
}

/// One click streak: the cell the presses landed on, and when the last one did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ClickStreak {
    at: Instant,
    anchor: CellAnchor,
    presses: u8,
    /// The entry whose rail this click's release toggled, when it toggled one: a
    /// press that continues the streak folds that toggle back (Q23).
    rail_toggled: Option<usize>,
}

// endregion: --- Support types

// region:    --- MouseGesture

impl MouseGesture {
    // region:    --- Gesture arms

    /// A press on the hit cell: the unit it matched (Q1, Q12). Two presses on one
    /// cell inside the window are a double click, and three a triple; a press
    /// anywhere else starts the count over.
    ///
    /// A press that continues a streak retracts the rail toggle the streak's first
    /// click made ([`MouseGesture::take_rail_retraction`]): a multi-click selects a
    /// word or a row and leaves the rail as it found it (Q23).
    ///
    /// `now` is the press instant: the reducer hands it the clock, so a test can
    /// step across the window without waiting for it.
    pub(crate) fn press(&mut self, hit: &CellHit, now: Instant, pointer: PointerCell) -> CellUnit {
        let origin = hit.anchor_at(hit.column);
        let continued = match self.streak {
            Some(streak) => {
                streak.anchor == origin
                    && now.saturating_duration_since(streak.at) < DOUBLE_CLICK_WINDOW
            }
            None => false,
        };
        let presses = match self.streak {
            Some(streak) if continued => streak.presses.saturating_add(1).min(3),
            _ => 1,
        };
        self.rail_retraction = match self.streak {
            Some(streak) if continued => streak.rail_toggled,
            _ => None,
        };
        self.streak = Some(ClickStreak {
            at: now,
            anchor: origin,
            presses,
            rail_toggled: None,
        });
        let unit = CellUnit::of_presses(presses);
        self.held = Some(HeldPress {
            origin,
            entry: hit.entry,
            unit,
            moved: false,
            pointer,
        });
        unit
    }

    /// The rail a press asks the reducer to fold back, when the press continued a
    /// click streak whose release toggled one. Taking it clears the request, so the
    /// toggle is retracted once (Q23).
    pub(crate) fn take_rail_retraction(&mut self) -> Option<usize> {
        self.rail_retraction.take()
    }

    /// Records that the click in flight toggled the rail of `entry`, so a press that
    /// continues its streak folds the toggle back (Q23). A click with no streak to
    /// record on is not a click of ours and changes nothing.
    pub(crate) fn note_rail_toggle(&mut self, entry: usize) {
        if let Some(streak) = &mut self.streak {
            streak.rail_toggled = Some(entry);
        }
    }

    /// A motion with the button held at `pointer`: the unit the drag extends by
    /// (Q13) when the pointer named a cell (`hit`), or `None` when it named none — a
    /// pointer outside the pane extends nothing and only records where it rests, so
    /// the autoscroll can carry it (Q15, Q17).
    ///
    /// Motion off the origin cell ends the click streak: a press that follows a
    /// drag is a fresh click, not the next one of a double click.
    pub(crate) fn drag(&mut self, pointer: PointerCell, hit: Option<&CellHit>) -> Option<CellUnit> {
        let held = self.held.as_mut()?;
        held.pointer = pointer;
        let Some(hit) = hit else {
            held.moved = true;
            self.streak = None;
            return None;
        };
        if held.origin == hit.anchor_at(hit.column) {
            return Some(held.unit);
        }
        held.moved = true;
        self.streak = None;
        Some(held.unit)
    }

    /// The terminal cell the held pointer rests on, or `None` while the button is
    /// up. The autoscroll reads it to decide whether the pointer is outside the
    /// transcript's rows (Q17, Q18).
    pub(crate) fn pointer(&self) -> Option<PointerCell> {
        self.held.map(|held| held.pointer)
    }

    /// The unit the held press matched: an autoscroll tick extends by the same unit
    /// a pointer step does (Q13, Q20).
    pub(crate) fn held_unit(&self) -> Option<CellUnit> {
        self.held.map(|held| held.unit)
    }

    /// The release of the held press, or `None` when no gesture was in flight.
    ///
    /// The release cell decides: a single press released on the origin cell with no
    /// motion is a click (Q10), anything else — a release after motion, or the
    /// release of a multi-click that stayed on its cell — finalizes the unit the
    /// press matched (Q1, Q23).
    pub(crate) fn release(&mut self, hit: Option<&CellHit>) -> Option<Release> {
        let held = self.held.take()?;
        let stayed = !held.moved && hit.is_some_and(|hit| hit.anchor_at(hit.column) == held.origin);
        Some(match (stayed, held.unit) {
            (true, CellUnit::Cell) => Release::Click { entry: held.entry },
            (_, unit) => Release::Selection { unit },
        })
    }

    /// Drops the gesture in flight and the click streak: the selection it built is
    /// gone, so the next press starts over (Q14).
    pub(crate) fn clear(&mut self) {
        self.held = None;
        self.streak = None;
        self.rail_retraction = None;
    }

    // endregion: --- Gesture arms
}

// endregion: --- MouseGesture

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/state/mouse.rs"]
mod mouse_test;

// endregion: --- Tests
