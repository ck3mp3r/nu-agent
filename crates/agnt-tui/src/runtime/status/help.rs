use ratatui::text::{Line, Span};

use agnt_render::transcript::ir::ContentLine;

use crate::rendering::theme::TuiTheme;
use crate::runtime::panels::wrap_panel_lines;
use crate::runtime::render::UnhandledPayload;
use crate::state::{
    AppState, Availability, CommandAvailability, PickerOption, PickerPayload, PickerRenderKind,
};
use crate::view::{PickerRowCtx, TuiView};
use crate::widgets::text::hint_style;

use super::format::ellipsize;

pub(super) fn help_panel_markdown_source() -> &'static str {
    include_str!("../help/help.md")
}

// region:    --- TuiView

impl TuiView for TuiTheme {
    /// The help panel's title and rows at `width`.
    fn help_panel_lines(&self, width: u16) -> (&'static str, Vec<Line<'static>>) {
        let lines =
            crate::markdown::project_markdown_to_lines(help_panel_markdown_source(), Some(width))
                .iter()
                .map(|line| line.ratatui_line(self))
                .collect();
        ("Help", wrap_panel_lines(lines, width))
    }
}

impl TuiView for ContentLine {
    fn ratatui_line(&self, theme: &TuiTheme) -> Line<'static> {
        // The help panel is role-free prose: muted is the ink its text sits in,
        // and the roles that inherit a lane take it here. Hints resolve through
        // the same vocabulary the transcript widgets paint with.
        let neutral = agnt_render::Theme::from(&theme.palette);
        Line::from(
            self.spans
                .iter()
                .map(|span| {
                    ratatui::text::Span::styled(
                        span.text.clone(),
                        hint_style(&span.hint, neutral.muted, &neutral),
                    )
                })
                .collect::<Vec<_>>(),
        )
    }
}

impl TuiView for PickerOption {
    fn picker_row(&self, ctx: PickerRowCtx<'_>) -> Line<'static> {
        let marker = if ctx.selected { "❯" } else { " " };
        let marker_span = if ctx.selected {
            Span::styled(marker, ctx.theme.focus)
        } else {
            Span::raw(marker)
        };
        let mut spans = match &self.payload {
            PickerPayload::Slash { command, .. } => vec![
                marker_span,
                Span::raw(" "),
                Span::styled(command.label().to_string(), ctx.theme.subtle_meta),
                Span::raw(" — "),
                Span::styled(command.summary().to_string(), ctx.theme.tool_meta),
            ],
            // A plugin row names its label and the sentence the host published
            // beside it: one hint, cut at the popup's width, never wrapped.
            PickerPayload::PluginCommand { name, description } => {
                let row = ellipsize(&format!("/{name} — {description}"), ctx.text_budget);
                let (label, hint) = match row.split_once(" — ") {
                    Some((label, hint)) => (label.to_string(), Some(hint.to_string())),
                    None => (row, None),
                };
                let mut row_spans = vec![
                    marker_span,
                    Span::raw(" "),
                    Span::styled(label, ctx.theme.subtle_meta),
                ];
                if let Some(hint) = hint {
                    row_spans.push(Span::raw(" — "));
                    row_spans.push(Span::styled(hint, ctx.theme.tool_meta));
                }
                row_spans
            }
            _ => {
                ctx.unhandled.warn(&self.payload);
                return Line::from(vec![
                    marker_span,
                    Span::raw(" "),
                    Span::raw(self.display.clone()),
                ]);
            }
        };
        // A command that cannot run now is drawn in the picker's one dimmed
        // vocabulary — the style the model picker puts on a row it cannot
        // switch to. The row keeps its label and summary: the style alone says
        // it cannot act, and the reason stays the submit lane's refusal text.
        if let PickerPayload::Slash { command, .. } = &self.payload
            && matches!(
                command.availability(ctx.status),
                Availability::Unavailable(_)
            )
        {
            for span in &mut spans {
                span.style = ctx.theme.picker_row_unavailable;
            }
        }
        Line::from(spans)
    }
}

// endregion: --- TuiView

impl AppState {
    pub(crate) fn status_panel_lines(&self, width: u16) -> (&'static str, Vec<Line<'static>>) {
        let lines = self.status_lines().into_iter().map(Line::from).collect();
        ("Status", wrap_panel_lines(lines, width))
    }

    /// The inline-slash list's rows while that picker is open: one row per
    /// option, the selection marked, and each row drawn by the option itself.
    pub(crate) fn inline_slash_lines(
        &self,
        theme: &TuiTheme,
        popup_width: u16,
    ) -> Vec<Line<'static>> {
        if self.picker.render_kind() != Some(PickerRenderKind::InlineSlash) {
            return Vec::new();
        }
        let Some(picker_state) = self.picker.active_state() else {
            return Vec::new();
        };

        // The popup spends two columns on its border and every row spends two on
        // the marker and the gap after it; a row's text takes what is left.
        let text_budget = usize::from(popup_width.saturating_sub(4));
        let unhandled = UnhandledPayload::new("inline slash list");
        picker_state
            .options
            .iter()
            .enumerate()
            .map(|(idx, option)| {
                option.picker_row(PickerRowCtx {
                    selected: idx == picker_state.selection,
                    theme,
                    text_budget,
                    status: &self.status,
                    unhandled: &unhandled,
                })
            })
            .collect()
    }
}
