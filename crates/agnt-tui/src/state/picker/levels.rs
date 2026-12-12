//! The level popup's rows: Default, then the model's listed reasoning levels.

use agnt_kernel::ActiveModel;

use super::types::{PickerOption, PickerPayload};

/// The label the default row carries.
const LEVEL_DEFAULT_LABEL: &str = "Default";

// region:    --- Functions

/// The rows the level popup lists for the model `model`: Default first, then
/// `levels` in catalog order. Each row carries the data its confirm submits —
/// the model and the level, `None` for Default — so neither the popup nor the
/// submit re-derives a word.
pub(super) fn model_level_options(model: &str, levels: &[String]) -> Vec<PickerOption> {
    let mut options = Vec::with_capacity(levels.len() + 1);
    options.push(level_option(model, None, LEVEL_DEFAULT_LABEL));
    options.extend(
        levels
            .iter()
            .map(|word| level_option(model, Some(word.clone()), word)),
    );
    options
}

/// The row of `options` confirming `active`, else the first row.
///
/// The match runs on the data the rows carry: a `none` level is a word like
/// any other, and a model whose active level the row no longer lists falls back
/// to Default.
pub(super) fn level_selection(options: &[PickerOption], active: &ActiveModel) -> usize {
    options
        .iter()
        .position(|option| match &option.payload {
            PickerPayload::ModelLevel { model, level } => {
                model == &active.model && level == &active.level
            }
            _ => false,
        })
        .unwrap_or(0)
}

// endregion: --- Functions

// region:    --- Support

fn level_option(model: &str, level: Option<String>, label: &str) -> PickerOption {
    let identity = ActiveModel {
        model: model.to_string(),
        level: level.clone(),
    }
    .identity();
    PickerOption {
        id: identity,
        display: label.to_string(),
        search_text: String::new(),
        section: None,
        payload: PickerPayload::ModelLevel {
            model: model.to_string(),
            level,
        },
        sort_key: Vec::new(),
    }
}

// endregion: --- Support
