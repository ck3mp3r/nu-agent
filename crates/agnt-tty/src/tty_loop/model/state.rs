//! Everything the loop is, as data: the fields it holds and the windows it keeps.
//!
//! The three windows are fields beside their consts, so a test expires one without
//! sleeping the seconds it lives for. The fields themselves are `pub(super)`: the
//! transitions that move them are the model's own submodules.

// region:    --- Modules

use std::time::{Duration, Instant};

use crate::transcript_view::TailEntry;
use crate::tty_loop::composer::ComposerModel;
use crate::tty_loop::gate::GateModel;
use crate::tty_loop::picker::PickerPools;
use crate::tty_loop::selector::SelectorModel;
use crate::tty_loop::status::{LoopStatus, StatusMessage};

use super::panel::PanelState;

// endregion: --- Modules

// region:    --- Types

/// How long an armed quit confirmation waits for the confirming press: the
/// window the TUI's guard keeps, mirrored.
const QUIT_CONFIRM_WINDOW: Duration = Duration::from_secs(5);

/// How long a neutral status message waits: the window the TUI keeps as its
/// neutral message TTL, mirrored. The cancel confirmation's arm lives for exactly
/// this long, because the arm is the message it shows; a deferred apply's note is
/// neutral too, and the settle it names spends it before the window usually does.
const MESSAGE_WINDOW: Duration = Duration::from_secs(5);

/// How long a warning marks the status line: the window the TUI keeps as its warning
/// TTL, mirrored. A warning is footer state on a session, so it outlives the turn it
/// reports where a neutral line does not.
const WARNING_WINDOW: Duration = Duration::from_secs(15);

/// Everything the loop is, as data.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LoopModel {
    pub(super) composer: ComposerModel,
    pub(super) selector: Option<SelectorModel>,
    pub(super) gate: Option<GateModel>,
    /// The info panel a slash command opened: the table it paints, the filter it is
    /// narrowed by, and the row the highlight covers. One panel at a time, because one
    /// surface takes the composer's place.
    pub(super) panel: Option<PanelState>,
    /// The catalogs the mode handed the loop: what an open arm builds its pool
    /// from.
    pub(super) pools: PickerPools,
    /// The terminal's width, as the last resize reported it.
    pub(super) columns: u16,
    /// The identity pair the session runs as, as the mode last reported it.
    pub(super) status: LoopStatus,
    /// Whether the render-stats band paints under the status line. `/stats` is the
    /// one thing that moves it: the band reads the counters the loop holds, so no
    /// command prints it and no other key touches it.
    pub(super) stats_visible: bool,
    /// The entries of the running turn's fold that are still growing: the live tail
    /// the host draws above the bottom box, replaced at each arrival.
    pub(super) tail: Vec<TailEntry>,
    /// The rails of that tail the user opened, named by the fold index of the
    /// entry they belong to. The live tail is the one place an open rail can be
    /// painted: the rows already scrolled into the terminal's history are the
    /// terminal's, and the loop never rewrites them.
    pub(super) expanded: Vec<usize>,
    /// When the first Ctrl-C of a quit confirmation arrived: the arm a second
    /// press confirms while the instant is inside the window.
    pub(super) quit_confirm_since: Option<Instant>,
    /// The window that arm lives for: [`QUIT_CONFIRM_WINDOW`] unless the loop was
    /// built over another. It is the window the TUI keeps as its own field beside
    /// its const, and a window only the const can express is one no test can
    /// expire without sleeping the five seconds itself.
    pub(crate) quit_confirm_window: Duration,
    /// The transient line the status row carries above the footer, while one is
    /// live. It is the cancel gesture's whole memory: an arm is the message it drew,
    /// so the arm ends exactly when the message does.
    pub(super) message: Option<StatusMessage>,
    /// Whether a settle took an armed cancel with it: the press that arrives on the
    /// idle line afterwards is owed the notice that nothing was left to cancel.
    pub(super) settle_notice: bool,
    /// The window a neutral message lives for, and so the window the cancel arm
    /// lives for: [`MESSAGE_WINDOW`] unless the loop was built over another. A field
    /// rather than the const alone, so a test expires a message without sleeping the
    /// seconds it lives for.
    pub(crate) message_window: Duration,
    /// The window a warning lives for: [`WARNING_WINDOW`] unless the loop was built
    /// over another. The same field-not-const rule the neutral window keeps.
    pub(crate) warning_window: Duration,
}

// endregion: --- Types

// region:    --- Constructors

impl LoopModel {
    /// A loop with an empty prompt line and nothing open, over `pools`.
    pub(crate) fn new(columns: u16, pools: PickerPools) -> Self {
        Self {
            columns,
            pools,
            ..Self::default()
        }
    }
}

// endregion: --- Constructors

// region:    --- Trait Implementations

impl Default for LoopModel {
    /// A loop with nothing typed, nothing open, and the quit confirmation's window
    /// at the const's five seconds.
    fn default() -> Self {
        Self {
            composer: ComposerModel::default(),
            selector: None,
            gate: None,
            panel: None,
            pools: PickerPools::default(),
            columns: 0,
            status: LoopStatus::default(),
            stats_visible: false,
            tail: Vec::new(),
            expanded: Vec::new(),
            quit_confirm_since: None,
            quit_confirm_window: QUIT_CONFIRM_WINDOW,
            message: None,
            settle_notice: false,
            message_window: MESSAGE_WINDOW,
            warning_window: WARNING_WINDOW,
        }
    }
}

// endregion: --- Trait Implementations
