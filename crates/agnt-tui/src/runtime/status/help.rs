use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use agnt_render::transcript::ir::ContentLine;

use crate::rendering::theme::TuiTheme;
use crate::runtime::panels::{slice_line_spans, wrap_at_ascii_spaces, wrap_panel_lines};
use crate::runtime::render::UnhandledPayload;
use crate::state::{
    AppState, Availability, CommandAvailability, PickerOption, PickerPayload, PickerRenderKind,
};
use crate::view::{PickerRowCtx, TuiView};
use crate::widgets::text::hint_style;

use super::content::{StatusFact, StatusInk, StatusSegment};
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
            // The list sits over the dimmed transcript, so its own rows read at
            // full contrast: the command in the bright input ink, its summary in
            // the muted one, and no dim on either.
            PickerPayload::Slash { command, .. } => vec![
                marker_span,
                Span::raw(" "),
                Span::styled(command.label().to_string(), ctx.theme.input_text),
                Span::raw(" — "),
                Span::styled(command.summary().to_string(), ctx.theme.subtle_meta),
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
                    Span::styled(label, ctx.theme.input_text),
                ];
                if let Some(hint) = hint {
                    row_spans.push(Span::raw(" — "));
                    row_spans.push(Span::styled(hint, ctx.theme.subtle_meta));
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
    /// The Status panel's title and rows at `width`: one label column in the meta
    /// ink, each fact's value in the emphasized ink wrapped at the value column,
    /// its muted details beside it.
    pub(crate) fn status_panel_lines(
        &self,
        width: u16,
        theme: &TuiTheme,
    ) -> (&'static str, Vec<Line<'static>>) {
        (
            "Status",
            status_fact_lines(&self.status_facts(), width, theme),
        )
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

// region:    --- Support

/// The blank columns between the Status label column and its values.
const STATUS_LABEL_GAP: usize = 1;

/// The Status panel's rows: one shared label column in the meta ink, each fact's
/// entries wrapped at the value column, continuation rows indented to it.
fn status_fact_lines(facts: &[StatusFact], width: u16, theme: &TuiTheme) -> Vec<Line<'static>> {
    let label_col = facts
        .iter()
        .map(|fact| status_label_width(fact.label, fact.note.as_deref()))
        .max()
        .unwrap_or(0);
    let value_col = label_col + STATUS_LABEL_GAP;
    let value_budget = usize::from(width).saturating_sub(value_col);

    let mut lines = Vec::new();
    for fact in facts {
        let mut labelled = false;
        for entry in &fact.entries {
            for spans in status_entry_rows(entry, value_budget, theme) {
                let mut row = Vec::with_capacity(spans.len() + 3);
                if labelled {
                    row.push(Span::raw(" ".repeat(value_col)));
                } else {
                    labelled = true;
                    row.extend(status_label_spans(fact, label_col, theme));
                    row.push(Span::raw(" ".repeat(STATUS_LABEL_GAP)));
                }
                row.extend(spans);
                lines.push(Line::from(row));
            }
        }
    }
    lines
}

/// The columns a fact's label cell takes: the label alone, or the label and its
/// note.
fn status_label_width(label: &str, note: Option<&str>) -> usize {
    let label_width = UnicodeWidthStr::width(label);
    match note {
        Some(note) => label_width + 1 + UnicodeWidthStr::width(note),
        None => label_width,
    }
}

/// One fact's label cell: the label in the meta ink, its note in the detail
/// ink beside it, and the padding out to the shared label column.
fn status_label_spans(fact: &StatusFact, label_col: usize, theme: &TuiTheme) -> Vec<Span<'static>> {
    let mut spans = vec![Span::styled(fact.label, theme.subtle_meta)];
    if let Some(note) = &fact.note {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(note.clone(), theme.tool_meta));
    }
    let used = status_label_width(fact.label, fact.note.as_deref());
    spans.push(Span::raw(" ".repeat(label_col.saturating_sub(used))));
    spans
}

/// One Status entry painted as one span row per wrapped line of its value: the
/// wrap breaks at spaces and splits an overlong word at the column boundary, and
/// each row keeps the inks of the segments its byte range covers.
fn status_entry_rows(
    entry: &[StatusSegment],
    value_budget: usize,
    theme: &TuiTheme,
) -> Vec<Vec<Span<'static>>> {
    let joined: String = entry.iter().map(|segment| segment.text.as_str()).collect();
    let rows = if joined.is_empty() {
        vec![String::new()]
    } else {
        wrap_at_ascii_spaces(&joined, u16::try_from(value_budget).unwrap_or(u16::MAX))
    };
    let styled: Vec<Span<'static>> = entry
        .iter()
        .map(|segment| Span::styled(segment.text.clone(), status_ink(theme, segment.ink)))
        .collect();
    let mut cursor = 0usize;
    rows.iter()
        .map(|row| {
            let Some(start) = joined[cursor..].find(row.as_str()).map(|rel| cursor + rel) else {
                return vec![Span::raw(row.clone())];
            };
            let end = start + row.len();
            cursor = end;
            slice_line_spans(&styled, start, end)
        })
        .collect()
}

/// The style a Status segment's role names on this surface.
fn status_ink(theme: &TuiTheme, ink: StatusInk) -> Style {
    match ink {
        StatusInk::Value => theme.input_text,
        StatusInk::Detail => theme.tool_meta,
    }
}

// endregion: --- Support
