use serde_json::Value;

/// Extract human-readable response text from a turn-result JSON `Value`.
///
/// Handles:
/// - a string — returns it directly.
/// - an object with a `"response"` key — returns the string value.
/// - everything else — returns the fallback `"Task completed"`.
pub fn extract_response_text_from_value(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other
            .get("response")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| "Task completed".to_string()),
    }
}
