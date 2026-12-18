use serde_json::Value;

use super::{A2aToolContext, ToolResult};

impl A2aToolContext {
    /// The mesh's agents, each with the label and url the cache holds.
    pub(crate) async fn agent_list(&self, _params: Value) -> ToolResult {
        let peers = self.cache.list();
        let own_url = &self.own_card.url;
        let result: Vec<Value> = peers
            .iter()
            .filter(|p| p.url != *own_url)
            .map(|p| {
                serde_json::json!({
                    "name": p.name,
                    "url": p.url,
                    "description": p.card.as_ref().and_then(|c| c.description.as_deref()),
                    "skills": p.card.as_ref().map(|c| {
                        c.skills.iter().map(|s| &s.name).collect::<Vec<_>>()
                    }),
                })
            })
            .collect();
        Ok(serde_json::json!({ "agents": result }))
    }
}
