pub use agnt_kernel::ToolName;

// region:    --- Modules

mod diff;
mod style_hint;

pub(crate) use diff::annotate_diff_hint;
pub use diff::{DiffLineKind, raw_unidiff_header, replay_line_text};
pub use style_hint::{SpanInk, StyleHint};

// endregion: --- Modules

/// What kind of content a section carries. The drawer's own classification:
/// how a section is projected and styled is this crate's business, not the
/// producer's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentKind {
    Diff {
        language: String,
        path: String,
    },
    Code {
        language: String,
    },
    Plain,
    /// Preformatted terminal text a producer already rendered — a plugin tool's
    /// own output. Monospace, one row per source line, no reflow and no syntax
    /// highlighting, banded like code: it is neither source code with a language
    /// nor prose to rewrap, so it is a kind of its own.
    Verbatim,
}

impl ContentKind {
    /// The language marker this content kind carries; empty for plain and
    /// verbatim content.
    pub fn language(&self) -> &str {
        match self {
            Self::Diff { language, .. } | Self::Code { language } => language,
            Self::Plain | Self::Verbatim => "",
        }
    }
}

/// The counters a display section reports, as the drawer reads them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplayStats {
    pub files_changed: Option<usize>,
    pub insertions: Option<usize>,
    pub deletions: Option<usize>,
    pub diff_truncated: Option<bool>,
    pub omitted_files: Option<usize>,
    pub omitted_hunks: Option<usize>,
}

impl DisplayStats {
    /// The stats row a display section renders: one line, or `None` when no
    /// field carries a value. The row renders from this one formatting, so the
    /// restored preview rows match the live completion path.
    pub fn stats_row(&self) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(files_changed) = self.files_changed {
            parts.push(format!("files={files_changed}"));
        }
        if let Some(insertions) = self.insertions {
            parts.push(format!("+{insertions}"));
        }
        if let Some(deletions) = self.deletions {
            parts.push(format!("-{deletions}"));
        }
        if let Some(true) = self.diff_truncated {
            parts.push("truncated=true".to_string());
        }
        if let Some(omitted_files) = self.omitted_files {
            parts.push(format!("omitted={omitted_files}"));
        }
        if let Some(omitted_hunks) = self.omitted_hunks {
            parts.push(format!("hunks_omitted={omitted_hunks}"));
        }
        (!parts.is_empty()).then(|| parts.join(" "))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageRole {
    User,
    Assistant,
}

/// What a notice row is.
///
/// A notice row is a persisted system line: transcript content, drawn once live
/// and drawn the same way when a session replays it. A footer warning is
/// transient status-line state and never becomes a row, so the drawer's notice
/// vocabulary has the one kind and no conversion from a record's transient
/// kinds exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    System,
}

/// A pre-execution preview display (edit diff, nu code). Produced by
/// `Previewable::preview()` on the tool type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    pub title: Option<String>,
    pub sections: Vec<DisplaySection>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplaySection {
    pub label: Option<String>,
    pub kind: ContentKind,
    pub content: String,
    pub stats: Option<DisplayStats>,
}

impl Display {
    /// One diff section over `path`: the body the caller holds, and the stats row
    /// it derived — `None` when no producer stated any.
    ///
    /// The section's language marker is the coarse `diff` its kind already names,
    /// so every diff display carries the same one and no caller spells it. A
    /// secondary constructor of the display it builds, not a service beside it.
    pub(crate) fn diff(path: String, diff: String, stats: Option<DisplayStats>) -> Self {
        Self {
            title: None,
            sections: vec![DisplaySection {
                label: None,
                kind: ContentKind::Diff {
                    language: "diff".to_string(),
                    path,
                },
                content: diff,
                stats,
            }],
        }
    }

    /// One preformatted-text section: terminal text a producer already rendered.
    /// The drawer adds no language and no highlight — the section's kind says how
    /// to paint it, and its content is the producer's own text.
    pub(crate) fn verbatim(content: String) -> Self {
        Self {
            title: None,
            sections: vec![DisplaySection {
                label: None,
                kind: ContentKind::Verbatim,
                content,
                stats: None,
            }],
        }
    }

    /// One code section in `language`: a producer's text, painted as code under
    /// the language marker the section's kind carries. The caller names the
    /// language — unlike a diff, code has no coarse marker of its own.
    pub(crate) fn code(language: &str, content: String) -> Self {
        Self {
            title: None,
            sections: vec![DisplaySection {
                label: None,
                kind: ContentKind::Code {
                    language: language.to_string(),
                },
                content,
                stats: None,
            }],
        }
    }

    /// Whether this display paints as a banded block: any section carries a diff,
    /// code or preformatted text, so the rows sit on the code region with its
    /// padding rows. A display of plain sections only reads as prose and stays
    /// bare.
    ///
    /// This is the display's own rendering decision, not a surface's: the surface
    /// paints what [`Display::render`](crate::catalog::DisplayRender) hands it, and
    /// the planner that sizes an entry's close reads the same signal here.
    pub(crate) fn bands(&self) -> bool {
        self.sections
            .iter()
            .any(|section| !matches!(section.kind, ContentKind::Plain))
    }

    /// Returns true when any section carries diff content. A diff body paints
    /// its row tints on whatever surface it sits on, and it closes with one
    /// blank row before the next tool call — the row a diff display owes
    /// between itself and its neighbour.
    pub fn has_diff(&self) -> bool {
        self.sections
            .iter()
            .any(|section| matches!(section.kind, ContentKind::Diff { .. }))
    }

    /// Project this display into content lines: the title row (when the
    /// producer set one), each section's `label (language)` row (when the
    /// producer set a label), its stats row, and its projected content. The
    /// producer decides what is redundant — the renderer never inspects tool
    /// identity.
    ///
    /// A banded display's rows carry the code surface, so the drawer paints the
    /// block the pane paints; a display of plain sections reads as prose and
    /// names no surface.
    ///
    /// This is the single display projection: the tool block's preview path
    /// and the TUI's preview block both call it, so the two cannot drift apart.
    pub fn project_lines(&self) -> Vec<ContentLine> {
        let mut lines = Vec::new();
        if let Some(title) = &self.title {
            lines.push(ContentLine::single(title.clone(), StyleHint::Normal));
        }

        for section in &self.sections {
            if let Some(label) = &section.label {
                lines.push(ContentLine::single(
                    format!("{} ({})", label, section.kind.language()),
                    StyleHint::Normal,
                ));
            }
            if let Some(stats_line) = section.stats.as_ref().and_then(DisplayStats::stats_row) {
                lines.push(ContentLine::single(stats_line, StyleHint::Muted));
            }
            match &section.kind {
                ContentKind::Diff { language, .. } => {
                    lines.extend(crate::transcript::markdown::project_diff_lines(
                        &section.content,
                        language,
                    ));
                }
                ContentKind::Code { language } => {
                    lines.extend(crate::transcript::markdown::project_code_block_lines(
                        language,
                        &section.content,
                    ));
                }
                ContentKind::Plain => lines.push(ContentLine::single(
                    section.content.clone(),
                    StyleHint::Normal,
                )),
                ContentKind::Verbatim => lines.extend(
                    crate::transcript::markdown::project_verbatim_lines(&section.content),
                ),
            }
        }
        if self.bands() {
            return lines
                .into_iter()
                .map(|line| line.with_surface(RowSurface::Code))
                .collect();
        }
        lines
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub hint: StyleHint,
}

impl Span {
    pub fn new(text: String, hint: StyleHint) -> Self {
        Self { text, hint }
    }

    pub fn normal(text: String) -> Self {
        Self {
            text,
            hint: StyleHint::Normal,
        }
    }

    pub fn emphasis(text: String) -> Self {
        Self {
            text,
            hint: StyleHint::Emphasis,
        }
    }

    pub fn meta(text: String) -> Self {
        Self {
            text,
            hint: StyleHint::Meta,
        }
    }

    pub fn muted(text: String) -> Self {
        Self {
            text,
            hint: StyleHint::Muted,
        }
    }
}

/// Line-level diff background tint. The renderer applies the tint to the
/// whole row while each span keeps its own foreground syntax color. `None`
/// (no tint) is represented by `Option<DiffTint>` being `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffTint {
    Add,
    Remove,
    Context,
}

/// The surface a row sits on, named as the theme slot that paints it.
///
/// The name is the whole datum: a surface resolves it against its own theme and
/// paints the row's cells with that slot. A row that names no surface sits on
/// the pane's own background, which every surface paints under every row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowSurface {
    /// The user turn's surface: under every row of the block and its margin.
    User,
    /// A banded code or diff region: every row it paints, margins included.
    Code,
}

/// A single projected content row. `hang_indent` is the number of display
/// columns the line's leading marker occupies; when the line wraps, the
/// renderer indents continuation rows by this amount so list item text stays
/// aligned under the marker text. `diff_tint` is the optional
/// line-level diff background; `None` means no diff background. `surface` names
/// the row's own surface, or `None` for the pane's background.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ContentLine {
    pub spans: Vec<Span>,
    pub hang_indent: usize,
    pub diff_tint: Option<DiffTint>,
    pub surface: Option<RowSurface>,
}

impl ContentLine {
    pub fn single(text: String, hint: StyleHint) -> Self {
        Self {
            spans: vec![Span::new(text, hint)],
            hang_indent: 0,
            diff_tint: None,
            surface: None,
        }
    }

    pub fn from_spans(spans: Vec<Span>) -> Self {
        Self {
            spans,
            hang_indent: 0,
            diff_tint: None,
            surface: None,
        }
    }

    pub fn single_with_tint(text: String, hint: StyleHint, diff_tint: DiffTint) -> Self {
        Self {
            spans: vec![Span::new(text, hint)],
            hang_indent: 0,
            diff_tint: Some(diff_tint),
            surface: None,
        }
    }

    pub(crate) fn empty() -> Self {
        Self {
            spans: vec![],
            hang_indent: 0,
            diff_tint: None,
            surface: None,
        }
    }

    /// This row on `surface`: the slot the drawer paints behind the row's cells.
    pub(crate) fn with_surface(mut self, surface: RowSurface) -> Self {
        self.surface = Some(surface);
        self
    }

    /// One visual row of this line: `spans` are the row's own share of the text,
    /// already broken by the wrapper, so the line's hang indent is spent and its
    /// surface and tint stay with it.
    pub(crate) fn wrapped_row(&self, spans: Vec<Span>) -> Self {
        Self {
            spans,
            hang_indent: 0,
            diff_tint: self.diff_tint.clone(),
            surface: self.surface,
        }
    }
}
