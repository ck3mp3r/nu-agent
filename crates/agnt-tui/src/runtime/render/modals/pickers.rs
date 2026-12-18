use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    text::Line,
    widgets::{Cell, Row},
};
use unicode_width::UnicodeWidthStr;

use agnt_render::catalog::picker::{
    AGENT_HEADER, LEVEL_HEADER, MODEL_HEADER, THEME_HEADER, THEME_HINT,
};
use agnt_runtime::protocol::picker::{ModelPrice, PriceUnit};

use crate::runtime::panels::{
    AGENT_PICKER_EMPTY_STATE_MESSAGE, MODEL_PICKER_EMPTY_STATE_MESSAGE, PICKER_HIGHLIGHT_SYMBOL,
    REASONING_PICKER_EMPTY_STATE_MESSAGE, THEME_PICKER_EMPTY_STATE_MESSAGE, picker_action_keys,
    picker_details_height_for_inner_height, picker_query_line, popup_title,
};
use crate::runtime::render::frame::{
    ModalPanelKind, modal_rect_for_panel, picker_column_budgets, popup_body_rows,
};
use crate::runtime::render::picker_table::{
    PickerTableLayout, SectionedRows, blank_picker_row, render_picker_table,
};
use crate::runtime::render::{
    PickerFooter, UnhandledPayload, render_empty_state, render_modal_frame, render_popup_hint_row,
};
use crate::runtime::status::format::ellipsize;
use crate::state::PickerPayload;
use crate::view::TuiView;

use crate::runtime::RuntimeCoordinator;

// region:    --- Types

/// The models picker's column constraints: MODEL, CTX, PRICE, the active
/// marker, and the configured marker. Shared with the width unit test so the
/// asserted budgets are the rendered ones.
pub(in crate::runtime::render) const MODEL_PICKER_COLUMNS: [Constraint; 5] = [
    Constraint::Min(20),
    Constraint::Length(6),
    Constraint::Length(16),
    Constraint::Length(1),
    Constraint::Length(1),
];

/// Column spacing of the models picker table, matching the other pickers.
pub(in crate::runtime::render) const MODEL_PICKER_COLUMN_SPACING: u16 = 1;

/// The column the models picker's identity text starts at, counted from the
/// popup's inner edge: the two-cell selection gutter the table reserves for
/// every row plus the two-space indent the identity cell carries. The footer
/// text starts on it too, so the popup has one left edge for the selected row
/// and its footer. The provider heads start one step left, flush on the
/// selection gutter, which reads as the hierarchy step above the rows.
const MODEL_PICKER_TEXT_INDENT: u16 = 4;

/// The column the agent and session tables' first cell starts at, counted from
/// the popup's inner edge: the two-cell selection gutter the table reserves for
/// every row. The agent and session footers start on it too. The session rows
/// carry one further two-space step inside that column, under their day head.
pub(super) const LIST_TEXT_INDENT: u16 = 2;

// endregion: --- Types

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(crate) fn render_model_picker(&self, frame: &mut Frame, area: Rect) {
        let popup = modal_rect_for_panel(area, ModalPanelKind::Models);
        let inner = render_modal_frame(
            frame,
            popup,
            popup_title("Models", Some(picker_action_keys()), None, popup.width),
            &self.theme,
        );
        let Some(picker_state) = self.state.picker.active_state() else {
            return;
        };
        let options = picker_state.filtered();
        // The footer component wraps the selected text, caps it at the ladder
        // value, and bottom-pins its rect against the inner area's last row.
        let reserved_height = picker_details_height_for_inner_height(inner.height);
        let footer_width = popup.width.saturating_sub(2);
        let footer = PickerFooter::measure(
            options
                .get(picker_state.selection)
                .and_then(|selected| match &selected.payload {
                    PickerPayload::Model { identity, .. } => Some(identity.as_str()),
                    _ => None,
                }),
            MODEL_PICKER_TEXT_INDENT,
            footer_width,
            reserved_height,
        );
        let rows = popup_body_rows(inner, footer.height());
        render_popup_hint_row(
            frame,
            rows[0],
            Line::from(picker_query_line(&picker_state.query)),
            &self.theme,
        );

        if options.is_empty() {
            render_empty_state(
                frame,
                rows[1],
                MODEL_PICKER_EMPTY_STATE_MESSAGE,
                &self.theme,
            );
        } else {
            let unhandled = UnhandledPayload::new("model picker");
            // Build rows with provider headers
            // The MODEL column takes the table remainder, so its width comes from
            // the constraints the table solver resolves, the same way the agents
            // picker derives its cell budgets.
            let budgets = picker_column_budgets(
                rows[1].width,
                UnicodeWidthStr::width(PICKER_HIGHLIGHT_SYMBOL) as u16,
                MODEL_PICKER_COLUMN_SPACING,
                &MODEL_PICKER_COLUMNS,
            );
            // The identity cell carries a 2-space indent inside its column, so its
            // text budget is the MODEL column width minus that indent.
            let identity_budget = budgets
                .first()
                .copied()
                .unwrap_or_default()
                .saturating_sub(usize::from(MODEL_PICKER_TEXT_INDENT - LIST_TEXT_INDENT));
            let sectioned = SectionedRows::sectioned(
                &options,
                picker_state.selection,
                &self.theme,
                |opt| {
                    let PickerPayload::Model {
                        identity,
                        configured,
                        context_window,
                        cost,
                        ..
                    } = &opt.payload
                    else {
                        unhandled.warn(&opt.payload);
                        return blank_picker_row(MODEL_PICKER_COLUMNS.len());
                    };
                    let configured = *configured;
                    let context_window = *context_window;
                    let active = if opt.id == self.state.status.identity.active_model.model {
                        "*"
                    } else {
                        ""
                    };
                    // A row is unavailable when the session's consumed tokens do
                    // not fit its context window. The active model is not a
                    // switch target, so it never dims.
                    let unavailable = active.is_empty()
                        && self
                            .state
                            .status
                            .tokens
                            .latest_total_tokens
                            .zip(context_window.map(u64::from))
                            .is_some_and(|(consumed, window)| consumed >= window);
                    let configured_glyph = if configured { "◆" } else { "" };
                    let context_cell = context_window
                        .map(|n| format!("{}k", n / 1000))
                        .unwrap_or_default();
                    let cost_cell = cost.map(|price| price.price_cell()).unwrap_or_default();
                    let mut row = Row::new(vec![
                        Cell::from(format!("  {}", ellipsize(identity, identity_budget))),
                        Cell::from(Line::from(context_cell).right_aligned()),
                        Cell::from(Line::from(cost_cell).right_aligned()),
                        Cell::from(active),
                        Cell::from(configured_glyph),
                    ]);
                    if unavailable {
                        row = row.style(self.theme.picker_row_unavailable);
                    }
                    row
                },
                |opt| match &opt.payload {
                    PickerPayload::Model {
                        provider_display_name,
                        ..
                    } => provider_display_name.clone(),
                    other => {
                        unhandled.warn(other);
                        opt.section.clone().unwrap_or_default()
                    }
                },
            );

            let header = Row::new(vec![
                Cell::from(MODEL_HEADER[0]),
                Cell::from(Line::from(MODEL_HEADER[1]).right_aligned()),
                Cell::from(Line::from(MODEL_HEADER[2]).right_aligned()),
                Cell::from(""),
                Cell::from(""),
            ]);
            render_picker_table(
                frame,
                rows[1],
                header,
                sectioned.rows,
                PickerTableLayout {
                    columns: &MODEL_PICKER_COLUMNS,
                    spacing: MODEL_PICKER_COLUMN_SPACING,
                },
                sectioned.selected,
                &self.theme,
            );
        }

        // The ladder omits the bottom band when the footer claims no rows.
        if let Some(footer_rect) = rows.get(2) {
            footer.render(frame, *footer_rect, &self.theme);
        }
    }

    pub(crate) fn render_model_level_picker(&self, frame: &mut Frame, area: Rect) {
        let popup = modal_rect_for_panel(area, ModalPanelKind::ModelLevels);
        let inner = render_modal_frame(
            frame,
            popup,
            popup_title("Reasoning", Some(picker_action_keys()), None, popup.width),
            &self.theme,
        );
        let Some(picker_state) = self.state.picker.active_state() else {
            return;
        };
        let options = picker_state.filtered();
        let rows = popup_body_rows(inner, 0);
        render_popup_hint_row(
            frame,
            rows[0],
            Line::from(picker_query_line(&picker_state.query)),
            &self.theme,
        );

        if options.is_empty() {
            render_empty_state(
                frame,
                rows[1],
                REASONING_PICKER_EMPTY_STATE_MESSAGE,
                &self.theme,
            );
            return;
        }

        // The Level column absorbs the width left over by the selection column
        // and the column spacing, as the theme picker does.
        let level_budget = rows[1].width.saturating_sub(3) as usize;
        let table_rows = options
            .iter()
            .map(|opt| Row::new(vec![Cell::from(ellipsize(&opt.display, level_budget))]));
        render_picker_table(
            frame,
            rows[1],
            Row::new(LEVEL_HEADER),
            table_rows,
            PickerTableLayout {
                columns: &[Constraint::Min(12)],
                spacing: 1,
            },
            Some(picker_state.selection),
            &self.theme,
        );
    }

    pub(crate) fn render_agent_picker(&self, frame: &mut Frame, area: Rect) {
        let popup = modal_rect_for_panel(area, ModalPanelKind::Agents);
        let inner = render_modal_frame(
            frame,
            popup,
            popup_title("Agent", Some(picker_action_keys()), None, popup.width),
            &self.theme,
        );
        let Some(picker_state) = self.state.picker.active_state() else {
            return;
        };
        let options = picker_state.filtered();
        let reserved_height = picker_details_height_for_inner_height(inner.height);
        let footer_width = popup.width.saturating_sub(2);
        let footer_text = options
            .get(picker_state.selection)
            .and_then(|selected| match &selected.payload {
                PickerPayload::Agent { name, description } => Some(match description {
                    Some(description) => format!("{name} — {description}"),
                    None => name.clone(),
                }),
                _ => None,
            });
        let footer = PickerFooter::measure(
            footer_text.as_deref(),
            LIST_TEXT_INDENT,
            footer_width,
            reserved_height,
        );
        let rows = popup_body_rows(inner, footer.height());
        render_popup_hint_row(
            frame,
            rows[0],
            Line::from(picker_query_line(&picker_state.query)),
            &self.theme,
        );

        if options.is_empty() {
            render_empty_state(
                frame,
                rows[1],
                AGENT_PICKER_EMPTY_STATE_MESSAGE,
                &self.theme,
            );
        } else {
            // The table resolves a selection column, the column spacing, and
            // then the constraints, so derive each cell budget from the width
            // the solver gives that column instead of assuming the two Min
            // columns equalize: below a 46-column table the Description
            // minimum pins that column and the name column takes the remainder.
            let columns = [
                Constraint::Min(12),
                Constraint::Min(20),
                Constraint::Length(1),
            ];
            let selection_width = 2;
            let column_spacing = 1;
            let budgets =
                picker_column_budgets(rows[1].width, selection_width, column_spacing, &columns);
            let name_budget = budgets.first().copied().unwrap_or_default();
            let description_budget = budgets.get(1).copied().unwrap_or_default();
            let unhandled = UnhandledPayload::new("agent picker");
            let table_rows: Vec<Row> = options
                .iter()
                .map(|opt| {
                    let PickerPayload::Agent { name, description } = &opt.payload else {
                        unhandled.warn(&opt.payload);
                        return blank_picker_row(columns.len());
                    };
                    let active = if Some(opt.id.as_str())
                        == self.state.status.identity.active_agent_identity.as_deref()
                    {
                        "*"
                    } else {
                        ""
                    };
                    Row::new(vec![
                        Cell::from(ellipsize(name, name_budget)),
                        Cell::from(ellipsize(
                            description.as_deref().unwrap_or_default(),
                            description_budget,
                        )),
                        Cell::from(active),
                    ])
                })
                .collect();
            render_picker_table(
                frame,
                rows[1],
                Row::new(AGENT_HEADER),
                table_rows,
                PickerTableLayout {
                    columns: &columns,
                    spacing: column_spacing,
                },
                Some(picker_state.selection),
                &self.theme,
            );
        }

        // The ladder omits the bottom band when the footer claims no rows.
        if let Some(footer_rect) = rows.get(2) {
            footer.render(frame, *footer_rect, &self.theme);
        }
    }

    pub(crate) fn render_theme_picker(&self, frame: &mut Frame, area: Rect) {
        let popup = modal_rect_for_panel(area, ModalPanelKind::Themes);
        let inner = render_modal_frame(
            frame,
            popup,
            popup_title("Theme", Some(picker_action_keys()), None, popup.width),
            &self.theme,
        );
        let rows = popup_body_rows(inner, 0);
        render_popup_hint_row(frame, rows[0], Line::from(THEME_HINT), &self.theme);

        let Some(picker_state) = self.state.picker.active_state() else {
            return;
        };
        let options = &picker_state.options;
        if options.is_empty() {
            render_empty_state(
                frame,
                rows[1],
                THEME_PICKER_EMPTY_STATE_MESSAGE,
                &self.theme,
            );
        } else {
            // The Theme column absorbs the width left over by the selection
            // column and the column spacing.
            let theme_budget = rows[1].width.saturating_sub(3) as usize;
            let table_rows = options
                .iter()
                .map(|opt| Row::new(vec![Cell::from(ellipsize(&opt.display, theme_budget))]));
            render_picker_table(
                frame,
                rows[1],
                Row::new(THEME_HEADER),
                table_rows,
                PickerTableLayout {
                    columns: &[Constraint::Min(12)],
                    spacing: 1,
                },
                Some(picker_state.selection),
                &self.theme,
            );
        }
    }
}

// endregion: --- RuntimeCoordinator

// region:    --- TuiView

impl TuiView for ModelPrice {
    /// The cell's bytes: the input rate, a slash, then the output rate, each as
    /// dollars quoted per the unit the price carries. The rounding and the
    /// glyphs are this drawer's, so a format change lands in this file alone.
    fn price_cell(&self) -> String {
        match self.unit {
            PriceUnit::PerMillionTokens => format!("${:.2}/${:.2}", self.input, self.output),
        }
    }
}

// endregion: --- TuiView
