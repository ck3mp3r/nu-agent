use agnt_kernel::ActiveModel;

/// Runtime capability for model and agent switching.
pub trait ModelSwitching {
    fn switch_model(
        &mut self,
        model_spec: &str,
    ) -> impl std::future::Future<Output = Result<(String, Option<u64>), String>> + Send;

    fn switch_agent(
        &mut self,
        agent_name: &str,
    ) -> impl std::future::Future<Output = Result<String, String>> + Send;

    fn active_model_identity(&self) -> String;

    /// The active model as data: the bare identity the model catalog's rows
    /// carry, and the reasoning level beside it.
    ///
    /// Defaults to the identity as the bare model with no level, for runtimes
    /// that track no reasoning selection.
    fn active_model(&self) -> ActiveModel {
        ActiveModel {
            model: self.active_model_identity(),
            level: None,
        }
    }

    /// The identity of the persona active now, when one is loaded.
    ///
    /// Defaults to `None` for runtimes that track no persona. A boundary that
    /// stamps the active identities reads this beside
    /// [`active_model_identity`](Self::active_model_identity).
    fn active_agent_identity(&self) -> Option<&str> {
        None
    }

    fn max_context_tokens(&self) -> Option<u64>;

    /// The current agent's description, if any.
    ///
    /// Defaults to `None` for runtimes that do not track agent descriptions.
    fn agent_description(&self) -> Option<&str> {
        None
    }

    /// The current agent's icon, if any.
    ///
    /// Defaults to `None` for runtimes that do not track agent icons.
    fn agent_icon(&self) -> Option<&str> {
        None
    }

    /// Re-scan the persona catalog from disk.
    ///
    /// Defaults to an empty catalog for runtimes that cannot scan personas; a
    /// runtime that can overrides it so the agent picker and the Tab cycle see
    /// personas added or deleted after startup.
    fn rescan_available_agents(&self) -> Vec<crate::protocol::persona::PersonaSummary> {
        Vec::new()
    }
}
