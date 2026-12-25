use serde_json::{Map, Value, json};

use crate::config::Config;
use crate::llm::LlmResponse;
use crate::types::AssistantContent;

/// The turn result as JSON: the answer text, the provider identity, a timestamp,
/// and the `_meta` block carrying the session id, the tool calls and the usage.
pub fn format_response(
    llm_response: &LlmResponse,
    config: &Config,
    session_id: Option<&str>,
) -> Value {
    use chrono::Utc;

    let timestamp = Utc::now().to_rfc3339();

    let usage = json!({
        "input_tokens": llm_response.usage.input_tokens as i64,
        "output_tokens": llm_response.usage.output_tokens as i64,
        "total_tokens": llm_response.usage.total_tokens as i64,
        "cached_input_tokens": llm_response.usage.cached_input_tokens as i64,
        "cache_creation_input_tokens": llm_response.usage.cache_creation_input_tokens as i64,
    });

    let mut meta = Map::new();
    if let Some(id) = session_id {
        meta.insert("session_id".to_string(), Value::String(id.to_string()));
    }
    meta.insert(
        "tool_calls".to_string(),
        Value::Array(build_tool_call_values(llm_response)),
    );
    meta.insert("usage".to_string(), usage);

    json!({
        "response": llm_response.text.as_str(),
        "model": config.model.as_str(),
        "provider": config.provider.as_str(),
        "timestamp": timestamp.as_str(),
        "_meta": Value::Object(meta),
    })
}

fn build_tool_call_values(llm_response: &LlmResponse) -> Vec<Value> {
    if !llm_response.tool_call_metadata.is_empty() {
        return llm_response
            .tool_call_metadata
            .iter()
            .map(|metadata| {
                let mut fields = Map::new();
                fields.insert("id".to_string(), Value::String(metadata.id.clone()));
                fields.insert("name".to_string(), Value::String(metadata.name.clone()));
                fields.insert(
                    "arguments".to_string(),
                    Value::String(metadata.arguments.clone()),
                );

                if let Some(source) = &metadata.source {
                    fields.insert("source".to_string(), Value::String(source.clone()));
                }
                if let Some(error_kind) = &metadata.error_kind {
                    fields.insert("error_kind".to_string(), Value::String(error_kind.clone()));
                }
                if let Some(message) = &metadata.message {
                    fields.insert("message".to_string(), Value::String(message.clone()));
                }
                if let Some(details) = &metadata.details {
                    fields.insert("details".to_string(), Value::String(details.clone()));
                }

                Value::Object(fields)
            })
            .collect();
    }

    llm_response
        .tool_calls
        .iter()
        .filter_map(|content| {
            if let AssistantContent::ToolCall(tool_call) = content {
                let mut fields = Map::new();
                fields.insert("id".to_string(), Value::String(tool_call.id.to_string()));
                fields.insert(
                    "name".to_string(),
                    Value::String(tool_call.function.name.to_string()),
                );
                fields.insert(
                    "arguments".to_string(),
                    Value::String(
                        serde_json::to_string(&tool_call.function.arguments).unwrap_or_default(),
                    ),
                );
                Some(Value::Object(fields))
            } else {
                None
            }
        })
        .collect()
}
