//! The runtime's model identity: the shared model slot a switch leaves pending,
//! and the two switches that swap the model and the agent.

use rig_memory::request_tokens;

use agnt_kernel::bus::LifecycleEvent;

use super::super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use super::AgentRuntime;
use super::publish_tool_permissions;
use crate::catalog::PickerCatalogSource;
use crate::config::models_cache::{ModelsCache, ModelsCacheError};
use crate::conversation::managers::SessionManager;
use crate::conversation::state::memory::MemoryOf;
use crate::error::RuntimeError;
use crate::protocol::model_switching::ModelSwitching;
use crate::session::rig_state::SessionStateStore;

// region:    --- Types

/// What a switch decides the session's fit from.
enum SessionFit {
    /// The tokens the session's next request would send.
    Request(u64),
    /// No count could be made: the runtime holds no session, or its store could
    /// not be read.
    Unknown,
}

// endregion: --- Types

impl<Prov, Tools, Sess, Persona, Multi> AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    /// Build the model a switch left pending, at the model's next use.
    ///
    /// A switch swaps the config and marks the shared slot stale instead of
    /// building, so it returns without waiting for a provider client. This is
    /// where that debt is paid: the next turn or compaction builds the model,
    /// and with it the client, and hands both to their consumers — the
    /// compactor's wire and a planning spec re-resolved for the model the build
    /// landed on, so a switched-to model is sized by its own window.
    ///
    /// `Ok(())` when nothing is pending, which is every use after the first.
    pub async fn ensure_active_model(&mut self) -> Result<(), RuntimeError> {
        if !self.dyn_model.is_pending() {
            return Ok(());
        }
        let slot = self.dyn_model.clone();
        let model = slot.ensure(|| self.provider.build_dyn_model()).await?;
        self.compaction.set_model(model);
        self.compaction.set_spec(self.compaction_spec());
        Ok(())
    }

    /// The planning spec for the active model, `None` when its provider
    /// resolves to no rig provider id — compaction is then disabled.
    ///
    /// The provider is the one the built wire reports ([`ProviderManager::wire_vendor`]),
    /// so a config spelling rig does not register cannot disable the session.
    fn compaction_spec(&self) -> Option<rig::catalog::ModelSpec> {
        self.provider.provider_config().compaction_spec(
            self.provider
                .startup_plugin_config()
                .and_then(|plugin_config| plugin_config.models_cache.as_ref()),
            self.provider.wire_vendor(),
        )
    }

    /// The tokens the session's next request would send.
    ///
    /// The count is the compaction decision's own: the conversation the session's
    /// rig-memory store holds, at the estimator's 3.5 characters a token, on the
    /// usage the last reply reported when the meter still holds one. The prompt
    /// this switch cannot see is left out, so the count is the floor the next
    /// turn adds to.
    ///
    /// [`SessionFit::Unknown`] when the runtime holds no session, or the store
    /// cannot be read.
    ///
    /// `&mut self` for the caller's future's sake: the borrow keeps it `Send`
    /// without demanding `Sync` from every manager a runtime is generic over,
    /// as `publish_compaction_availability` does. Nothing is written.
    async fn session_fit(&mut self) -> SessionFit {
        let Some(session_id) = self.final_session_id.clone() else {
            return SessionFit::Unknown;
        };
        let store = match self.session.rig_store(&session_id).await {
            Ok(store) => store,
            Err(error) => {
                log::warn!("the switch cannot count session '{session_id}': {error}");
                return SessionFit::Unknown;
            }
        };
        let log = session_id.clone();
        let loaded =
            crate::session::blocking::on_pool(move || rig_memory::load(&*store, &log)).await;
        let conversation = match loaded {
            Ok(Ok(conversation)) => conversation,
            Ok(Err(error)) => {
                log::warn!("the switch cannot count session '{session_id}': {error}");
                return SessionFit::Unknown;
            }
            Err(error) => {
                log::warn!("the switch cannot count session '{session_id}': {error}");
                return SessionFit::Unknown;
            }
        };
        let anchor = self.meter.anchor().and_then(|anchor| {
            let tokens = anchor.usage.input_tokens?;
            Some((tokens, conversation.index_of(anchor.through)?))
        });
        SessionFit::Request(request_tokens(
            (None, None),
            conversation.messages(),
            anchor,
        ))
    }

    /// Why the session does not fit the active model's window, `None` when it
    /// does.
    ///
    /// The window is the one the switch landed on. A request that could not be
    /// counted is refused: an unknown size never reads as a fit. An unknown
    /// window leaves nothing to refuse against, and the compaction decision
    /// skips its check the same way.
    fn window_refusal(&self, fit: SessionFit) -> Option<String> {
        let window = self
            .provider
            .provider_config()
            .max_context_tokens
            .map(u64::from)?;
        match fit {
            SessionFit::Request(tokens) if tokens >= window => Some(format!(
                "the session's next request is about {tokens} tokens and the model's context \
                 window is {window} tokens; compact the session first (/compact)"
            )),
            SessionFit::Request(_) => None,
            SessionFit::Unknown => Some(format!(
                "the session's next request size is unknown, so the model's {window}-token \
                 context window cannot be checked"
            )),
        }
    }
}

impl<Prov, Tools, Sess, Persona, Multi> ModelSwitching
    for AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager + Send,
    Tools: ToolManager + Send,
    // The persona rescan reads the picker catalog, which holds the session
    // store handle beside the scan roots.
    Sess: SessionManager<Memory = MemoryOf> + Send,
    Persona: PersonaManager + Send,
    Multi: MultiAgentManager + Send,
{
    async fn switch_model(&mut self, model_spec: &str) -> Result<(String, Option<u64>), String> {
        // The identity in use before the switch, so the switch event can report
        // where the session came from.
        let from = self.active_model_identity();
        // Keep the previous config so a switch the session does not fit can be
        // rolled back: the resolver has already committed the new one.
        let previous_config = self.provider.provider_config().clone();
        // Re-read the models.dev cache so the switch resolves and the next build
        // prices against the file as it is now. A missing file keeps the held
        // snapshot in silence; one that cannot be read or parsed keeps it and
        // logs a warning. The cache never fails the switch.
        match ModelsCache::load_from(&self.paths.models_cache_path) {
            Ok(cache) => self.provider.set_startup_models_cache(Some(cache)),
            Err(ModelsCacheError::NotFound(_)) => {}
            Err(error) => {
                log::warn!("failed to refresh the models cache for the switch: {error}");
            }
        }
        let identity = self.provider.switch_model(model_spec)?;
        let max_tokens = self.max_context_tokens();
        // The fit is what the session's next request would send, counted the way
        // the compaction decision counts it — never the last completion's usage,
        // which describes a request that already went out, counts neither the
        // next prompt nor the tool schemas, and is forgotten by every compaction,
        // attach and splice. A size that cannot be counted is refused: unknown is
        // not a fit.
        let fit = self.session_fit().await;
        if let Some(reason) = self.window_refusal(fit) {
            *self.provider.provider_config_mut() = previous_config;
            return Err(format!("cannot switch to '{identity}': {reason}"));
        }
        // The config is now the new model's, so the shared model no longer
        // matches it. Mark it stale instead of building: the provider client and
        // the model erased from it are built at the slot's next use
        // ([`Self::ensure_active_model`]), so this call waits on no transport —
        // a provider whose client is slow, or never answers, cannot wedge the
        // surface here. An in-flight turn keeps the model it already cloned.
        self.dyn_model.mark_pending();
        // Hook envelopes follow the active model.
        self.agent_context.set_model(self.active_model_identity());
        // Every successful switch publishes, so a hook observes the change. The
        // send is best effort: the switch already took effect, and a closed bus
        // must not undo it. Both failure returns above sit before this point.
        let _ = self.bus.lifecycle().publish(LifecycleEvent::ModelSwitched {
            from,
            to: self.active_model_identity(),
        });
        // Record the new model on the session so a listing shows it. The write
        // is best effort: the switch already took effect, and a store that
        // cannot be written must not undo it.
        if let Some(session_id) = self.final_session_id.clone() {
            match self.session.rig_store(&session_id).await {
                Ok(store) => {
                    if let Err(error) = store.write_state_records(identity.clone(), None).await {
                        log::warn!(
                            "failed to write the model state record of '{session_id}': {error}"
                        );
                    }
                }
                Err(error) => {
                    log::warn!("failed to open the session store of '{session_id}': {error}");
                }
            }
        }
        Ok((identity, max_tokens))
    }

    async fn switch_agent(&mut self, agent_name: &str) -> Result<String, String> {
        // The persona in use before the switch, so the switch event can report
        // where the session came from. `None` when no persona was loaded.
        let agent_from = self.agent_context.persona();
        // The identity the persona's model override replaced, when one took
        // effect. The override is published as its own switch event.
        let mut model_from: Option<String> = None;
        let cwd = self
            .mcp_state
            .mcp_caller_cwd()
            .map(|p| p.to_path_buf())
            .ok_or_else(|| "agent switch unavailable: working directory not set".to_string())?;

        let result = self.persona.switch_agent(
            agent_name,
            &cwd,
            &self.paths.agents_dir,
            self.multi_agent.agents_config(),
        )?;

        // If persona specifies a model, attempt to switch (ignore errors)
        if let Some(model) = result.model {
            // Keep the previous config so a persona model the session does not
            // fit can be rolled back: the persona's other settings still apply.
            let previous_config = self.provider.provider_config().clone();
            let pre_override_model = self.active_model_identity();
            let switched = self.provider.switch_model(&model).is_ok();
            // The fit is counted exactly as `switch_model` counts it: from the
            // session's store, and refused when the count cannot be made.
            let refusal = if switched {
                let fit = self.session_fit().await;
                self.window_refusal(fit)
            } else {
                None
            };
            match refusal {
                Some(reason) => {
                    *self.provider.provider_config_mut() = previous_config;
                    log::warn!("skipping the persona model '{model}': {reason}");
                }
                // The override took effect: the provider accepted it and the fit
                // gate did not roll it back, so the persona's model is what the
                // session now runs and it is its own switch event. The shared
                // model is stale, exactly as a model switch leaves it: the next
                // turn or compaction builds it, and this call constructs no
                // client for a persona the surface may leave straight away.
                None if switched => {
                    self.dyn_model.mark_pending();
                    model_from = Some(pre_override_model);
                }
                // The provider rejected the model: nothing changed, so there is
                // no model switch to report.
                None => {}
            }
        }

        // Apply persona config overrides for in-session switch.
        // On an explicit switch, persona values REPLACE the previous config values (not guarded by is_none()).
        // Fields absent from the new persona (None) leave the current config unchanged.
        if let Some(t) = result.temperature {
            self.provider.provider_config_mut().temperature = Some(t);
        }
        if let Some(m) = result.max_tokens {
            self.provider.provider_config_mut().max_tokens = Some(m);
        }
        if let Some(t) = result.max_tool_turns {
            self.provider.provider_config_mut().max_tool_turns = Some(t);
        }
        if let Some(c) = result.max_tool_calls_per_subturn {
            self.provider
                .provider_config_mut()
                .max_tool_calls_per_subturn = Some(c);
        }
        if let Some(b) = result.max_tool_result_bytes {
            self.provider.provider_config_mut().max_tool_result_bytes = Some(b);
            self.tool_budget.set_text_bytes(b);
        }
        if let Some(p) = result.additional_params {
            self.provider.provider_config_mut().additional_params = Some(p);
        }

        // Apply permission overlay from agent frontmatter.
        // When the new persona has no `permissions:` block, the overlay is
        // empty, effectively resetting to the base config + CLI flags.
        // This ensures that switching from a restrictive persona to one
        // without explicit permissions restores the default access.
        let overlay = result
            .permissions_overlay
            .as_ref()
            .cloned()
            .unwrap_or_default();
        self.permission_state.with_agent_overlay(&overlay);

        // Clear session grants so "Allow always" from the previous agent
        // does not persist into the new agent.
        self.permission_state.clear_session_grants();

        // Reset tool definitions to baseline on agent switch
        self.tools.reset_to_baseline();

        // Invalidate cached client to pick up any changes
        self.provider.invalidate_cache();

        // Hook envelopes follow the new persona slug and the model it resolved
        // to: `switch_agent` applies the persona's model override, so both
        // cells are read from the post-switch state.
        self.agent_context.set_persona(Some(agent_name.to_string()));
        self.agent_context.set_model(self.active_model_identity());

        // The switch replaced the effective permissions and reset the catalog, so
        // a Tools panel that is already open redraws from the new rows.
        publish_tool_permissions(self, self.bus.facts());

        // Every successful switch publishes, so a hook observes the change.
        // Both sends are best effort: the switch already took effect. A persona
        // whose model override took effect changed two facts, so it publishes
        // two events — the agent first, then the model — and each envelope
        // reports the post-switch state it was stamped from.
        let _ = self.bus.lifecycle().publish(LifecycleEvent::AgentSwitched {
            from: agent_from,
            to: agent_name.to_string(),
        });
        if let Some(from) = model_from {
            let _ = self.bus.lifecycle().publish(LifecycleEvent::ModelSwitched {
                from,
                to: self.active_model_identity(),
            });
        }

        Ok(result.identity)
    }

    fn active_model(&self) -> agnt_kernel::ActiveModel {
        let config = self.provider.provider_config();
        agnt_kernel::ActiveModel {
            model: crate::protocol::picker::format_model_identity(
                &config.provider,
                &config.model,
                None,
            ),
            level: config.reasoning_level().map(str::to_string),
        }
    }

    fn active_model_identity(&self) -> String {
        self.active_model().identity()
    }

    fn active_agent_identity(&self) -> Option<&str> {
        self.persona.agent_identity()
    }

    fn max_context_tokens(&self) -> Option<u64> {
        self.provider
            .provider_config()
            .max_context_tokens
            .map(u64::from)
    }

    fn agent_description(&self) -> Option<&str> {
        self.persona.agent_description()
    }

    fn agent_icon(&self) -> Option<&str> {
        self.persona.agent_icon()
    }

    fn rescan_available_agents(&self) -> Vec<crate::protocol::persona::PersonaSummary> {
        self.picker_catalog().list_agents()
    }
}

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/conversation/runtime/model.rs"]
pub(crate) mod model_test;

// endregion: --- Tests
