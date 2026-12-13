use crate::policy::Verbosity;

const TRACE_HARD_LIMIT: usize = 8192;
const VERY_VERBOSE_LIMIT: usize = 2048;
const NORMAL_RESULT_LIMIT: usize = 120;

fn truncate_with_ellipsis(input: &str, max: usize) -> String {
    if input.chars().count() <= max {
        return input.to_string();
    }
    let mut s = input.chars().take(max).collect::<String>();
    s.push('…');
    s
}

pub struct ToolEndView<'a> {
    /// The call row the shared projection composed: family prefix, status glyph
    /// and the tool's own call line. This view never rebuilds it, so a live row
    /// and a replayed one cannot drift.
    pub row: &'a str,
    pub verbosity: Verbosity,
    /// Whether the result text under the settled row is drawn: the mode's
    /// content gate, which the surface resolves and this view only honours.
    pub shows_result: bool,
    pub success: bool,
    pub arguments: &'a str,
    pub result: &'a str,
    pub error_kind: Option<&'a str>,
    pub message: Option<&'a str>,
}

impl ToolEndView<'_> {
    pub(crate) fn format(&self) -> String {
        let limit = match self.verbosity {
            Verbosity::Quiet | Verbosity::Normal => NORMAL_RESULT_LIMIT,
            Verbosity::Verbose => usize::MAX,
            Verbosity::VeryVerbose => VERY_VERBOSE_LIMIT,
            Verbosity::Trace => TRACE_HARD_LIMIT,
        };
        let mut out = self.row.to_string();
        // A failure's classification and its sentence ride the row: the cross
        // alone does not say what went wrong.
        if !self.success {
            out.push_str(&format!(
                " kind={} message={}",
                self.error_kind.unwrap_or("unknown"),
                self.message.unwrap_or("")
            ));
        }
        if self.verbosity >= Verbosity::VeryVerbose && !self.arguments.is_empty() {
            out.push_str(&format!(
                "\nargs:\n{}",
                truncate_with_ellipsis(self.arguments, limit)
            ));
        }
        if self.shows_result && !self.result.is_empty() {
            out.push('\n');
            out.push_str(&truncate_with_ellipsis(self.result, limit));
        }
        out
    }
}
