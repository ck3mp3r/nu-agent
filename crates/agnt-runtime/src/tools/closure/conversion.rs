use crate::error::RuntimeError;
use crate::types::{EmptyToolName, ToolAnnotations, ToolDefinition, ToolName};
use serde_json::json;

/// Evaluate a registered script tool by name. JSON in, JSON out.
///
/// Each backend implements this by converting at its own edge: the plugin host
/// adapter evaluates the closure its engine holds under that name, and a host
/// with no script engine answers the unavailable failure.
///
/// Under the plugin-lua feature [`NoopEvaluator`] is the only impl: script tools
/// declared through a Lua plugin manifest run through the plugin tool seam, not
/// this trait.
pub trait ClosureEvaluator: Send + Sync {
    /// Run the registered script tool `name` with `args` and answer its result.
    ///
    /// # Errors
    ///
    /// Returns [`RuntimeError`] when no tool is registered under `name`, when
    /// the arguments do not fit its parameters, or when its evaluation fails.
    fn eval_tool(
        &self,
        name: &str,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, RuntimeError>;
}

/// Engine stand-in for hosts without a script engine (ACP, CLI, the Lua build).
///
/// Such hosts register no script tool, so every call answers the unavailable
/// failure.
#[derive(Default)]
pub struct NoopEvaluator;

impl ClosureEvaluator for NoopEvaluator {
    fn eval_tool(
        &self,
        _name: &str,
        _args: &serde_json::Value,
    ) -> Result<serde_json::Value, RuntimeError> {
        Err(RuntimeError::Custom(
            "script tools are not available for this engine".to_string(),
        ))
    }
}

/// The script tool a [`ToolDefinition`] is derived from: its name, its
/// pre-resolved parameters, and an optional description.
///
/// The spec is the local half of the conversion: `ToolDefinition` and `TryFrom`
/// are both foreign, so the tuple the conversion reads has to name a local type.
pub(crate) struct ClosureToolSpec<'a> {
    name: &'a str,
    params: &'a [ClosureParameter],
    description: Option<String>,
}

impl<'a> ClosureToolSpec<'a> {
    /// `name`, its pre-resolved `params`, and an optional `description`.
    pub(crate) fn new(
        name: &'a str,
        params: &'a [ClosureParameter],
        description: Option<String>,
    ) -> Self {
        Self {
            name,
            params,
            description,
        }
    }
}

/// A tool definition derived from a resolved Nushell closure.
///
/// Takes pre-resolved parameters instead of extracting them from an engine,
/// avoiding the dead-context problem with a cloned `EngineInterface`.
///
/// # Errors
///
/// Returns [`EmptyToolName`] when the spec's name is empty.
impl TryFrom<ClosureToolSpec<'_>> for ToolDefinition {
    type Error = EmptyToolName;

    fn try_from(spec: ClosureToolSpec<'_>) -> Result<Self, Self::Error> {
        let ClosureToolSpec {
            name,
            params,
            description,
        } = spec;
        let desc = description.unwrap_or_else(|| format!("Nushell closure tool: {name}"));

        if params.is_empty() {
            return fallback_tool_definition(name, &desc);
        }

        let mut properties = serde_json::Map::new();
        let mut required = Vec::new();

        for param in params {
            properties.insert(
                param.name.clone(),
                json!({
                    "type": "string",
                    "description": format!("Parameter: {}", param.name)
                }),
            );

            if param.is_required {
                required.push(param.name.clone());
            }
        }

        let schema = json!({
            "type": "object",
            "properties": properties,
            "required": required
        });

        Ok(Self {
            annotations: ToolAnnotations::default(),
            name: ToolName::new(name)?,
            description: desc,
            parameters: schema,
        })
    }
}

fn fallback_tool_definition(
    name: &str,
    description: &str,
) -> Result<ToolDefinition, EmptyToolName> {
    let schema = json!({
        "type": "object",
        "properties": {},
        "required": []
    });

    Ok(ToolDefinition {
        annotations: ToolAnnotations::default(),
        name: ToolName::new(name)?,
        description: description.to_string(),
        parameters: schema,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClosureParameter {
    pub name: String,
    pub is_required: bool,
}

impl ClosureParameter {
    /// Parse parameter names from closure source code.
    pub fn parse(source: &str) -> Vec<Self> {
        let source = source.trim();

        let after_brace = if let Some(pos) = source.find('{') {
            source[pos + 1..].trim_start()
        } else {
            return vec![];
        };

        let rest = if let Some(r) = after_brace.strip_prefix('|') {
            r
        } else {
            return vec![];
        };

        let param_str = if let Some(end) = rest.find('|') {
            &rest[..end]
        } else {
            return vec![];
        };

        param_str
            .split(',')
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
            .map(|p| {
                let name_part = p.split(':').next().unwrap_or(p).trim();
                if let Some(name) = name_part.strip_suffix('?') {
                    Self {
                        name: name.trim().to_string(),
                        is_required: false,
                    }
                } else {
                    Self {
                        name: name_part.to_string(),
                        is_required: true,
                    }
                }
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../test/tools/closure/conversion.rs"]
mod conversion_test;
