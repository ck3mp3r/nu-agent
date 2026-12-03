use super::*;

/// A reason the runtime could ship for a gated /compact.
pub(super) const REASON: &str = "the conversation ends with its most recent compaction.";

/// The ids of the inline-slash rows the picker currently offers.
pub(super) fn inline_slash_ids(state: &AppState) -> Result<Vec<String>> {
    Ok(state
        .picker
        .active_state()
        .ok_or("picker should be open")?
        .options
        .iter()
        .map(|option| option.id.clone())
        .collect())
}

/// The index of the row the inline-slash picker highlights.
pub(super) fn inline_slash_selection(state: &AppState) -> Result<usize> {
    Ok(state
        .picker
        .active_state()
        .ok_or("picker should be open")?
        .selection)
}
