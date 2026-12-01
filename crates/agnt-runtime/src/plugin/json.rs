//! The plugin boundary's JSON data: the two pure transforms between the
//! manifest's JSON and the engine's own `Value`.
//!
//! A plugin's contract is JSON — a declared tool's parameters are a JSON schema,
//! and the arguments a model passes are a JSON object. The engine speaks
//! `Value`. These two transforms are the only place the two shapes meet, so no
//! nushell type reaches a manifest and no JSON document reaches a script.

// region:    --- Modules

use nu_protocol::{Record, Span, Value};

// endregion: --- Modules

// region:    --- Transforms

/// `value` as engine data at `span`, or `None` when JSON has no engine form.
pub(crate) fn value_of(value: &serde_json::Value, span: Span) -> Option<Value> {
    match value {
        serde_json::Value::Null => Some(Value::nothing(span)),
        serde_json::Value::Bool(flag) => Some(Value::bool(*flag, span)),
        serde_json::Value::Number(number) => number
            .as_i64()
            .map(|int| Value::int(int, span))
            .or_else(|| number.as_f64().map(|float| Value::float(float, span))),
        serde_json::Value::String(text) => Some(Value::string(text.as_str(), span)),
        serde_json::Value::Array(items) => Some(Value::list(
            items
                .iter()
                .map(|item| value_of(item, span))
                .collect::<Option<Vec<_>>>()?,
            span,
        )),
        serde_json::Value::Object(fields) => Some(Value::record(
            fields
                .iter()
                .map(|(key, value)| Some((key.clone(), value_of(value, span)?)))
                .collect::<Option<Record>>()?,
            span,
        )),
    }
}

/// `value` as JSON data, or `None` when it has no JSON form.
pub(crate) fn json_of(value: &Value) -> Option<serde_json::Value> {
    match value {
        Value::Nothing { .. } => Some(serde_json::Value::Null),
        Value::Bool { val, .. } => Some((*val).into()),
        Value::Int { val, .. } => Some((*val).into()),
        Value::Float { val, .. } => {
            serde_json::Number::from_f64(*val).map(serde_json::Value::Number)
        }
        Value::String { val, .. } => Some(val.as_str().into()),
        Value::List { vals, .. } => Some(serde_json::Value::Array(
            vals.iter().map(json_of).collect::<Option<Vec<_>>>()?,
        )),
        Value::Record { val, .. } => Some(serde_json::Value::Object(
            val.iter()
                .map(|(key, value)| Some((key.clone(), json_of(value)?)))
                .collect::<Option<serde_json::Map<_, _>>>()?,
        )),
        _ => None,
    }
}

// endregion: --- Transforms

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/plugin/json.rs"]
mod json_test;

// endregion: --- Tests
