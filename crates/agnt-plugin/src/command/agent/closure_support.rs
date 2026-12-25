//! The nu-typed half of the plugin's script-tool edges: the closure handle the
//! plugin engine owns, and the two JSON↔Value conversions those edges perform.

// region:    --- Modules

use agnt_runtime::tools::closure::ClosureParameter;
use nu_protocol::shell_error::generic::GenericError;
use nu_protocol::{Span, Spanned, Value, engine::Closure};
use serde_json::Value as JsonValue;

// endregion: --- Modules

// region:    --- Types

/// A closure with pre-extracted parameter metadata.
///
/// The handle is the engine's own value, so it lives with the evaluator that
/// owns the engine, never in the neutral registry. Parameters are resolved
/// eagerly against the original engine before it is cloned, avoiding the
/// dead-context problem.
#[derive(Debug, Clone)]
pub(crate) struct ResolvedClosure {
    pub(super) closure: Spanned<Closure>,
    pub(super) params: Vec<ClosureParameter>,
}

// endregion: --- Types

// region:    --- ResolvedClosure

impl ResolvedClosure {
    /// The positional arguments one call passes to the closure.
    ///
    /// An object argument feeds the closure's parameters in `params` order, an
    /// absent parameter answering nothing; any other value is the closure's one
    /// positional argument. This is the one edge where a call's JSON arguments
    /// become the engine's own values.
    pub(super) fn positional_args(
        &self,
        args: &JsonValue,
    ) -> Result<Vec<Value>, Box<GenericError>> {
        let span = self.closure.span;
        let Some(fields) = args.as_object() else {
            return Ok(vec![json_to_nu_value(args, span)?]);
        };
        let mut positional = Vec::with_capacity(self.params.len());
        for param in &self.params {
            let value = match fields.get(&param.name) {
                Some(value) => json_to_nu_value(value, span)?,
                None => Value::nothing(span),
            };
            positional.push(value);
        }
        Ok(positional)
    }
}

// endregion: --- ResolvedClosure

// region:    --- Conversions

/// Convert a serde_json::Value to nu_protocol::Value.
///
/// Recursively converts JSON values to their Nushell equivalents.
///
/// # Arguments
/// * `json` - The JSON value to convert
/// * `span` - The span for error reporting and value creation
///
/// # Returns
/// A Nushell Value, or ShellError if conversion fails
pub(super) fn json_to_nu_value(json: &JsonValue, span: Span) -> Result<Value, Box<GenericError>> {
    match json {
        JsonValue::Null => Ok(Value::nothing(span)),
        JsonValue::Bool(b) => Ok(Value::bool(*b, span)),
        JsonValue::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(Value::int(i, span))
            } else if let Some(f) = n.as_f64() {
                Ok(Value::float(f, span))
            } else {
                Err(Box::new(GenericError::new(
                    "Invalid JSON number",
                    "Could not convert number",
                    span,
                )))
            }
        }
        JsonValue::String(s) => Ok(Value::string(s.clone(), span)),
        JsonValue::Array(arr) => {
            let values: Result<Vec<Value>, Box<GenericError>> = arr
                .iter()
                .map(|item| json_to_nu_value(item, span))
                .collect();
            Ok(Value::list(values?, span))
        }
        JsonValue::Object(obj) => {
            let mut record = nu_protocol::record!();
            for (key, value) in obj {
                record.insert(key.clone(), json_to_nu_value(value, span)?);
            }
            Ok(Value::record(record, span))
        }
    }
}

/// Convert a nu_protocol::Value to serde_json::Value.
///
/// Recursively converts Nushell values to their JSON equivalents.
///
/// # Arguments
/// * `value` - The Nushell value to convert
///
/// # Returns
/// A JSON value, or ShellError if conversion fails
pub(super) fn nu_value_to_json(value: &Value) -> Result<JsonValue, Box<GenericError>> {
    match value {
        Value::Nothing { .. } => Ok(JsonValue::Null),
        Value::Bool { val, .. } => Ok(JsonValue::Bool(*val)),
        Value::Int { val, .. } => Ok(JsonValue::Number((*val).into())),
        Value::Float { val, .. } => serde_json::Number::from_f64(*val)
            .map(JsonValue::Number)
            .ok_or_else(|| {
                Box::new(GenericError::new(
                    "Invalid float value",
                    "Cannot convert float to JSON",
                    value.span(),
                ))
            }),
        Value::String { val, .. } => Ok(JsonValue::String(val.clone())),
        Value::List { vals, .. } => {
            let json_values: Result<Vec<JsonValue>, Box<GenericError>> =
                vals.iter().map(nu_value_to_json).collect();
            Ok(JsonValue::Array(json_values?))
        }
        Value::Record { val, .. } => {
            let mut map = serde_json::Map::new();
            for (key, value) in val.iter() {
                map.insert(key.clone(), nu_value_to_json(value)?);
            }
            Ok(JsonValue::Object(map))
        }
        _ => Err(Box::new(GenericError::new(
            "Unsupported value type",
            format!("Cannot convert {:?} to JSON", value),
            value.span(),
        ))),
    }
}

// endregion: --- Conversions

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/command/agent/closure_support.rs"]
mod test;

// endregion: --- Tests
