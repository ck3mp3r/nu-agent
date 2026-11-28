//! The diff-row seam: the owner's row kinds, the input grammar, and the
//! comparison text the replay matcher reads.

use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// -- Test Support: the retired per-row surgery, ported verbatim from
// `agnt-tui`'s `normalize_diff_line_for_comparison` (HEAD llm.rs). The seam must
// reproduce it byte for byte.

fn retired_normalize(line: &str) -> String {
    if let Some((_, rhs)) = line.split_once('\u{2502}') {
        let rhs = rhs.trim_start();
        if line.starts_with('+') {
            return format!("+{rhs}");
        }
        if line.starts_with('-') {
            return format!("-{rhs}");
        }
        return format!(" {rhs}");
    }

    line.to_string()
}

fn retired_row_text(row: &ContentLine) -> String {
    retired_normalize(row_text(row).trim())
}

/// The row's spans, concatenated — the projected row as one string.
fn row_text(row: &ContentLine) -> String {
    row.spans.iter().map(|span| span.text.as_str()).collect()
}

// -- Drivers

/// WHEN a raw line opens a unified diff, THE grammar SHALL accept only the three
/// header prefixes at column 0, untrimmed.
#[test]
fn test_render_ir_raw_unidiff_header_is_column_zero_exact() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        ("--- a/x", true),
        ("+++ b/x", true),
        ("@@ -1 +1 @@", true),
        ("diff --git a/x b/x", false),
        (" --- a/x", false),
        ("\t@@ -1", false),
        ("---a/x", false),
        ("---", false),
        ("", false),
    ];

    // -- Exec & Check
    for (line, expected) in cases {
        assert_eq!(
            raw_unidiff_header(line),
            expected,
            "line {line:?} must classify as {expected}"
        );
    }
    Ok(())
}

/// WHEN a projected row's comparison text is taken, THE seam SHALL agree with the
/// retired per-row surgery on every row shape the projector emits.
#[test]
fn test_render_ir_replay_row_text_matches_the_retired_surgery() -> Result<()> {
    // -- Setup & Fixtures: rows of every shape the projector builds, plus the
    // edges the retired surgery handled — a gutter glyph inside the body, a
    // no-newline marker, single-marker prose, and a leading-space row.
    let rows = [
        ContentLine::single("--- a/x".to_string(), StyleHint::Meta),
        ContentLine::single("+++ b/x".to_string(), StyleHint::Meta),
        ContentLine::single("@@ -1 +1 @@".to_string(), StyleHint::DiffHunk),
        ContentLine::single("\\ No newline at end of file".to_string(), StyleHint::Meta),
        ContentLine::single_with_tint(
            "     1      1 \u{2502} context".to_string(),
            StyleHint::Muted,
            DiffTint::Context,
        ),
        ContentLine::single_with_tint(
            "-    1      \u{2502}  removed \u{2502} with a glyph in the body".to_string(),
            StyleHint::Muted,
            DiffTint::Remove,
        ),
        ContentLine::single_with_tint(
            "+          2 \u{2502} added".to_string(),
            StyleHint::Muted,
            DiffTint::Add,
        ),
        ContentLine::single("plain prose".to_string(), StyleHint::Normal),
        ContentLine::single("-".to_string(), StyleHint::DiffRemove),
        ContentLine::single("+".to_string(), StyleHint::DiffAdd),
        ContentLine::single("   ".to_string(), StyleHint::Normal),
        ContentLine::single("  indented prose  ".to_string(), StyleHint::Normal),
        ContentLine::empty(),
    ];

    // -- Exec & Check
    for row in rows {
        assert_eq!(
            row.replay_row_text(),
            retired_row_text(&row),
            "row {:?} must compare byte for byte with the retired surgery",
            row_text(&row)
        );
    }
    Ok(())
}

/// WHEN a projected diff row is classified, THE kind SHALL name its role — and a
/// `Meta` row distinguishes the two roles it carries.
#[test]
fn test_render_ir_diff_row_kind_classifies_projected_rows() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (
            "hunk header",
            ContentLine::single("@@ -1 +1 @@".to_string(), StyleHint::DiffHunk),
            DiffLineKind::HunkHeader,
        ),
        (
            "old file header",
            ContentLine::single("--- a/x".to_string(), StyleHint::Meta),
            DiffLineKind::FileHeader,
        ),
        (
            "new file header",
            ContentLine::single("+++ b/x".to_string(), StyleHint::Meta),
            DiffLineKind::FileHeader,
        ),
        (
            "no-newline marker",
            ContentLine::single("\\ No newline at end of file".to_string(), StyleHint::Meta),
            DiffLineKind::NoNewlineMarker,
        ),
        (
            "context body row",
            ContentLine::single_with_tint(
                "     1      1 \u{2502} context".to_string(),
                StyleHint::Muted,
                DiffTint::Context,
            ),
            DiffLineKind::Body,
        ),
        (
            "removed body row",
            ContentLine::single_with_tint(
                "-    1      \u{2502} removed".to_string(),
                StyleHint::Muted,
                DiffTint::Remove,
            ),
            DiffLineKind::Body,
        ),
        (
            "prose",
            ContentLine::single("plain prose".to_string(), StyleHint::Normal),
            DiffLineKind::Plain,
        ),
        (
            "single marker prose",
            ContentLine::single("-".to_string(), StyleHint::DiffRemove),
            DiffLineKind::Plain,
        ),
        (
            "a fenced code row carrying a header",
            ContentLine::from_spans(vec![
                Span::normal("    ".to_string()),
                Span::normal("--- a/x".to_string()),
            ]),
            DiffLineKind::FileHeader,
        ),
        (
            "a meta row that is neither header nor marker",
            ContentLine::single("meta prose".to_string(), StyleHint::Meta),
            DiffLineKind::Plain,
        ),
        ("empty row", ContentLine::empty(), DiffLineKind::Plain),
    ];

    // -- Exec & Check
    for (case, row, expected) in cases {
        assert_eq!(row.diff_row_kind(), expected, "case '{case}'");
    }
    Ok(())
}
