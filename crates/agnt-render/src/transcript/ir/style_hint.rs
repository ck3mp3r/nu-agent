//! The hint vocabulary: what one span of a projected row is, named as the theme
//! slot that paints it.
//!
//! A producer names a hint and never a color; a surface resolves the hint against
//! its own theme. The hints below the markdown block are the transcript's own
//! roles — statuses, lanes, and the chrome both surfaces share.
//!
//! The resolution itself is here too: [`StyleHint::ink`] is the one map from a
//! role to a theme slot and a modifier set, so the drawer's escape and the pane's
//! style are two translations of one answer and cannot disagree about a role.

use crate::theme::{Color, Theme};

// region:    --- Types

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StyleHint {
    Normal,
    Emphasis,
    Meta,
    Muted,
    Success,
    Error,
    /// A turn in flight: the running status mark.
    StatusRunning,
    /// The idle status mark: a call that was cancelled or has not settled.
    StatusIdle,
    /// The focus accent: the branch a session works on, a picker's chosen row, and
    /// the frame of the block that takes the keys.
    Focus,
    /// The user lane's accent.
    RoleUser,
    /// The agent a session runs as.
    RoleAssistant,
    /// The tool lane's accent.
    RoleTool,
    /// The notice lane's accent.
    RoleNotice,
    /// The separator between two named facts.
    RoleSeparator,
    /// The user lane's gutter marker: its accent, dimmed so the rail reads as
    /// chrome rather than as content. The `Marker*` roles are the only ones in
    /// this vocabulary that dim, and the only writers of `SpanInk::dim`.
    MarkerUser,
    /// The tool lane's marker: its accent, dimmed.
    MarkerTool,
    /// The notice lane's marker: its accent, dimmed.
    MarkerNotice,
    /// The banner lane's marker: its accent, dimmed.
    MarkerBanner,
    /// The prose lanes' marker: the muted slot, dimmed.
    MarkerMuted,
    /// A picker's section head: the title above the rows it groups.
    SectionHead,
    /// Banner text: the session's opening logo.
    Banner,
    DiffAdd,
    DiffRemove,
    DiffHunk,
    Cancelled,
    MdBold,
    MdItalic,
    MdBoldItalic,
    MdInlineCode,
    MdCodeKeyword,
    MdCodeType,
    MdCodeFunction,
    MdCodeVariable,
    MdCodeConstant,
    MdCodeString,
    MdCodeNumber,
    MdCodeOperator,
    MdCodePunctuation,
    MdCodeComment,
    MdCodePlain,
    MdHeading(u8),
    MdLink,
    MdLinkUrl,
    MdQuote,
    MdListMarker,
}

// endregion: --- Types

// region:    --- Ink

/// The ink one span role wears: the theme slot that paints its foreground and
/// the modifiers it carries.
///
/// A slot is always named: a role that inherits its lane's ink answers the lane's
/// own slot, resolved by the caller, so neither surface ever decides that a span
/// has no colour of its own.
///
/// `dim` has one writer family: the `StyleHint::Marker*` roles, the lane gutter's
/// markers. No text role dims, because the dim belongs to the rail's chrome and
/// not to a word: the `Meta` and `Muted` slots are a colour, and a text span that
/// carried their dim would be a second, silent decision about the entry's content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanInk {
    pub fg: Color,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
}

impl StyleHint {
    /// The ink this role paints, given the lane's own text slot `base`.
    pub fn ink(&self, theme: &Theme, base: Color) -> SpanInk {
        let markdown = &theme.markdown;
        match self {
            // The role names no slot of its own: it takes the ink it sits in.
            Self::Normal | Self::Emphasis | Self::Cancelled | Self::MdCodePlain => ink(base),
            Self::Meta | Self::Muted => ink(theme.muted),
            Self::Success | Self::DiffAdd => ink(theme.success),
            Self::Error | Self::DiffRemove => ink(theme.error),
            Self::StatusRunning => ink(theme.running),
            Self::StatusIdle => ink(theme.idle),
            Self::Focus => ink(theme.focus),
            Self::RoleUser => ink(theme.user_accent),
            Self::RoleAssistant => ink(theme.assistant),
            Self::RoleTool => ink(theme.accent),
            Self::RoleNotice => ink(theme.notice),
            Self::RoleSeparator => ink(theme.separator),
            // The rail's markers: the lane accent, dimmed, so the gutter reads as
            // chrome in the lane's colour on both surfaces.
            Self::MarkerUser => ink(theme.user_accent).dim(),
            Self::MarkerTool => ink(theme.accent).dim(),
            Self::MarkerNotice => ink(theme.notice).dim(),
            Self::MarkerBanner => ink(theme.banner).dim(),
            Self::MarkerMuted => ink(theme.muted).dim(),
            Self::Banner => ink(theme.banner),
            // A section head and a hunk header: the notice slot, carried by its
            // weight alone.
            Self::SectionHead | Self::DiffHunk => ink(theme.notice).bold(),
            Self::MdBold => ink(markdown.emphasis).bold(),
            Self::MdItalic => ink(markdown.emphasis).italic(),
            Self::MdBoldItalic => ink(markdown.emphasis).bold().italic(),
            Self::MdHeading(level) => {
                // Index 0 is the generic heading slot; 1..=6 are the levels.
                let index = if (1..=6).contains(level) {
                    usize::from(*level)
                } else {
                    0
                };
                ink(markdown.heading[index]).bold()
            }
            Self::MdInlineCode => ink(markdown.inline_code),
            Self::MdCodeKeyword => ink(markdown.code_keyword),
            Self::MdCodeType => ink(markdown.code_type),
            Self::MdCodeFunction => ink(markdown.code_function),
            Self::MdCodeVariable => ink(markdown.code_variable),
            Self::MdCodeConstant => ink(markdown.code_constant),
            Self::MdCodeString => ink(markdown.code_string),
            Self::MdCodeNumber => ink(markdown.code_number),
            Self::MdCodeOperator => ink(markdown.code_operator),
            Self::MdCodePunctuation => ink(markdown.code_punctuation),
            Self::MdCodeComment => ink(markdown.code_comment).italic(),
            Self::MdLink => ink(markdown.link),
            Self::MdLinkUrl => ink(markdown.link_url).italic().underline(),
            Self::MdQuote => ink(markdown.quote),
            Self::MdListMarker => ink(markdown.list_marker),
        }
    }
}

/// The ink of `fg` alone, with no modifier.
fn ink(fg: Color) -> SpanInk {
    SpanInk {
        fg,
        bold: false,
        dim: false,
        italic: false,
        underline: false,
    }
}

impl SpanInk {
    /// This ink, dim.
    fn dim(self) -> Self {
        Self { dim: true, ..self }
    }

    /// This ink, bold.
    fn bold(self) -> Self {
        Self { bold: true, ..self }
    }

    /// This ink, italic.
    fn italic(self) -> Self {
        Self {
            italic: true,
            ..self
        }
    }

    /// This ink, underlined.
    fn underline(self) -> Self {
        Self {
            underline: true,
            ..self
        }
    }
}

// endregion: --- Ink
