use std::time::Instant;

use crate::interaction::input::{TerminalEvent, TerminalKey};
use crate::interaction::reducer::RenderInput;
use crate::runtime::RuntimeCoordinator;
use crate::runtime::frame_timing::FrameKind;
use crate::runtime::test_driver::{CellProbe, DriveEvent, RenderLoopDriver};
use crate::state::{AppState, PickerRenderKind, TranscriptRole};
use agnt_render::transcript::entry::{MessageEntry, ToolEntry, TranscriptEntry};
use agnt_render::transcript::ir::{MessageRole, NoticeKind, ToolName};
use agnt_render::transcript::renderer::ItemStatus;
use agnt_runtime::bus::LifecycleEvent;
use agnt_runtime::protocol::events::{
    InferenceRecord, NarrationEvent, SessionRecord, ToolCall, Usage,
};

/// Push one message entry via the store's sole push API.
pub(super) fn push_message_line(
    state: &mut crate::state::AppState,
    role: MessageRole,
    text: impl Into<String>,
) {
    let entry = TranscriptEntry::Message(MessageEntry {
        role,
        markdown: text.into(),
        timestamp_millis: None,
        model: None,
        agent: None,
    });
    state.transcript.push_entry(entry);
}

/// The status a tool entry carries; `None` for every non-tool family.
pub(super) fn tool_status_of(entry: &TranscriptEntry) -> Option<ItemStatus> {
    match entry {
        TranscriptEntry::Tool(tool) => Some(tool.status),
        _ => None,
    }
}

/// Map an entry to the transcript role its family corresponds to.
pub(super) fn entry_to_role(entry: &TranscriptEntry) -> TranscriptRole {
    match entry {
        TranscriptEntry::Message(message) => match message.role {
            MessageRole::User => TranscriptRole::User,
            MessageRole::Assistant => TranscriptRole::Assistant,
        },
        TranscriptEntry::Tool(_) => TranscriptRole::Tool,
        TranscriptEntry::Task(_) => TranscriptRole::Compaction,
        // The reasoning rail is a tool-lane-style rail; the role map only
        // classifies the families the transcript roles name.
        TranscriptEntry::Reasoning(_) => TranscriptRole::Tool,
        TranscriptEntry::Notice(notice) => match notice.kind {
            NoticeKind::System => TranscriptRole::System,
        },
        TranscriptEntry::Banner(_) => TranscriptRole::System,
    }
}

impl RuntimeCoordinator {
    pub(crate) fn state(&self) -> &AppState {
        &self.state
    }

    pub(crate) fn render_needed(&self) -> bool {
        self.pending_frame.is_some()
    }

    pub(crate) fn set_render_needed(&mut self, needed: bool) {
        self.pending_frame = needed.then_some(FrameKind::Recomposed);
    }

    /// Fix the frame clock, so a test's frames read the same time twice.
    pub(crate) fn set_frame_clock_millis(&mut self, now_millis: u128) {
        self.frame_clock_millis = now_millis;
    }

    pub(crate) fn set_last_render_at(&mut self, at: Instant) {
        self.last_render_at = at;
    }

    pub(crate) fn main_pane_rects_for_height(
        main_height: u16,
    ) -> (
        ratatui::layout::Rect,
        ratatui::layout::Rect,
        ratatui::layout::Rect,
        ratatui::layout::Rect,
    ) {
        crate::runtime::render::frame_test::main_pane_rects_for_height(main_height)
    }
}

pub(crate) fn modal_open_state_applies_dimmed_backdrop_for_test(state: &AppState) -> bool {
    state.picker.active().is_some() || state.info_panel.is_some()
}

pub(crate) fn inline_model_picker_modal_respects_border_and_backdrop_policy_for_test(
    state: &AppState,
) -> bool {
    state.picker.render_kind() == Some(PickerRenderKind::Model)
}

pub(crate) fn input_pane_content_width_for_test(inner_width: u16) -> usize {
    inner_width.saturating_sub(2) as usize
}

// region:    --- Test Support

/// An `InferenceCompleted` record carrying the given usage totals.
pub(super) fn llm_completed(
    input_tokens: u64,
    output_tokens: u64,
    total_tokens: Option<u64>,
    cost: Option<f64>,
    cost_complete: bool,
) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Completed {
        usage: Usage {
            input_tokens,
            output_tokens,
            total_tokens,
            reasoning_tokens: None,
            cost,
            cost_complete,
        },
    })
}

impl RuntimeCoordinator {
    /// Fold one stream record, exactly as the render loop does.
    pub(crate) fn fold_record(&mut self, record: &SessionRecord) -> bool {
        self.reduce_render_input(RenderInput::Record(record))
    }

    /// Fold one narration event, exactly as the render loop does.
    pub(crate) fn fold_narration(&mut self, event: &NarrationEvent) -> bool {
        self.reduce_render_input(RenderInput::Narration(event))
    }

    /// Fold one step of the turn spine, exactly as the render loop does.
    pub(crate) fn fold_lifecycle(&mut self, event: &LifecycleEvent) -> bool {
        self.reduce_render_input(RenderInput::Lifecycle(event))
    }
}

/// The bar glyph the insert-mode caret paints as a buffer cell.
pub(super) const CARET_BAR: &str = "▏";

/// The popup border box as rendered in the driver buffer: its `(x, y, width,
/// height)` in terminal cells.
pub(crate) fn rendered_popup_rect(driver: &RenderLoopDriver) -> Option<(u16, u16, u16, u16)> {
    let text = driver.buffer_text();
    let rows = text.lines().collect::<Vec<_>>();
    let (top_y, top_row) = rows
        .iter()
        .enumerate()
        .find_map(|(y, row)| row.contains('╭').then_some((y, *row)))?;
    let left = top_row.chars().position(|ch| ch == '╭')?;
    let right = top_row.chars().position(|ch| ch == '╮')?;
    let bottom_y = rows
        .iter()
        .enumerate()
        .skip(top_y + 1)
        .find_map(|(y, row)| (row.chars().nth(left) == Some('╰')).then_some(y))?;
    Some((
        u16::try_from(left).ok()?,
        u16::try_from(top_y).ok()?,
        u16::try_from(right - left + 1).ok()?,
        u16::try_from(bottom_y - top_y + 1).ok()?,
    ))
}

/// The popup border box as rendered in the driver buffer.
pub(crate) fn rendered_popup(driver: &RenderLoopDriver) -> Option<ratatui::layout::Rect> {
    let (x, y, width, height) = rendered_popup_rect(driver)?;
    Some(ratatui::layout::Rect::new(x, y, width, height))
}

/// Row of the input's mode indicator, i.e. the input area's first row.
pub(super) fn indicator_row(driver: &RenderLoopDriver) -> super::Result<u16> {
    driver
        .buffer_text()
        .lines()
        .position(|line| line.contains('❯') || line.contains('❮'))
        .map(|row| row as u16)
        .ok_or_else(|| "should find the mode indicator row".into())
}

/// Column of the textarea's first cell on `row`: the first cell past the border
/// and the mode indicator.
pub(super) fn text_start_x(driver: &RenderLoopDriver, row: u16) -> super::Result<u16> {
    let buffer = driver.buffer_text();
    let line = buffer
        .lines()
        .nth(row as usize)
        .ok_or("should have the input row")?;
    let x = line
        .chars()
        .position(|c| !matches!(c, '│' | ' ' | '❯' | '❮'))
        .ok_or("should find the input text")?;
    Ok(x as u16)
}

/// The insert-mode caret cell, found by its bar glyph.
pub(super) fn caret_cell(driver: &RenderLoopDriver) -> super::Result<CellProbe> {
    driver
        .cell_with_symbol(CARET_BAR)
        .ok_or_else(|| "should paint the insert-mode caret bar cell".into())
}

/// Wraps a [`TerminalKey`] as a scripted driver event for the real render loop.
pub(super) fn key(key: TerminalKey) -> DriveEvent {
    DriveEvent::Key(TerminalEvent::Key(key))
}

pub(super) fn push_entry(coord: &mut RuntimeCoordinator, status: Option<ItemStatus>) {
    let call = ToolCall::new(
        ToolName("read".to_string()),
        agnt_runtime::tools::handler::ToolSource::Unknown,
        "{}",
    );
    let entry = TranscriptEntry::Tool(ToolEntry {
        call,
        preview: None,
        result: None,
        status: status.unwrap_or(ItemStatus::Unknown),
        elapsed_millis: None,
        requested_seconds: None,
    });
    coord.state.transcript.push_entry(entry);
}

// endregion: --- Test Support
