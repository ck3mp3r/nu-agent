//! The one fold: a message in, an effect and a model delta out.
//!
//! Every arm either writes the field the message names or hands the press to the
//! transition that owns it, and each arm answers the effect the executor performs.

// region:    --- Modules

use crate::tty_loop::effect::Effect;
use crate::tty_loop::msg::LoopMsg;
use crate::tty_loop::report::SwitchReport;
use crate::tty_loop::status::StatusNote;

use super::LoopModel;
use super::panel::PanelData;

// endregion: --- Modules

// region:    --- Methods

impl LoopModel {
    /// Fold one message and answer what the loop must do next.
    pub(crate) fn update(&mut self, msg: LoopMsg) -> Effect {
        match msg {
            LoopMsg::Resize { columns, .. } => {
                self.columns = columns;
                Effect::None
            }
            // The animation's own beat: nothing in the model moves for it, and the host
            // paints the frame the clock it read has advanced to.
            LoopMsg::Tick => Effect::None,
            LoopMsg::Paste(text) => self.paste(&text),
            // A settled turn, or one that settled nothing: the line unlocks either
            // way, what its calls spent folds into the footer's tail, and the live
            // tail the fold was growing commits to the transcript the settle
            // carries.
            LoopMsg::Transcript { usage, .. } | LoopMsg::TurnFailed { usage, .. } => {
                for call in &usage {
                    self.status.fold_usage(call);
                }
                self.tail.clear();
                self.expanded.clear();
                self.composer.set_locked(false);
                self.settle_cancel();
                self.drain_queue()
            }
            LoopMsg::Frame(streamed) => {
                self.tail = streamed.open;
                self.retain_paintable_rails();
                Effect::None
            }
            LoopMsg::Gate(record) => {
                self.fold_gate(&record);
                Effect::None
            }
            LoopMsg::Open(kind) => {
                self.open(kind);
                Effect::None
            }
            // A catalog read again: the rows the posting carries rebuild their own
            // pool and no other, so a picker opened later serves what the runtime
            // read, while the pools it did not name keep the rows they hold.
            LoopMsg::ModelPool(models) => {
                self.pools = core::mem::take(&mut self.pools).with_models(&models);
                Effect::None
            }
            LoopMsg::AgentPool(agents) => {
                self.pools = core::mem::take(&mut self.pools).with_agents(&agents);
                Effect::None
            }
            LoopMsg::SessionPool(sessions) => {
                self.pools = core::mem::take(&mut self.pools).with_sessions(&sessions);
                Effect::None
            }
            // The loop's own answer to a row it cannot run: it changes no state,
            // so the turn that owns the line keeps it.
            LoopMsg::CommandUnrun(_) => Effect::None,
            // The mode's answer to a row the loop confirmed: the host paints it,
            // the switch it names already moved the runtime, and the facts the
            // status line draws move with it. Nothing here depends on it, so the
            // prompt line keeps the keyboard.
            LoopMsg::SwitchApplied(report) => {
                self.status.fold_report(&report);
                // A session switch moves the surface to another session.
                if matches!(report, SwitchReport::Session(Ok(_))) {
                    self.settle_session_move();
                }
                Effect::None
            }
            // `/new` minted the session this surface now shows: it is the switch's
            // sibling, and the host starts the new session's pane on the banner the
            // first one opened with.
            LoopMsg::SessionStarted => {
                self.settle_session_move();
                Effect::None
            }
            // A command's answer: its rows are the host's to paint and its spend is
            // the footer's, but no turn state moves — the turn the command was served
            // after owns the line, the queue and the cancel gesture, exactly as it did
            // before the answer arrived.
            LoopMsg::Command { usage, .. } => {
                for call in &usage {
                    self.status.fold_usage(call);
                }
                Effect::None
            }
            // A warning is transient footer state: it marks the status line while it
            // shows and paints no row, so a resumed session replays none.
            LoopMsg::Warning(text) => {
                self.write_note(StatusNote::Warning(text));
                Effect::None
            }
            // The facts the session runs as: the footer draws them, and no key
            // depends on them, so the surface keeps the keyboard. The spend the loop
            // has already recorded stays where it is.
            LoopMsg::Status(status) => {
                self.status.adopt(status);
                Effect::None
            }
            // The blocks a command printed: each one is the panel that command opened,
            // and the panel takes the composer's place until `Esc` closes it. A command's
            // answer therefore moves the surface instead of scrolling rows into history.
            LoopMsg::StatusBlock(facts) => {
                self.open_panel(PanelData::Status(Box::new(facts)));
                Effect::None
            }
            LoopMsg::McpBlock(servers) => {
                self.open_panel(PanelData::Mcp(servers));
                Effect::None
            }
            LoopMsg::SkillsBlock(skills) => {
                self.open_panel(PanelData::Skills(skills));
                Effect::None
            }
            LoopMsg::PluginsBlock(plugins) => {
                self.open_panel(PanelData::Plugins(plugins));
                Effect::None
            }
            LoopMsg::ToolsBlock(rows) => {
                self.open_panel(PanelData::Tools(rows));
                Effect::None
            }
            LoopMsg::Help => {
                self.open_panel(PanelData::Help);
                Effect::None
            }
            // `/stats` toggles the band under the status line: the band reads the
            // counters this loop holds, so the press moves one flag and opens no panel —
            // the composer keeps its place, which is the one surface that does.
            LoopMsg::ToggleStats => {
                self.stats_visible = !self.stats_visible;
                Effect::None
            }
            // A prompt the mode resolved: a plugin command is a turn, so the loop
            // takes the line exactly as it does for a typed draft.
            LoopMsg::RunTurn(prompt) => {
                let request = self.request(prompt);
                self.start_turn(request)
            }
            LoopMsg::Key(key) => self.key(key),
        }
    }
}

// endregion: --- Methods
