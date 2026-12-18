//! The picker pools a mode reads from its runtime: one fixture per catalog the
//! loop's pickers list.

use agnt_runtime::protocol::picker::{AgentPickerOption, ModelPickerOption};
use agnt_runtime::session::SessionInfo;

use crate::tty_loop::effect::Effect;
use crate::tty_loop::model::LoopModel;
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::picker::PickerPools;

// region:    --- Support

/// A loop over the catalogs a mode reads from its runtime.
pub(crate) fn model_over_catalogs() -> LoopModel {
    LoopModel::new(
        120,
        PickerPools::new(
            &model_catalog(),
            &agent_catalog(),
            &session_catalog(),
            &theme_catalog(),
        ),
    )
}

/// The model catalog: one model that lists two levels, one that lists none.
pub(crate) fn model_catalog() -> Vec<ModelPickerOption> {
    vec![
        model_option("anthropic/claude-sonnet-4", &["low", "high"]),
        model_option("openai/gpt-5", &[]),
    ]
}

/// The persona catalog: one persona with a sentence.
pub(crate) fn agent_catalog() -> Vec<AgentPickerOption> {
    vec![AgentPickerOption {
        name: "reviewer".to_string(),
        description: Some("reads a diff and says no".to_string()),
        display: "reviewer — reads a diff and says no".to_string(),
        builtin: false,
    }]
}

/// The session catalog: one titled session.
pub(crate) fn session_catalog() -> Vec<SessionInfo> {
    vec![SessionInfo {
        id: "sess-7".to_string(),
        message_count: 4,
        last_active: None,
        title: Some("the plan".to_string()),
        agent: None,
    }]
}

/// The theme catalog: two of the names the render layer lists.
pub(crate) fn theme_catalog() -> Vec<agnt_render::ThemeName> {
    vec![
        agnt_render::ThemeName::CatppuccinMocha,
        agnt_render::ThemeName::Nord,
    ]
}

/// Fold a key into `model`.
pub(crate) fn key(model: &mut LoopModel, key: LoopKey) -> Effect {
    model.update(LoopMsg::Key(key))
}

/// Fold one character of `text` into `model`.
pub(crate) fn type_text(model: &mut LoopModel, text: &str) {
    for ch in text.chars() {
        key(model, LoopKey::Char(ch));
    }
}

/// One model catalog row, with the levels it lists.
fn model_option(identity: &str, levels: &[&str]) -> ModelPickerOption {
    let (provider, model) = identity.split_once('/').unwrap_or((identity, identity));
    ModelPickerOption {
        provider: provider.to_string(),
        model: model.to_string(),
        identity: identity.to_string(),
        display: format!("{provider} / {model}"),
        active: false,
        context_window: None,
        max_output: None,
        cost: None,
        configured: true,
        provider_display_name: provider.to_string(),
        levels: levels.iter().map(|level| (*level).to_string()).collect(),
    }
}

// endregion: --- Support
