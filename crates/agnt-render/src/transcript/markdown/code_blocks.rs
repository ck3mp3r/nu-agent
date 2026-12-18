use crate::transcript::ir::StyleHint;

use super::super::highlight::{HighlightRequest, SyntaxTokenChannel, highlight_source_tokens};

#[derive(Debug, Clone)]
pub(super) struct CodeBlockState {
    pub(super) language_hint: Option<String>,
    pub(super) source: String,
}

impl SyntaxTokenChannel {
    /// The style hint a token of this channel paints. The channel is the
    /// highlight engine's classification; the hint is the drawer's style
    /// vocabulary, so the map is the channel's own and the projection only asks
    /// for it.
    pub(crate) fn style_hint(self) -> StyleHint {
        match self {
            Self::Keyword => StyleHint::MdCodeKeyword,
            Self::Type => StyleHint::MdCodeType,
            Self::Function => StyleHint::MdCodeFunction,
            Self::Variable => StyleHint::MdCodeVariable,
            Self::Constant => StyleHint::MdCodeConstant,
            Self::String => StyleHint::MdCodeString,
            Self::Number => StyleHint::MdCodeNumber,
            Self::Operator => StyleHint::MdCodeOperator,
            Self::Punctuation => StyleHint::MdCodePunctuation,
            Self::Comment => StyleHint::MdCodeComment,
            Self::Plain => StyleHint::MdCodePlain,
        }
    }
}

pub(super) fn fence_language_hint(kind: pulldown_cmark::CodeBlockKind<'_>) -> Option<String> {
    match kind {
        pulldown_cmark::CodeBlockKind::Fenced(label) => {
            let label = label
                .split_ascii_whitespace()
                .next()
                .unwrap_or_default()
                .trim();
            if label.is_empty() {
                None
            } else {
                Some(label.to_string())
            }
        }
        pulldown_cmark::CodeBlockKind::Indented => None,
    }
}

pub(super) fn highlighted_code_lines(block: &CodeBlockState) -> Vec<Vec<(String, StyleHint)>> {
    if block.source.is_empty() {
        return Vec::new();
    }

    highlight_source_tokens(HighlightRequest {
        language_hint: block.language_hint.as_deref(),
        source: &block.source,
    })
    .into_iter()
    .map(|token_line| {
        token_line
            .into_iter()
            .map(|token| (token.text, token.channel.style_hint()))
            .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>()
}
