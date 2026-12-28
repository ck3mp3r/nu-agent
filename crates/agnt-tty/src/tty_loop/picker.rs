//! The pools the loop opens its pickers over.
//!
//! The mode reads the three catalogs from the runtime it holds — the config's
//! model list, the persona summaries, and the session listing — and hands them
//! here when it builds the loop. Turning a catalog into rows is the loop's own,
//! so `update` opens a picker over data it already holds and reads nothing.
//!
//! The two palette pools are the loop's own lists rather than catalogs: the slash
//! commands, and the launcher's actions, whose words the render layer holds so both
//! surfaces print the same row.
//!
//! The rows mirror the shapes the TUI's pickers install (`set_picker_options`
//! over the same three catalogs): a row's label is the identity the mode applies,
//! and what the user reads beside it is either the row's own sentence or — for the
//! model pool — the facts its table cells draw, with the provider's friendly name
//! as the section head over them.

use agnt_kernel::ActiveModel;
use agnt_render::ThemeName;
use agnt_render::catalog::SessionDay;
use agnt_render::catalog::picker::LAUNCHER_ROWS;
use agnt_runtime::protocol::picker::{AgentPickerOption, ModelPickerOption};
use agnt_runtime::protocol::slash::{SLASH_COMMAND_ORDER, SlashCommand};
use agnt_runtime::session::SessionInfo;

use super::selector::{ModelRowFacts, SelectorKind, SelectorModel, SelectorOption};

// region:    --- Types

/// The label the level popup's default row carries: the level a model runs when the
/// session selects none.
const LEVEL_DEFAULT_LABEL: &str = "Default";

/// The command each launcher row serves, in the rows' own order: an action hands over
/// the same command line its slash row does, so one handler answers both entries.
const LAUNCHER_COMMANDS: [SlashCommand; 10] = [
    SlashCommand::Help,
    SlashCommand::Status,
    SlashCommand::Mcp,
    SlashCommand::Skills,
    SlashCommand::Plugins,
    SlashCommand::Models,
    SlashCommand::Agent,
    SlashCommand::Session,
    SlashCommand::Theme,
    SlashCommand::Tools,
];

/// The catalog every picker kind draws from, as the mode handed it over.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct PickerPools {
    models: Vec<SelectorOption>,
    agents: Vec<SelectorOption>,
    sessions: Vec<SelectorOption>,
    themes: Vec<SelectorOption>,
}

/// What a slash command opens, when it opens a picker.
///
/// The kind is decided here, where the command is enumerated, so no consumer
/// reads a label to find out what a command does.
pub(crate) trait SlashPicker {
    /// The picker this command opens, or `None` for a command that opens none.
    fn picker(&self) -> Option<SelectorKind>;
}

// endregion: --- Types

// region:    --- Constructors

impl PickerPools {
    /// The pools built from the catalogs the runtime and the render layer
    /// resolved.
    pub(crate) fn new(
        models: &[ModelPickerOption],
        agents: &[AgentPickerOption],
        sessions: &[SessionInfo],
        themes: &[ThemeName],
    ) -> Self {
        Self {
            models: model_rows(models),
            agents: agent_rows(agents),
            sessions: session_rows(sessions),
            themes: theme_rows(themes),
        }
    }
}

// endregion: --- Constructors

// region:    --- Methods

impl PickerPools {
    /// The selector `kind` opens over this catalog.
    ///
    /// A level pool is always carried by the model row that opens it, so an open
    /// request for one finds no row: the picker still opens and says so rather
    /// than drawing nothing.
    pub(crate) fn open(&self, kind: SelectorKind) -> SelectorModel {
        SelectorModel::new(kind, self.rows(kind))
    }

    /// The palette's rows: the host's commands, as the help block lists them.
    pub(crate) fn command_rows(&self) -> Vec<SelectorOption> {
        self.rows(SelectorKind::Palette)
    }

    /// The launcher the `Ctrl-P` press opens: the palette's action rows.
    pub(crate) fn launcher(&self) -> SelectorModel {
        SelectorModel::new(SelectorKind::Launcher, self.rows(SelectorKind::Launcher))
    }

    /// The same pools over the model catalog `models` names: only the model pool is
    /// rebuilt, and the other three keep the rows they hold.
    pub(crate) fn with_models(mut self, models: &[ModelPickerOption]) -> Self {
        self.models = model_rows(models);
        self
    }

    /// The same pools over the persona catalog `agents` names: only the agent pool is
    /// rebuilt, and the other three keep the rows they hold.
    pub(crate) fn with_agents(mut self, agents: &[AgentPickerOption]) -> Self {
        self.agents = agent_rows(agents);
        self
    }

    /// The same pools over the session listing `sessions` names: only the session
    /// pool is rebuilt, and the other three keep the rows they hold.
    pub(crate) fn with_sessions(mut self, sessions: &[SessionInfo]) -> Self {
        self.sessions = session_rows(sessions);
        self
    }
}

// endregion: --- Methods

// region:    --- Support

impl PickerPools {
    fn rows(&self, kind: SelectorKind) -> Vec<SelectorOption> {
        match kind {
            SelectorKind::Palette => command_rows(),
            SelectorKind::Launcher => launcher_rows(),
            SelectorKind::Model => self.models.clone(),
            SelectorKind::ModelLevel => Vec::new(),
            SelectorKind::Agent => self.agents.clone(),
            SelectorKind::Session => self.sessions.clone(),
            SelectorKind::Theme => self.themes.clone(),
        }
    }
}

impl SlashPicker for SlashCommand {
    fn picker(&self) -> Option<SelectorKind> {
        match self {
            Self::Models => Some(SelectorKind::Model),
            Self::Agent => Some(SelectorKind::Agent),
            Self::Session => Some(SelectorKind::Session),
            Self::Theme => Some(SelectorKind::Theme),
            Self::Compact
            | Self::Uncompact
            | Self::Mcp
            | Self::Help
            | Self::Stats
            | Self::Status
            | Self::New
            | Self::Skills
            | Self::Plugins
            | Self::Tools => None,
        }
    }
}

/// The palette's rows: the host's slash commands, in their standing order.
fn command_rows() -> Vec<SelectorOption> {
    SLASH_COMMAND_ORDER
        .iter()
        .map(|command| match command.picker() {
            Some(kind) => SelectorOption::opening(command.label(), command.summary(), kind),
            None => SelectorOption::row(command.label(), command.summary()),
        })
        .collect()
}

/// The launcher's rows: the palette's actions, drawn in the shared words both surfaces
/// print, and each paired with the command line it serves.
fn launcher_rows() -> Vec<SelectorOption> {
    core::iter::zip(LAUNCHER_COMMANDS, LAUNCHER_ROWS)
        .map(|(command, row)| SelectorOption::action(row.label, row.summary, command.label()))
        .collect()
}

/// The model catalog's rows: the identity as the label, the facts its table cells
/// draw beside it, and the levels the row lists as the second step it carries.
///
/// The provider's friendly name rides in the facts, where it titles the row's
/// section, and never in the row's own text: a row that spelled it too would draw
/// the same words twice.
fn model_rows(models: &[ModelPickerOption]) -> Vec<SelectorOption> {
    models
        .iter()
        .map(|model| {
            let facts = ModelRowFacts {
                provider: model.provider.clone(),
                title: model.provider_display_name.clone(),
                context_window: model.context_window,
                cost: model.cost,
                configured: model.configured,
            };
            SelectorOption::model(&model.identity, facts, level_rows(model))
        })
        .collect()
}

/// One model's level pool: the Default row first, then the levels the catalog
/// row lists. Each row confirms the identity its press applies and draws the word the
/// popup's Level column names.
fn level_rows(model: &ModelPickerOption) -> Vec<SelectorOption> {
    let mut rows = Vec::with_capacity(model.levels.len() + 1);
    if model.levels.is_empty() {
        return rows;
    }
    rows.push(SelectorOption::cell(
        ActiveModel::new(model.identity.clone()).identity(),
        LEVEL_DEFAULT_LABEL,
    ));
    rows.extend(model.levels.iter().map(|level| {
        let identity = ActiveModel {
            model: model.identity.clone(),
            level: Some(level.clone()),
        };
        SelectorOption::cell(identity.identity(), level)
    }));
    rows
}

/// The persona catalog's rows: the name as the label and, beside it, the description
/// the table's Description cell draws. A persona whose front matter says nothing
/// draws an empty cell, never an invented sentence.
fn agent_rows(agents: &[AgentPickerOption]) -> Vec<SelectorOption> {
    agents
        .iter()
        .map(|agent| {
            SelectorOption::agent(&agent.name, agent.description.clone().unwrap_or_default())
        })
        .collect()
}

/// The session catalog's rows: the id as the label, the day the row groups under, and
/// the stored title. A session with no recorded title carries an empty cell, never an
/// invented one, and a session with no recorded instant groups under no head.
///
/// The rows are ordered most recent first — the instant itself, not the day it falls
/// on — so two sessions on one day read newest first, exactly as the TUI lists them,
/// and the days still flow down the calendar, because a later instant is a later day.
/// The rows without an instant follow the dated ones.
fn session_rows(sessions: &[SessionInfo]) -> Vec<SelectorOption> {
    let mut ordered: Vec<&SessionInfo> = sessions.iter().collect();
    ordered.sort_by_key(|session| core::cmp::Reverse(session.last_active));
    ordered
        .into_iter()
        .map(|session| {
            SelectorOption::session(
                &session.id,
                session.last_active.map(SessionDay::of),
                session.title.clone(),
            )
        })
        .collect()
}

/// The theme pool's rows: the canonical name the mode persists as the label, and the
/// display name the table's Theme column draws.
fn theme_rows(themes: &[ThemeName]) -> Vec<SelectorOption> {
    themes
        .iter()
        .map(|theme| SelectorOption::cell(theme.kebab_name(), theme.display_name()))
        .collect()
}

// endregion: --- Support
