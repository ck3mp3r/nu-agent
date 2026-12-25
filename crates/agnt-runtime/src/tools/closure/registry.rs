use std::collections::HashMap;

use super::ClosureParameter;

/// The neutral metadata one registered script tool carries: the parameters its
/// definition is derived from.
///
/// The closure the tool runs lives with the evaluator that owns the engine —
/// the registry holds no engine value, so every consumer of a tool's definition
/// reads this alone.
#[derive(Debug, Clone, Default)]
pub struct ClosureMetadata {
    pub params: Vec<ClosureParameter>,
}

/// Registry for the script tools a session offers, keyed by tool name.
#[derive(Clone, Default)]
pub struct ClosureRegistry {
    tools: HashMap<String, ClosureMetadata>,
}

impl ClosureRegistry {
    pub fn register(&mut self, name: String, metadata: ClosureMetadata) {
        self.tools.insert(name, metadata);
    }

    pub fn get(&self, name: &str) -> Option<&ClosureMetadata> {
        self.tools.get(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.tools.keys()
    }
}

#[cfg(test)]
#[path = "../../../test/tools/closure/registry.rs"]
mod registry_test;
