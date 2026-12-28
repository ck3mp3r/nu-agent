//! The info panel: the table a slash command opened, the filter that narrows it, and
//! the row the highlight covers.
//!
//! One state serves every panel — `/mcp`, `/plugins`, `/tools`, `/skills`, `/help`, and
//! `/status` — because the difference between them is what a key may do with one, and
//! that difference is the kind's own data: the three interactive tables take a filter and
//! a moving highlight, `/mcp` takes the toggle press, and the three static panels answer
//! nothing but `Esc`. The filter and the highlight are therefore state for every kind,
//! and the data decides which press reaches them.
//!
//! The panel is an occupying surface: while one is open the composer's frame is not
//! painted, and the panel draws in its place. [`LoopModel::overlay_open`] states that as
//! one predicate over every surface that takes the composer's place, so the frame returns
//! exactly when the last of them closes.

// region:    --- Modules

use agnt_kernel::ToolPermissionRow;
use agnt_runtime::protocol::fuzzy::fuzzy_matches;
use agnt_runtime::protocol::skills::DiscoverableSkill;
use agnt_runtime::tools::mcp::runtime::McpServerLifecycle;

use crate::tty_loop::effect::Effect;
use crate::tty_loop::facts::{PluginCell, SessionFacts};
use crate::tty_loop::gate::GateModel;
use crate::tty_loop::msg::LoopKey;
use crate::tty_loop::selector::SelectorModel;

use super::LoopModel;

// endregion: --- Modules

// region:    --- Types

/// The panel a slash command opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelKind {
    Help,
    Status,
    Mcp,
    Skills,
    Plugins,
    Tools,
}

/// The rows a panel draws, as the mode read them.
///
/// The variant is the kind, so a drawer reads which table it holds instead of
/// re-deriving the kind from a second field, and a refresh arrives as the same variant
/// carrying the fresh read.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PanelData {
    Help,
    /// The session's facts, boxed: the record is the widest thing a panel carries, and every
    /// other variant would pay its size.
    Status(Box<SessionFacts>),
    Mcp(Vec<McpServerLifecycle>),
    Skills(Vec<DiscoverableSkill>),
    Plugins(Vec<PluginCell>),
    Tools(Vec<ToolPermissionRow>),
}

/// The server a toggle press names, and the state the press asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct McpToggle {
    pub(crate) name: String,
    pub(crate) enable: bool,
}

/// The open panel.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PanelState {
    data: PanelData,
    /// The text the rows are narrowed by; empty means every row shows.
    filter: String,
    /// The highlighted row, as an index into the rows the filter leaves.
    index: usize,
}

/// The one surface standing in the composer's place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Overlay<'a> {
    Gate(&'a GateModel),
    Selector(&'a SelectorModel),
    Panel(&'a PanelState),
}

// endregion: --- Types

// region:    --- Accessors

impl PanelData {
    /// The panel this read opens.
    pub(crate) fn kind(&self) -> PanelKind {
        match self {
            Self::Help => PanelKind::Help,
            Self::Status(_) => PanelKind::Status,
            Self::Mcp(_) => PanelKind::Mcp,
            Self::Skills(_) => PanelKind::Skills,
            Self::Plugins(_) => PanelKind::Plugins,
            Self::Tools(_) => PanelKind::Tools,
        }
    }

    /// How many entries this read holds. A static panel holds none: its rows are its
    /// whole body and no press moves over them.
    fn len(&self) -> usize {
        match self {
            Self::Help | Self::Status(_) => 0,
            Self::Mcp(servers) => servers.len(),
            Self::Skills(skills) => skills.len(),
            Self::Plugins(plugins) => plugins.len(),
            Self::Tools(rows) => rows.len(),
        }
    }

    /// Whether the entry at `index` survives `filter`.
    fn matches(&self, index: usize, filter: &str) -> bool {
        match self {
            Self::Help | Self::Status(_) => false,
            Self::Mcp(servers) => servers
                .get(index)
                .is_some_and(|server| fuzzy_matches(filter, &server.name.to_lowercase())),
            Self::Skills(skills) => skills
                .get(index)
                .is_some_and(|skill| fuzzy_matches(filter, &skill.name.to_lowercase())),
            Self::Plugins(plugins) => plugins
                .get(index)
                .is_some_and(|plugin| fuzzy_matches(filter, &plugin.name().to_lowercase())),
            Self::Tools(rows) => rows
                .get(index)
                .is_some_and(|row| fuzzy_matches(filter, &row.name.to_lowercase())),
        }
    }
}

impl PanelState {
    /// A panel over `data`, unfiltered, on its first row.
    pub(crate) fn new(data: PanelData) -> Self {
        Self {
            data,
            filter: String::new(),
            index: 0,
        }
    }

    pub(crate) fn kind(&self) -> PanelKind {
        self.data.kind()
    }

    pub(crate) fn data(&self) -> &PanelData {
        &self.data
    }

    pub(crate) fn filter(&self) -> &str {
        &self.filter
    }

    /// The row the highlight covers, as an index among the rows the filter leaves.
    ///
    /// `None` for a read-only panel whatever its body holds: no press applies a row there,
    /// so nothing wears the marker.
    pub(crate) fn selected(&self) -> Option<usize> {
        (self.interactive() && !self.visible().is_empty()).then_some(self.index)
    }

    /// Whether a key may narrow this panel's rows: the three interactive tables. The
    /// three static panels are read-only, so every key but `Esc` is no press at all.
    pub(crate) fn interactive(&self) -> bool {
        matches!(
            self.data,
            PanelData::Mcp(_) | PanelData::Plugins(_) | PanelData::Tools(_)
        )
    }

    /// The MCP servers the filter leaves, in the order the runtime read them.
    pub(crate) fn visible_servers(&self) -> Vec<&McpServerLifecycle> {
        let PanelData::Mcp(servers) = &self.data else {
            return Vec::new();
        };
        self.visible()
            .into_iter()
            .filter_map(|index| servers.get(index))
            .collect()
    }

    /// The plugins the filter leaves, in load order.
    pub(crate) fn visible_plugins(&self) -> Vec<&PluginCell> {
        let PanelData::Plugins(plugins) = &self.data else {
            return Vec::new();
        };
        self.visible()
            .into_iter()
            .filter_map(|index| plugins.get(index))
            .collect()
    }

    /// The tool rows the filter leaves, in the order the runtime read them.
    pub(crate) fn visible_tools(&self) -> Vec<&ToolPermissionRow> {
        let PanelData::Tools(rows) = &self.data else {
            return Vec::new();
        };
        self.visible()
            .into_iter()
            .filter_map(|index| rows.get(index))
            .collect()
    }
}

// endregion: --- Accessors

// region:    --- Methods

impl PanelState {
    /// Move the highlight one row up, clamped at the first row.
    pub(crate) fn move_up(&mut self) {
        self.index = self.index.saturating_sub(1);
    }

    /// Move the highlight one row down, clamped at the last row.
    pub(crate) fn move_down(&mut self) {
        let len = self.visible().len();
        if len == 0 {
            self.index = 0;
            return;
        }
        self.index = (self.index + 1).min(len - 1);
    }

    /// Append typed text to the filter and re-filter from the top row: a narrowed table
    /// has no row the old highlight still names.
    pub(crate) fn push_filter(&mut self, text: &str) {
        if !self.interactive() {
            return;
        }
        self.filter.push_str(text);
        self.index = 0;
        self.clamp();
    }

    /// Drop the filter's last character, and re-filter from the top row.
    pub(crate) fn pop_filter_char(&mut self) {
        if !self.interactive() || self.filter.pop().is_none() {
            return;
        }
        self.index = 0;
        self.clamp();
    }

    /// Take the fresh read a toggle answered with, keeping the filter and the row the
    /// highlight covered: the panel a press left must be the panel the answer paints.
    pub(crate) fn refresh(&mut self, data: PanelData) {
        self.data = data;
        self.clamp();
    }

    /// The server a toggle press names, and the state the press asks for: an enabled or
    /// failed server is asked off, and a disabled one is asked on — the panel's rule.
    ///
    /// `None` for every other kind: a read-only table's Enter or Space is no press.
    pub(crate) fn toggle(&self) -> Option<McpToggle> {
        let server = self.visible_servers().get(self.index).copied()?;
        Some(McpToggle {
            name: server.name.clone(),
            enable: !server.enabled,
        })
    }

    /// The entries the filter leaves, as indices into this panel's data.
    fn visible(&self) -> Vec<usize> {
        let filter = self.filter.to_lowercase();
        (0..self.data.len())
            .filter(|index| self.data.matches(*index, &filter))
            .collect()
    }

    /// Keep the highlight on a row the filter still leaves.
    fn clamp(&mut self) {
        let len = self.visible().len();
        if len == 0 {
            self.index = 0;
        } else if self.index >= len {
            self.index = len - 1;
        }
    }
}

// endregion: --- Methods

// region:    --- LoopModel

impl LoopModel {
    /// Open `data`'s panel — or, when that panel is already open, fold the fresh read
    /// into it, so a toggle's refresh keeps the filter and the row the user stood on.
    pub(super) fn open_panel(&mut self, data: PanelData) {
        if let Some(panel) = &mut self.panel
            && panel.kind() == data.kind()
        {
            panel.refresh(data);
            return;
        }
        self.panel = Some(PanelState::new(data));
    }

    /// The surface standing in the composer's place, when one is.
    ///
    /// The gate's card answers an ask nobody else can, so it wins the place; an open
    /// picker comes before a panel, because a picker is what a panel's command was
    /// chosen through and the picker closes before the panel opens.
    pub(crate) fn overlay(&self) -> Option<Overlay<'_>> {
        if let Some(gate) = self.gate() {
            return Some(Overlay::Gate(gate));
        }
        if let Some(selector) = self.selector() {
            return Some(Overlay::Selector(selector));
        }
        self.panel.as_ref().map(Overlay::Panel)
    }

    /// Whether a surface stands in the composer's place.
    ///
    /// This is the one predicate the composer's frame is keyed on: the frame is painted
    /// while it is false and not painted while it is true, whatever the surface is, so
    /// the composer returns exactly when the last occupying surface closes.
    pub(crate) fn overlay_open(&self) -> bool {
        self.overlay().is_some()
    }

    /// The panel's keys: `Esc` closes it, the three interactive tables take the highlight,
    /// the filter, and — for `/mcp` — the toggle press, and every other key is no press.
    ///
    /// `Esc` closes before the press reaches the draft, because a panel the user opened
    /// is the surface the key was meant for. The close drops the filter with the panel it
    /// narrowed: an answer to a question nobody can see is state no press can reach.
    pub(super) fn panel_key(&mut self, key: LoopKey) -> Effect {
        if key == LoopKey::Esc {
            self.panel = None;
            return Effect::None;
        }
        if matches!(key, LoopKey::Enter | LoopKey::Char(' ')) {
            return self.toggle_mcp();
        }
        let Some(panel) = self.panel.as_mut() else {
            return Effect::None;
        };
        match key {
            LoopKey::Up | LoopKey::CtrlP | LoopKey::BackTab => panel.move_up(),
            LoopKey::Down | LoopKey::CtrlN => panel.move_down(),
            LoopKey::Char(ch) => panel.push_filter(&ch.to_string()),
            LoopKey::Backspace => panel.pop_filter_char(),
            _ => {}
        }
        Effect::None
    }

    /// Ask the mode to toggle the server the panel highlights.
    ///
    /// The runtime holds the capability, so the press leaves as the request alone: the
    /// answer arrives as the panel's refreshed read, and a refusal as the row that says
    /// why nothing moved.
    fn toggle_mcp(&mut self) -> Effect {
        let Some(toggle) = self.panel.as_ref().and_then(PanelState::toggle) else {
            return Effect::None;
        };
        Effect::ToggleMcp(toggle)
    }
}

// endregion: --- LoopModel
