//! The labels this drawer writes into the hook envelope.
//!
//! A hook envelope is a surface of its own: an external script reads it, so the
//! bytes it carries are spelled here, at the drawer. The record holds the call
//! and nothing else — every label is derived on use and never stored there.
//!
//! The `agnt-render` drawer spells the same label for a terminal. A hook
//! envelope is written by the runtime, which may depend on the kernel and on
//! storage alone, so the two drawers cannot share one implementation; each one
//! pins its own bytes with a test.

use agnt_kernel::ToolCall;

// region:    --- Traits

/// The tool label the permission envelope writes: the tool's name, and the
/// arguments it was called with as `key=value` pairs in key order.
pub(crate) trait ToolLabel {
    fn tool_label(&self) -> String;
}

// endregion: --- Traits

// region:    --- Impls

impl ToolLabel for ToolCall {
    fn tool_label(&self) -> String {
        let Ok(arguments) = serde_json::from_str::<serde_json::Value>(&self.arguments) else {
            return self.name.0.clone();
        };
        let Some(object) = arguments.as_object() else {
            return self.name.0.clone();
        };
        let mut entries: Vec<(String, String)> = Vec::new();
        for (key, value) in object {
            if value.is_null() {
                continue;
            }
            entries.push((key.clone(), format_arg_value(value)));
        }
        if entries.is_empty() {
            return self.name.0.clone();
        }
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        let arguments = entries
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("{}({arguments})", self.name.0)
    }
}

// endregion: --- Impls

// region:    --- Support

/// One argument value, as the label shows it. A string is written as itself, a
/// scalar as its JSON text, and a composite as compact JSON; any value longer
/// than 60 characters is cut there and marked with an ellipsis.
fn format_arg_value(value: &serde_json::Value) -> String {
    const MAX_LEN: usize = 60;
    let rendered = match value {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Bool(flag) => flag.to_string(),
        serde_json::Value::Number(number) => number.to_string(),
        serde_json::Value::Object(_) | serde_json::Value::Array(_) => {
            serde_json::to_string(value).unwrap_or_else(|_| "{}".to_string())
        }
        serde_json::Value::Null => String::new(),
    };
    if rendered.chars().count() > MAX_LEN {
        let mut cut = rendered.chars().take(MAX_LEN).collect::<String>();
        cut.push('…');
        return cut;
    }
    rendered
}

// endregion: --- Support
