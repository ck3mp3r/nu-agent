//! The picker suites' shared fixtures: the catalogs one mode reads, and the level
//! pool a model row carries.

use agnt_runtime::protocol::picker::{AgentPickerOption, ModelPickerOption, ModelPrice, PriceUnit};
use agnt_runtime::session::SessionInfo;

use crate::tty_loop::picker::PickerPools;
use crate::tty_loop::selector::{SelectorKind, SelectorStep};

use super::super::support::theme_catalog;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// A catalog of one levelled model, one plain model, one persona, one session.
pub(super) fn pools() -> PickerPools {
    PickerPools::new(&models(), &agents(), &sessions(), &theme_catalog())
}

fn models() -> Vec<ModelPickerOption> {
    vec![
        ModelPickerOption {
            provider: "anthropic".to_string(),
            model: "claude-sonnet-4".to_string(),
            identity: "anthropic/claude-sonnet-4".to_string(),
            display: "anthropic / claude-sonnet-4".to_string(),
            active: false,
            context_window: Some(200_000),
            max_output: None,
            cost: Some(ModelPrice {
                input: 3.0,
                output: 15.0,
                unit: PriceUnit::PerMillionTokens,
            }),
            configured: true,
            provider_display_name: "Zed Labs".to_string(),
            levels: vec!["low".to_string(), "high".to_string()],
        },
        ModelPickerOption {
            provider: "openai".to_string(),
            model: "gpt-5".to_string(),
            identity: "openai/gpt-5".to_string(),
            display: "openai / gpt-5".to_string(),
            active: false,
            context_window: None,
            max_output: None,
            cost: None,
            configured: false,
            provider_display_name: "OpenAI".to_string(),
            levels: Vec::new(),
        },
    ]
}

fn agents() -> Vec<AgentPickerOption> {
    vec![
        AgentPickerOption {
            name: "reviewer".to_string(),
            description: Some("reads a diff and says no".to_string()),
            display: "reviewer — reads a diff and says no".to_string(),
            builtin: false,
        },
        AgentPickerOption {
            name: "scribe".to_string(),
            description: None,
            display: "scribe".to_string(),
            builtin: true,
        },
    ]
}

fn sessions() -> Vec<SessionInfo> {
    vec![
        SessionInfo {
            id: "sess-7".to_string(),
            message_count: 4,
            last_active: None,
            title: Some("the plan".to_string()),
            agent: Some("reviewer".to_string()),
        },
        SessionInfo {
            id: "sess-8".to_string(),
            message_count: 1,
            last_active: None,
            title: None,
            agent: None,
        },
    ]
}

/// A model row's carried step, as the (kind, labels) pair it holds.
pub(super) fn carried(identity: &str) -> Result<(SelectorKind, Vec<String>)> {
    let selector = pools().open(SelectorKind::Model);
    let row = selector
        .filtered()
        .into_iter()
        .find(|row| row.label == identity)
        .ok_or("the model row should be in the pool")?;
    match row.step.clone().ok_or("a levelled model carries a step")? {
        SelectorStep::Carried { kind, options } => Ok((
            kind,
            options.into_iter().map(|option| option.label).collect(),
        )),
        SelectorStep::Catalog(kind) => Err(format!("{kind:?} is not a carried pool").into()),
    }
}

// endregion:  --- Fixtures
