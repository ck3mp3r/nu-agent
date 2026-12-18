use std::borrow::Cow;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub(crate) use agnt_render::footer::SPINNER_CADENCE_MS;
pub(crate) use agnt_render::footer::{format_pwd, status_indicator};

/// Collapse every line break and tab to a single space and drop the remaining
/// C0 control bytes, so a multi-line reason paints on one terminal row.
pub(crate) fn single_line_sanitized(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' if chars.peek() == Some(&'\n') => {
                chars.next();
                out.push(' ');
            }
            '\t' | '\n' | '\r' => out.push(' '),
            ch if is_c0_control(ch) => {}
            ch => out.push(ch),
        }
    }
    out
}

pub(in crate::runtime) fn ellipsize(input: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }

    let input = without_c0_controls(input);
    let input = input.as_ref();

    if UnicodeWidthStr::width(input) <= max_chars {
        return input.to_string();
    }

    if max_chars == 1 {
        return "…".to_string();
    }

    let keep = max_chars - 1;
    let mut out = String::new();
    let mut width = 0usize;
    for ch in input.chars() {
        let char_width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if width + char_width > keep {
            break;
        }
        width += char_width;
        out.push(ch);
    }
    out.push('…');
    out
}

// region:    --- Support

/// True for a C0 control byte or DEL. Neither has a cell of its own, so a
/// string that carries one cannot be a single terminal row.
fn is_c0_control(ch: char) -> bool {
    ch < '\u{20}' || ch == '\u{7f}'
}

fn without_c0_controls(text: &str) -> Cow<'_, str> {
    if text.chars().any(is_c0_control) {
        Cow::Owned(text.chars().filter(|ch| !is_c0_control(*ch)).collect())
    } else {
        Cow::Borrowed(text)
    }
}

// endregion: --- Support
