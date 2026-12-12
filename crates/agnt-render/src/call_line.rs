//! The call text: the one summary a surface draws for a tool call, derived from
//! the call's name and raw arguments.
//!
//! Display, not data. A call's record carries the name and the raw arguments and
//! nothing else; every drawer derives the text from those, and no field, cache,
//! or record stores the result. Each tool's summary lives with its view
//! ([`crate::tool_view`]), so a surface resolves the view once and calls
//! `call_text` on it — there is no second dispatch here, and this text carries no
//! prefix of its own: the drawer's `call_line` decides the prefix per tool.

use crate::tool_args::{
    nu_command_from_args, parse_json_string_field, parse_json_usize_field, summarize_tool_arguments,
};
use agnt_kernel::builtin::NU_DEFAULT_TIMEOUT_SECONDS;

// region:    --- Support

/// `{path}`, or `{path}:{first}-{last}` when the call names a window. Line
/// numbers are 1-based, so the window is inclusive: the last line is the offset
/// plus the limit, less one. A limit of zero, or an offset with no limit, names
/// the offset alone.
pub(crate) fn read(arguments: &str) -> String {
    let Some(path) = parse_json_string_field(arguments, "path") else {
        return summarize_tool_arguments(arguments);
    };
    match (
        parse_json_usize_field(arguments, "offset"),
        parse_json_usize_field(arguments, "limit"),
    ) {
        (Some(offset), Some(limit)) if limit >= 1 => {
            format!("{path}:{offset}-{}", offset.saturating_add(limit - 1))
        }
        (Some(offset), _) => format!("{path}:{offset}"),
        (None, _) => path,
    }
}

/// `{path} (diff)`: an edit always changes the file it names.
pub(crate) fn edit(arguments: &str) -> String {
    let Some(path) = parse_json_string_field(arguments, "path") else {
        return summarize_tool_arguments(arguments);
    };
    format!("{path} (diff)")
}

/// `{pattern}`, joined with the directory the call searched in.
pub(crate) fn glob(arguments: &str) -> String {
    let Some(pattern) = parse_json_string_field(arguments, "pattern") else {
        return summarize_tool_arguments(arguments);
    };
    let path = parse_json_string_field(arguments, "path").unwrap_or_else(|| ".".to_string());
    if path == "." {
        return pattern;
    }
    format!("{path}/{pattern}")
}

/// `"{pattern}"` with the searched location appended when the call names one:
/// a bare directory, or a directory plus glob.
pub(crate) fn grep(arguments: &str) -> String {
    let Some(pattern) = parse_json_string_field(arguments, "pattern") else {
        return summarize_tool_arguments(arguments);
    };
    let path = parse_json_string_field(arguments, "path").unwrap_or_else(|| ".".to_string());
    let glob = parse_json_string_field(arguments, "glob");

    let location = match (glob, path.as_str()) {
        (Some(glob), ".") => glob,
        (Some(glob), path) => format!("{path}/{glob}"),
        (None, ".") => String::new(),
        (None, path) => path.to_string(),
    };

    if location.is_empty() {
        format!("\"{pattern}\"")
    } else {
        format!("\"{pattern}\" {location}")
    }
}

/// `{method} {url}`, the method defaulting to GET.
pub(crate) fn http(arguments: &str) -> String {
    let Some(url) = parse_json_string_field(arguments, "url") else {
        return summarize_tool_arguments(arguments);
    };
    let method = parse_json_string_field(arguments, "method").unwrap_or_else(|| "GET".to_string());
    format!("{method} {url}")
}

/// `⏱ {timeout}s`: the command renders in the preview block, so the call text
/// carries only the time the command is allowed to run for.
pub(crate) fn nu(arguments: &str) -> String {
    let Some(bound) = nu_bound(arguments) else {
        return summarize_tool_arguments(arguments);
    };
    format!("⏱ {bound}s")
}

/// The bound a `nu` call gave itself, in seconds: the call's own
/// `timeout_seconds`, or the shared default.
///
/// `None` when the call names no command: that call has no clock to bound, so
/// its rail keeps the generic arguments summary.
pub(crate) fn nu_bound(arguments: &str) -> Option<usize> {
    nu_command_from_args(arguments)?;
    Some(
        parse_json_usize_field(arguments, "timeout_seconds")
            .unwrap_or(NU_DEFAULT_TIMEOUT_SECONDS as usize),
    )
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../test/call_line.rs"]
mod call_line_test;

// endregion: --- Tests
