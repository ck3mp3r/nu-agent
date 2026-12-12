//! The runtime's model identity: the shared model slot a switch leaves pending,
//! and the two switches that swap the model and the agent.

use nu_protocol::LabeledError;

use agnt_kernel::bus::LifecycleEvent;

use super::super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use super::AgentRuntime;
use crate::catalog::PickerCatalogSource;
use crate::conversation::managers::SessionManager;
use crate::conversation::state::memory::MemoryOf;
use crate::protocol::model_switching::ModelSwitching;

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
    pub async fn ensure_active_model(&mut self) -> Result<(), LabeledError> {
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

    /// The last completion's context count, `None` until a provider reports one.
    /// The model-switch gate reads it: a session that already consumed a model's
    /// whole window cannot fit it.
    pub(crate) fn last_context_tokens(&self) -> Option<u64> {
        self.meter.context_tokens()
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
        let identity = self.provider.switch_model(model_spec)?;
        let max_tokens = self.max_context_tokens();
        // A session that already consumed the target's whole window cannot fit
        // the next turn, so the switch is refused rather than breaking it. An
        // unknown consumed count or window means nothing to protect.
        let consumed = self.last_context_tokens();
        if let Some(consumed) = consumed
            && let Some(window) = self.max_context_tokens()
            && consumed >= window
        {
            *self.provider.provider_config_mut() = previous_config;
            return Err(format!(
                "cannot switch to '{identity}': the session has consumed about {consumed} tokens and the model's context window is {window} tokens; compact the session first (/compact)"
            ));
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
                    if let Err(error) = crate::session::rig_state::write_state_records(
                        store,
                        identity.clone(),
                        None,
                    )
                    .await
                    {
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
            let consumed = self.last_context_tokens();
            let blocked = match (switched, consumed, self.max_context_tokens()) {
                (true, Some(consumed), Some(window)) if consumed >= window => {
                    Some((consumed, window))
                }
                _ => None,
            };
            if let Some((consumed, window)) = blocked {
                *self.provider.provider_config_mut() = previous_config;
                log::warn!(
                    "skipping the persona model '{model}': the session has consumed about \
                     {consumed} tokens and the model's context window is {window} tokens; \
                     compact the session first (/compact)"
                );
            } else if switched {
                // The persona's model now owns the config, so the shared model
                // is stale. Mark it, exactly as a model switch does: the next
                // turn or compaction builds it, and this call constructs no
                // client for a persona the surface may leave straight away.
                self.dyn_model.mark_pending();
            }
            // The override took effect when the provider accepted it and the
            // window gate did not roll it back: the persona's model is what the
            // session now runs, so it is its own switch event. A dyn-model
            // rebuild failure does not undo that: the config already committed.
            if switched && blocked.is_none() {
                model_from = Some(pre_override_model);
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
