//! The parsers the rule config and the overlay share: one action value, one glob.

use super::decision::PermissionAction;

pub(super) fn value_to_action(value: &serde_json::Value) -> Result<PermissionAction, String> {
    let action_str = value
        .as_str()
        .ok_or_else(|| "permission action must be a string".to_string())?;
    PermissionAction::from_str(action_str)
        .ok_or_else(|| format!("invalid permission action '{action_str}'"))
}

pub(super) fn toml_value_to_action(value: &toml::Value) -> Result<PermissionAction, String> {
    let action_str = value
        .as_str()
        .ok_or_else(|| "permission action must be a string".to_string())?;
    PermissionAction::from_str(action_str)
        .ok_or_else(|| format!("invalid permission action '{action_str}'"))
}

fn pattern_specificity(pattern: &str) -> usize {
    pattern.chars().filter(|ch| *ch != '*').count()
}

pub(super) fn match_pattern<'a>(
    candidate: &str,
    rules: &'a [(String, PermissionAction)],
) -> Option<(&'a str, PermissionAction)> {
    rules
        .iter()
        .filter_map(|(pattern, action)| {
            if glob_match(pattern.as_str(), candidate) {
                Some((pattern.as_str(), *action))
            } else {
                None
            }
        })
        .max_by_key(|(pattern, _)| pattern_specificity(pattern))
}

fn glob_match(pattern: &str, input: &str) -> bool {
    if pattern == "*" {
        return true;
    }

    let mut pat_rest = pattern;
    let mut input_rest = input;
    let mut backtrack_pat = None;
    let mut backtrack_input = None;

    while !input_rest.is_empty() {
        if let Some(stripped) = pat_rest.strip_prefix('*') {
            pat_rest = stripped;
            backtrack_pat = Some(pat_rest);
            backtrack_input = Some(input_rest);
            continue;
        }

        if let Some((p_ch, p_next)) = split_first_char(pat_rest)
            && let Some((i_ch, i_next)) = split_first_char(input_rest)
            && p_ch == i_ch
        {
            pat_rest = p_next;
            input_rest = i_next;
            continue;
        }

        if let (Some(saved_pat), Some(saved_input)) = (backtrack_pat, backtrack_input)
            && let Some((_, next_input)) = split_first_char(saved_input)
        {
            pat_rest = saved_pat;
            input_rest = next_input;
            backtrack_input = Some(next_input);
            continue;
        }

        return false;
    }

    while let Some(stripped) = pat_rest.strip_prefix('*') {
        pat_rest = stripped;
    }
    pat_rest.is_empty()
}

fn split_first_char(input: &str) -> Option<(char, &str)> {
    let mut chars = input.chars();
    let first = chars.next()?;
    Some((first, chars.as_str()))
}

pub(super) fn path_segment(input: &str) -> String {
    input.replace('.', "\\.")
}
