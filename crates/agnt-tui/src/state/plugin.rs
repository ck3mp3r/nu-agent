use agnt_kernel::{PluginCapability, PluginCommandSummary};
use agnt_runtime::protocol::fuzzy::fuzzy_matches;

use super::*;

/// The plugin list a panel shows, with its own type-to-filter and selection.
///
/// Mirrors [`McpSkillsState`]: the host ships one fact per plugin, the fold
/// upserts the row, and the surface reads the filtered view. A plugin has no
/// toggle, so there is no request queue and no state mapping — the row's own
/// state is the whole disposition.
///
/// The rows of the plugins the session's directory declares, and the load has
/// not resolved yet, are `loading` rows seeded before the loop starts: they
/// resolve as the facts arrive, and the last resolution retires any row still
/// loading.
#[derive(Debug, Clone, Default)]
pub(crate) struct PluginState {
    pub(crate) plugins: Vec<PluginEntry>,
    /// How many plugins the session's directory declared, when a surface seeded
    /// the loading rows; zero when none were seeded.
    declared: usize,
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

    /// Seed the rows of the plugins the session's directory declares: one
    /// `loading` row per plugin, in the order the load takes them.
    ///
    /// Called before the loop starts, while no plugin's outcome is known yet.
    /// Each row resolves as its fact arrives; a name already resolved keeps its
    /// row, so a re-seed never undoes an outcome.
    pub(crate) fn set_plugin_pending(&mut self, names: Vec<String>) {
        self.declared = names.len();
        for name in names {
            if self.plugins.iter().any(|plugin| plugin.name == name) {
                continue;
            }
            self.plugins.push(PluginEntry {
                name,
                version: String::new(),
                capabilities: Vec::new(),
                tools: Vec::new(),
                commands: Vec::new(),
                state: PluginRowState::Loading,
                error: None,
            });
        }
        self.clamp_selection();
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
            state: PluginRowState::Loaded,
            error: None,
        });
        self.retire_loading();
    }

    /// Fold a plugin the host skipped: the row upserts to `skipped`, carrying
    /// the failure that stopped it and nothing a running plugin would declare.
    pub(crate) fn set_plugin_skipped(&mut self, name: String, error: String) {
        self.upsert(PluginEntry {
            name,
            version: String::new(),
            capabilities: Vec::new(),
            tools: Vec::new(),
            commands: Vec::new(),
            state: PluginRowState::Skipped,
            error: Some(error),
        });
        self.retire_loading();
    }

    /// Drop the rows still loading once every declared plugin has resolved.
    ///
    /// A plugin whose manifest names it other than its directory did resolves
    /// under the manifest's name, so the directory's row would otherwise stay
    /// `loading` for a load that already ended. The count is what settles it:
    /// once as many plugins resolved as the directory declared, nothing is
    /// loading any more. The fold re-upserts the same rows, so a repeated
    /// announcement of the same facts retires nothing it should not.
    fn retire_loading(&mut self) {
        if self.declared == 0 {
            return;
        }
        let resolved = self
            .plugins
            .iter()
            .filter(|plugin| plugin.state != PluginRowState::Loading)
            .count();
        if resolved >= self.declared {
            self.plugins
                .retain(|plugin| plugin.state != PluginRowState::Loading);
            self.clamp_selection();
        }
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
