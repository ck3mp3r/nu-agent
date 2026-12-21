use agnt_kernel::{PluginCapability, PluginCommandSummary};
use agnt_runtime::protocol::fuzzy::fuzzy_matches;

use super::*;

/// The plugin list a panel shows, with its own type-to-filter and selection.
///
/// Mirrors [`McpSkillsState`]: the host ships one fact per plugin, the fold
/// upserts the row, and the surface reads the filtered view. A plugin has no
/// toggle, so there is no request queue and no state mapping — the row's
/// `loaded` flag is the whole disposition.
#[derive(Debug, Clone, Default)]
pub(crate) struct PluginState {
    pub(crate) plugins: Vec<PluginEntry>,
    /// Row index into the filtered view.
    pub(crate) selection: usize,
    /// Type-to-filter query; empty means every row shows.
    pub(crate) query: String,
}

impl PluginState {
    /// Clamp the selection into the filtered rows.
    pub(crate) fn clamp_selection(&mut self) {
        let len = self.filtered_indices().len();
        if len == 0 {
            self.selection = 0;
        } else if self.selection >= len {
            self.selection = len.saturating_sub(1);
        }
    }

    /// The active type-to-filter query. Empty means every plugin row shows.
    pub(crate) fn query(&self) -> &str {
        &self.query
    }

    /// The commands the folded plugin rows declare, in declaration order: the
    /// pool the inline-slash list offers and the submit boundary routes by.
    ///
    /// A skipped plugin declares nothing — the fold retires the commands an
    /// earlier load reported — so no row filters on `loaded` here.
    pub(crate) fn command_summaries(&self) -> Vec<PluginCommandSummary> {
        self.plugins
            .iter()
            .flat_map(|plugin| plugin.commands.iter().cloned())
            .collect()
    }

    /// Whether a folded plugin row declares the command `name`.
    pub(crate) fn declares_command(&self, name: &str) -> bool {
        self.plugins
            .iter()
            .any(|plugin| plugin.commands.iter().any(|command| command.name == name))
    }

    /// Plugin rows matching the active query, in declaration order.
    pub(crate) fn plugins_filtered(&self) -> Vec<&PluginEntry> {
        self.filtered_indices()
            .into_iter()
            .filter_map(|idx| self.plugins.get(idx))
            .collect()
    }

    /// Append a filter character and re-filter from the top row.
    pub(crate) fn append_plugin_panel_query_char(&mut self, ch: char) {
        self.query.push(ch);
        self.selection = 0;
        self.clamp_selection();
    }

    /// Drop the last filter character. Returns false when the query is already
    /// empty, so a caller can skip the repaint.
    pub(crate) fn backspace_plugin_panel_query_char(&mut self) -> bool {
        if self.query.pop().is_none() {
            return false;
        }
        self.selection = 0;
        self.clamp_selection();
        true
    }

    pub(crate) fn clear_plugin_panel_query(&mut self) {
        self.query.clear();
        self.clamp_selection();
    }

    pub(crate) fn plugin_panel_move_up(&mut self) {
        let len = self.filtered_indices().len();
        if len == 0 {
            self.selection = 0;
            return;
        }

        self.selection = if self.selection == 0 {
            len.saturating_sub(1)
        } else {
            self.selection.saturating_sub(1)
        };
    }

    pub(crate) fn plugin_panel_move_down(&mut self) {
        let len = self.filtered_indices().len();
        if len == 0 {
            self.selection = 0;
            return;
        }

        self.selection = (self.selection + 1) % len;
    }

    /// Move the filtered selection one page up, clamped to the first row.
    pub(crate) fn plugin_panel_page_up(&mut self) {
        let len = self.filtered_indices().len();
        if len == 0 {
            self.selection = 0;
            return;
        }

        self.selection = self.selection.saturating_sub(PANEL_PAGE_LINES).min(len - 1);
    }

    /// Move the filtered selection one page down, clamped to the last row.
    pub(crate) fn plugin_panel_page_down(&mut self) {
        let len = self.filtered_indices().len();
        if len == 0 {
            self.selection = 0;
            return;
        }

        self.selection = self.selection.saturating_add(PANEL_PAGE_LINES).min(len - 1);
    }

    /// The plugin row selected in the filtered view.
    pub(crate) fn selected_plugin(&self) -> Option<&PluginEntry> {
        self.filtered_indices()
            .get(self.selection)
            .and_then(|idx| self.plugins.get(*idx))
    }

    /// Fold a plugin the host loaded: the row upserts to `loaded` with what the
    /// manifest declares.
    pub(crate) fn set_plugin_loaded(
        &mut self,
        name: String,
        version: String,
        capabilities: Vec<PluginCapability>,
        tools: Vec<String>,
        commands: Vec<PluginCommandSummary>,
    ) {
        self.upsert(PluginEntry {
            name,
            version,
            capabilities,
            tools,
            commands,
            loaded: true,
            error: None,
        });
    }

    /// Fold a plugin the host skipped: the row upserts to not loaded, carrying
    /// the failure that stopped it and nothing a running plugin would declare.
    pub(crate) fn set_plugin_skipped(&mut self, name: String, error: String) {
        self.upsert(PluginEntry {
            name,
            version: String::new(),
            capabilities: Vec::new(),
            tools: Vec::new(),
            commands: Vec::new(),
            loaded: false,
            error: Some(error),
        });
    }

    /// Indices of the plugin rows the query keeps, in declaration order.
    fn filtered_indices(&self) -> Vec<usize> {
        if self.query.is_empty() {
            return (0..self.plugins.len()).collect();
        }
        let q = self.query.to_ascii_lowercase();
        self.plugins
            .iter()
            .enumerate()
            .filter(|(_, plugin)| fuzzy_matches(&q, &plugin.name.to_ascii_lowercase()))
            .map(|(idx, _)| idx)
            .collect()
    }

    /// Replace the row the entry's name already owns, or append it, so a fact
    /// for the same plugin never adds a second row and keeps its position.
    fn upsert(&mut self, entry: PluginEntry) {
        if let Some(row) = self
            .plugins
            .iter_mut()
            .find(|plugin| plugin.name == entry.name)
        {
            *row = entry;
            return;
        }
        self.plugins.push(entry);
    }
}
