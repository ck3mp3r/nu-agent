//! The picker surface: its option vocabulary, the container state machine, the
//! row construction, and the reply hands.

// region:    --- Modules

mod container;
mod levels;
mod replies;
mod requests;
mod rows;
mod types;

pub use types::{
    ActivePicker, PickerContainer, PickerEntry, PickerItem, PickerKeyOutcome, PickerOption,
    PickerPayload, PickerRenderKind, PickerSortKeyPart, PickerState, SubmitAction, SwitchRequest,
};

pub(crate) use types::{PANEL_PAGE_LINES, PICKER_REPLY_CAPACITY, PickerTableHit};

// endregion: --- Modules
