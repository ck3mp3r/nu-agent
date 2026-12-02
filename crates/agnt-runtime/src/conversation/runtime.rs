use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tokio::task::JoinHandle;

use agnt_kernel::CompactionSource;
use nu_protocol::{LabeledError, Span};

use crate::hook::agent_hook::DoomLoopState;
use crate::plugin::observer::SessionObserver;
use crate::plugin::on_prompt::PromptBudget;
use crate::protocol::contracts::UiMessageSnapshot;
use crate::session::SessionInfo;
use crate::tools::closure::ClosureEvaluator;
use crate::tools::mcp::circuit_breaker::McpCircuitBreaker;
use agnt_kernel::bus::{
    AgentTx, CommandFacts, CompactionAvailability, FactRecord, LifecycleEvent, NarrationEvent,
    OneshotTx,
};
use agnt_kernel::{CompactionRecord, NoticeKind, SessionId, SessionLifecycle, SessionRecord};

use super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use super::turn::TurnEnd;
use crate::conversation::compaction::command_availability;
use crate::conversation::managers::SessionManager;
use crate::protocol::event::PermissionDecision as ProtocolPermissionDecision;

/// Shared pending-permission map for TUI mode: maps request IDs to oneshot senders
/// that unblock the `InteractivePermissionResolver` awaiting a user decision.
pub type PendingPermissions = Arc<Mutex<HashMap<String, OneshotTx<ProtocolPermissionDecision>>>>;
use crate::catalog::{PickerCatalog, PickerCatalogSource};
use crate::conversation::state::memory::MemoryOf;
use crate::conversation::state::permission::GateTeardown;
use crate::protocol::McpManagement;
use crate::protocol::contracts::{CoreRuntime, McpUsabilityState};
use crate::protocol::model_switching::ModelSwitching;
use crate::session::management::{SessionPersistence, SessionState};

/// Build system preamble from components.
/// Joins non-empty parts with separators. Returns None if all empty.
fn build_system_preamble(
    cwd: Option<&str>,
    config_preamble: Option<&str>,
    agent_persona: Option<&str>,
    context: Option<&str>,
    agents_chain: Option<&str>,
    available_skills: Option<&str>,
) -> Option<String> {
    log::trace!(
        "build_system_preamble: cwd={}, config_preamble={}, agent_persona={}, context={}, agents_chain={}, available_skills={}",
        cwd.is_some(),
        config_preamble.is_some(),
        agent_persona.is_some(),
        context.is_some(),
        agents_chain.is_some(),
        available_skills.is_some()
    );

    let parts: Vec<&str> = [
        cwd,
        config_preamble,
        agent_persona,
        context,
        agents_chain,
        available_skills,
    ]
    .into_iter()
    .flatten()
    .collect();

    if parts.is_empty() {
        None
    } else {
        log::debug!(
            "build_system_preamble: parts_count={}, total_len={}",
            parts.len(),
            parts.iter().map(|p| p.len()).sum::<usize>()
        );
        Some(parts.join("\n\n---\n\n"))
    }
}

/// Generic agent runtime composed of independent domain managers.
///
/// Each generic parameter is a manager type that owns one domain of state.
/// The concrete infrastructure fields (tokio runtime, MCP state, permissions,
/// session store) remain as named fields because they are not interchangeable.
///
/// Use the `AgentConversationRuntime` type alias for the concrete production type.
pub struct AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    // ── Concrete infrastructure ──────────────────────────────────────────────
    runtime: tokio::runtime::Handle,
    tool_server_handle: rig::tool::server::ToolServerHandle,
    mcp_state: super::state::mcp::McpState,
    permission_state: super::state::permission::PermissionState,
    engine: Arc<dyn ClosureEvaluator>,
    /// The session's plugin host: the plugins it loaded, and the seams they feed —
    /// the prompt filters, the lifecycle handlers, and the tools it registered.
    /// Its handler lists are empty until the host loads the session's plugins.
    plugin_host: crate::plugin::PluginHost,
    final_session_id: Option<String>,
    cwd: PathBuf,
    /// The resolved application paths.
    ///
    /// Carried from [`RuntimeBuildParams`](crate::conversation::runtime_build::RuntimeBuildParams)
    /// so an agent switch and the hook runners read the persona and config
    /// directories instead of deriving them.
    paths: crate::config::Paths,
    /// Shared pending-decision map for interactive (TUI) mode.
    ///
    /// When `Some`, `execute_turn` constructs an `InteractivePermissionResolver` instead
    /// of the default `PolicyPermissionResolver`. The main thread (orchestrator) holds
    /// a clone of this Arc and calls the map's `remove` + oneshot `send` to unblock the
    /// resolver's awaiting future after the user makes a permission decision.
    ///
    /// `None` in the composed runtime; the interactive surface installs its map
    /// with [`Self::with_decision_source`].
    interactive_pending: Option<PendingPermissions>,
    /// Settles the gates still open when this runtime is torn down.
    ///
    /// Built where the runtime takes ownership of the pending map, so its drop
    /// fires with the runtime on every teardown path, a fatal one included. The
    /// guard is a keep-alive owner: nothing reads it, its `Drop` is the point.
    _gate_teardown: Option<GateTeardown>,
    /// Circuit breaker for MCP transport failures. Shared across turns so that
    /// consecutive failures within a session accumulate correctly.
    circuit_breaker: Arc<Mutex<McpCircuitBreaker>>,
    /// Doom loop state shared across turns so that repetitive tool call patterns
    /// are detected even when they span multiple consecutive turns.
    doom_state: Arc<Mutex<DoomLoopState>>,
    /// Assistant-output repetition state shared across turns so that consecutive
    /// text-only completions are detected even when they span multiple turns.
    output_repetition: Arc<Mutex<crate::hook::output_repetition::RepetitionState>>,
    /// Enable/disable the repetition guard (doom-loop + output-repetition
    /// detection). Resolved from config; when `false`, the hook skips all
    /// detector calls.
    repetition_guard: bool,
    /// The compaction trigger's meter, shared across turns: the usage the last
    /// completion reported, the request it answered, and the entry it counted
    /// through. The hook's decision meters the next request with it.
    meter: crate::hook::AnchorMeter,
    /// The session's store-dead latch: set when a session-store open fails, so
    /// the compaction path stops attempting a store it knows is broken. Cleared
    /// by the session switch and by a `run_compaction` that opened the store.
    store_latch: crate::hook::StoreLatch,
    /// The session's cumulative LLM usage: every turn's calls accumulate here,
    /// and the cells reset only when the runtime switches sessions. The
    /// `session_ended` event reports these totals.
    session_usage: crate::hook::TurnUsage,
    /// Shared cancellation bus threaded through the turn pipeline.
    bus: crate::bus::Bus,
    /// The agent snapshot this session publishes its identity from.
    ///
    /// The constructor writes the model identity; `switch_model` and
    /// `switch_agent` refresh both cells from the post-switch state, and the
    /// turn reads the persona slug as the agent name it runs under.
    agent_context: crate::agent_context::AgentContext,
    // ── Domain managers ──────────────────────────────────────────────────────
    provider: Prov,
    tools: Tools,
    session: Sess,
    persona: Persona,
    multi_agent: Multi,
    /// Shared runtime model. The single point of model identity: the agent is
    /// built from this model on every turn. It is constructed eagerly at
    /// startup; a switch marks it stale and the model builds at the slot's next
    /// use. The compactor shares this slot's cell by default.
    dyn_model: crate::conversation::state::provider::ModelSlot,
    /// Hook-driven compaction machinery: the compactor with rig's compaction
    /// settings and the spec its summaries are fitted to.
    compaction: crate::conversation::compaction::compactor::NuCompactor,
}

/// Concrete production runtime: all managers use their default state types.
pub type AgentConversationRuntime = AgentRuntime<
    super::state::provider::ProviderState,
    super::state::tool::ToolState,
    crate::conversation::state::memory::MemoryState,
    super::state::persona::PersonaState,
    super::state::multi_agent::MultiAgentState,
>;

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
        crate::conversation::compaction::compactor::resolve_model_spec_for(
            self.provider.provider_config(),
            self.provider.startup_plugin_config(),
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

impl<Prov, Tools, Sess, Persona, Multi> CoreRuntime
    for AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager + Send,
    Tools: ToolManager + Send,
    Sess: SessionManager<
            InnerMemory = crate::session::CachedMemory,
            Memory = crate::conversation::state::memory::MemoryOf,
        > + Send,
    Persona: PersonaManager + Send,
    Multi: MultiAgentManager + Send,
{
    async fn execute_turn(
        &mut self,
        prompt: String,
        context: Option<String>,
        span: Span,
        task_id: Option<String>,
    ) -> TurnEnd {
        use super::turn::TurnFailure;
        use super::turn::executor::{
            ExecuteInput, ExecuteOutcome, ToolInfra, TurnExecutor, build_response,
        };
        use crate::hook::{InteractivePermissionResolver, PolicyPermissionResolver};

        self.permission_state.emit_startup_summary_once();

        // The plugins add turn-scoped material to the prompt before the model
        // sees it. The handlers compose under the budget the configuration chain
        // resolved — the CLI flag, the environment, config.toml, then the
        // built-in default — and a handler that fails is skipped, so the turn
        // always proceeds.
        let prompt_augmentation = self
            .plugin_host
            .prompt()
            .compose(
                &prompt,
                PromptBudget::resolve(self.provider.provider_config().on_prompt_budget_tokens),
            )
            .await;
        // The composed text rides the turn, never the system block: it becomes
        // the user message's leading part, so the system block's bytes hold from
        // turn to turn and the provider's prefix cache survives.
        let augmentation = prompt_augmentation
            .as_ref()
            .map(|augmentation| augmentation.text().to_string());

        // Build system preamble from cached components
        let cwd_str = self.cwd.to_str().map(|s| format!("Working directory: {s}"));
        let preamble = build_system_preamble(
            cwd_str.as_deref(),
            self.provider.provider_config().preamble.as_deref(),
            self.persona.agent_persona_body(),
            context.as_deref(),
            self.persona.cached_agents_chain(),
            self.persona.cached_available_skills(),
        );

        log::debug!(
            "execute_turn: preamble present={}, preamble_len={}",
            preamble.is_some(),
            preamble.as_ref().map_or(0, |p| p.len())
        );

        // Provider dispatch - build model from cached client
        if let Err(error) = self.provider.ensure_client_cached().await {
            return TurnEnd::Failed(TurnFailure::from_error(error));
        }
        // A switch before this turn left the shared model stale. Build it now,
        // with the client it needs: this is the next use the switch deferred to.
        if let Err(error) = self.ensure_active_model().await {
            return TurnEnd::Failed(TurnFailure::from_error(error));
        }

        // Compute filtered tool definitions before entering the mutable borrow scope
        let visible_tool_definitions = self.tools.active_definitions(
            self.mcp_state.mcp_registry(),
            self.permission_state.permissions(),
        );

        let closure_registry = Arc::new(self.tools.closure_registry().clone());
        let mcp_registry = Arc::new(self.mcp_state.mcp_registry().clone());
        let permissions = Arc::new(self.permission_state.permissions().clone());
        let session_grants = self.permission_state.session_grants_arc();

        // The per-turn payload is the completion record's serialized form, when
        // the dispatch handed the turn one. It is parsed here, once, at the one
        // boundary that holds both the payload text and the turn: every later
        // stage reads the record typed, and no stage parses rendered text to
        // find it.
        let a2a_task = crate::session::settle::a2a_task_from_payload(context.as_deref());

        // Scope the executor so its borrows are released before compaction.
        let (outcome, response_data) = {
            // The turn's own gate guard: it drains whatever the turn leaves
            // parked and settles each as one `Cancelled`. It rides the
            // executor, so its drop fires at the turn's scope exit on every
            // path — the cancelled tail, an early return, or a failure.
            let turn_gate_teardown = self.interactive_pending.as_ref().map(|pending| {
                GateTeardown::new(
                    Arc::clone(pending),
                    self.bus.dispositions().clone(),
                    self.bus.facts().clone(),
                )
            });
            // The turn's tools interrupt: a cancel sets the flag so a running
            // plugin tool's `exec` can kill its process group, and this guard
            // stands it down wherever the turn's scope exits — the same three
            // paths. A cancelled turn answers while its tool call is still
            // running, so the gate clears the flag only once that call is done:
            // the interrupt outlives its turn, never its consumers.
            let _tools_interrupt = self.plugin_host.tools_interrupt_guard();
            let mut executor = TurnExecutor::new(
                self.provider.provider_config(),
                &mut self.session,
                ToolInfra {
                    closure_registry: Arc::clone(&closure_registry),
                    mcp_registry: Arc::clone(&mcp_registry),
                    tool_server_handle: self.tool_server_handle.clone(),
                    visible_tool_definitions,
                    circuit_breaker: Arc::clone(&self.circuit_breaker),
                    doom_state: Arc::clone(&self.doom_state),
                    output_repetition: Arc::clone(&self.output_repetition),
                    repetition_guard: self.repetition_guard,
                    meter: self.meter.clone(),
                    store_latch: Arc::clone(&self.store_latch),
                    pending_summary: crate::hook::chain::PendingSummary::default(),
                    turn_usage: crate::hook::TurnUsage::default(),
                    session_usage: self.session_usage.clone(),
                    bus: self.bus.clone(),
                    cwd: self.cwd.clone(),
                },
                self.dyn_model.cell(),
                self.compaction.clone(),
            )
            .with_agent(self.agent_context.persona().unwrap_or_default())
            .with_a2a_task(a2a_task)
            .with_gate_teardown(turn_gate_teardown);

            let outcome = if let Some(pending) = self.interactive_pending.as_ref() {
                // TUI mode: construct InteractivePermissionResolver. The resolver owns
                // a clone of the shared bus and publishes `PermissionRecord::Requested`
                // on `bus.stream()` directly. No UI channel is threaded through the
                // executor; the turn's drain loop creates its own channel internally
                // and terminates when the prompt resolves.
                let resolver = InteractivePermissionResolver::new(
                    Arc::clone(pending),
                    Arc::clone(&permissions),
                    Arc::clone(&session_grants),
                    Arc::clone(&closure_registry),
                    Arc::clone(&mcp_registry),
                    self.cwd.clone(),
                );
                executor
                    .execute(
                        ExecuteInput {
                            prompt,
                            preamble,
                            augmentation,
                            span,
                            task_id,
                        },
                        resolver,
                        self.final_session_id.as_deref(),
                    )
                    .await
            } else {
                // TTY mode: use PolicyPermissionResolver (immediate Allow/Deny from config).
                let permission_resolver = PolicyPermissionResolver {
                    permissions: Arc::clone(&permissions),
                    session_grants: Arc::clone(&session_grants),
                    closure_registry: Arc::clone(&closure_registry),
                    mcp_registry: Arc::clone(&mcp_registry),
                };
                executor
                    .execute(
                        ExecuteInput {
                            prompt,
                            preamble,
                            augmentation,
                            span,
                            task_id,
                        },
                        permission_resolver,
                        self.final_session_id.as_deref(),
                    )
                    .await
            };

            // Extract response data before executor is dropped
            let response_data = executor.take_response_data();
            (outcome, response_data)
        };

        // The executor classified the turn's end; the value a completed turn
        // reports is built here, where the response data and the config are in
        // hand. The end travels outward as that classification, so no consumer
        // re-derives it from an error message.
        let end = match outcome {
            Ok(ExecuteOutcome::EarlyReturn(value)) => TurnEnd::Cancelled { value },
            Ok(ExecuteOutcome::Completed) => TurnEnd::Completed {
                value: build_response(
                    response_data,
                    self.provider.provider_config(),
                    self.final_session_id.as_deref(),
                    span,
                ),
            },
            Err(failure) => TurnEnd::Failed(*failure),
        };
        // The turn's messages are the store's now, so whether `/compact` has
        // anything left to cut may have changed: publish the answer every surface
        // derives its command availability from.
        self.publish_compaction_availability().await;
        end
    }
}

impl<Prov, Tools, Sess, Persona, Multi> McpManagement
    for AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager + Send,
    Tools: ToolManager + Send,
    Sess: SessionManager + Send,
    Persona: PersonaManager + Send,
    Multi: MultiAgentManager + Send,
{
    async fn set_mcp_server_enabled(
        &mut self,
        name: &str,
        enabled: bool,
    ) -> Result<McpUsabilityState, String> {
        if !enabled {
            self.permission_state.clear_session_grants_for_server(name);
        }
        let handle = self.tool_server_handle.clone();
        self.mcp_state
            .set_mcp_server_enabled(&handle, name, enabled, self.tools.tool_definitions_mut())
            .await
    }

    fn mcp_failure_reason(&self, server_name: &str) -> Option<String> {
        self.mcp_state
            .mcp_failure_reason(server_name)
            .map(str::to_string)
    }

    fn llm_visible_mcp_tool_count(&self) -> usize {
        self.mcp_state
            .llm_visible_mcp_tool_count(&self.tools.active_definitions(
                self.mcp_state.mcp_registry(),
                self.permission_state.permissions(),
            ))
    }

    fn llm_visible_mcp_tool_count_for_server(&self, server_name: &str) -> usize {
        self.mcp_state.llm_visible_mcp_tool_count_for_server(
            server_name,
            &self.tools.active_definitions(
                self.mcp_state.mcp_registry(),
                self.permission_state.permissions(),
            ),
        )
    }

    fn llm_visible_mcp_tool_names_by_server(&self) -> Vec<(String, Vec<String>)> {
        self.mcp_state
            .llm_visible_mcp_tool_names_by_server(&self.tools.active_definitions(
                self.mcp_state.mcp_registry(),
                self.permission_state.permissions(),
            ))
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

    fn active_model_identity(&self) -> String {
        self.persona
            .active_model_identity(self.provider.provider_config())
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

impl<Prov, Tools, Sess, Persona, Multi> PickerCatalogSource
    for AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager<Memory = MemoryOf>,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    fn picker_catalog(&self) -> PickerCatalog {
        PickerCatalog::new(
            self.cwd.clone(),
            self.paths.agents_dir.clone(),
            self.multi_agent.agents_config().clone(),
            Arc::clone(self.session.memory()),
            self.final_session_id.clone(),
        )
    }
}

impl<Prov, Tools, Sess, Persona, Multi> SessionState
    for AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    fn clear_session(&mut self) {
        reset_session_scoped_inputs(&self.store_latch, &self.meter);
    }

    fn new_session(&mut self) {
        reset_session_scoped_inputs(&self.store_latch, &self.meter);
        let new_id = crate::session::resolver::generate_session_id();
        let prefix = crate::session::prefix::dir_prefix(&self.cwd);
        let new_id = format!("{prefix}-{new_id}");
        self.final_session_id = Some(new_id.clone());
        // A new session starts with no usage of its own.
        self.session_usage.reset();
        // The mint publishes its own record and spine row: the surface derives
        // the transcript clear from the `Started` record, so the clear cannot
        // be reordered against the new session's records.
        let _ = self
            .bus
            .stream()
            .publish(SessionRecord::Session(SessionLifecycle::Started {
                session_id: SessionId::new(new_id.clone()),
                hydrated: false,
            }));
        let _ = self
            .bus
            .lifecycle()
            .publish(LifecycleEvent::SessionStarted {
                session_id: new_id,
                hydrated: false,
            });
        // A fresh session holds nothing to summarize and nothing to undo, and the
        // pair the session the runtime just left carried does not survive the
        // switch. The minted pair is the kernel default: it reads no store, and a
        // session with no conversation yet answers exactly those two reasons.
        let _ = self
            .bus
            .facts()
            .publish(FactRecord::CommandAvailability(CommandFacts::default()));
    }
}

impl<Prov, Tools, Sess, Persona, Multi> SessionPersistence
    for AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager + Send + Sync,
    Tools: ToolManager + Send + Sync,
    Sess: SessionManager<
            InnerMemory = crate::session::CachedMemory,
            Memory = crate::conversation::state::memory::MemoryOf,
        > + Send
        + Sync,
    Persona: PersonaManager + Send + Sync,
    Multi: MultiAgentManager + Send + Sync,
{
    fn cwd(&self) -> &std::path::Path {
        &self.cwd
    }

    fn current_session_id(&self) -> Option<&str> {
        self.final_session_id.as_deref()
    }

    fn session_usage(&self) -> crate::hook::TurnUsageTotals {
        self.session_usage.totals()
    }

    async fn run_compaction(&mut self, source: CompactionSource) -> Result<(), String> {
        let Some(session_id) = self.final_session_id.clone() else {
            return Ok(());
        };

        // One read, computed once and published for every surface: a session the
        // sweep's own planner prepares nothing for — no conversation yet, only what
        // a compaction already replaced, or a conversation inside the kept window —
        // is not dispatched at all, and the refusal is the notice it is owed. The
        // same read answers the undo, which the pair carries.
        let facts = command_availability(
            self.session.inner_memory(),
            &session_id,
            self.compaction.settings(),
        )
        .await;
        let _ = self
            .bus
            .facts()
            .publish(FactRecord::CommandAvailability(facts.clone()));
        if let CompactionAvailability::Unavailable(reason) = facts.compact {
            // The refusal is footer feedback on the transient lane: the surface
            // shows it while it shows, and nothing persists it — a resumed
            // session replays no warning row.
            let _ = self.bus.narration().publish(NarrationEvent::SystemMessage {
                kind: NoticeKind::Warning,
                text: reason,
            });
            return Ok(());
        }

        // A compaction reads the model, and it is the second consumer of the
        // shared slot: the turn executor owns the build. So the sweep takes the
        // yielding form and never waits on a build. A slot a switch left stale,
        // or one another consumer is building, yields: the request is published
        // as the row it is — asked for, not started — no sweep begins, and the
        // loop's compaction slot stays free for the next attempt.
        let Some(model) = self.dyn_model.try_built() else {
            let _ =
                self.bus
                    .stream()
                    .publish(SessionRecord::Compaction(CompactionRecord::Requested {
                        source,
                    }));
            return Ok(());
        };

        // Run compaction against the rig-memory store of the session: the splice
        // `compact()` makes IS what the next run loads. `run_compaction` emits
        // `Started`/`SummaryChunk`/`Completed`/`Failed` (via `compact()`).
        let path = crate::hook::chain::CompactionPath::new(
            self.session.inner_memory(),
            &self.compaction,
            &self.meter,
            &self.store_latch,
            &model,
        );
        let _ = crate::hook::chain::run_compaction(
            &session_id,
            &path,
            source,
            self.bus.stream(),
            self.bus.narration(),
            self.bus.lifecycle(),
        )
        .await;
        // The summary has landed, so the pair every surface derives its rows from
        // is the post-compaction one: the sweep is spent and the undo now has
        // something to put back. A sweep that failed leaves the store as it was,
        // so the read answers the same pair it did before.
        self.publish_compaction_availability().await;
        Ok(())
    }

    async fn uncompact(&mut self, source: CompactionSource) -> Result<(), String> {
        let Some(session_id) = self.final_session_id.clone() else {
            return Ok(());
        };

        // The undo answers from the same read as its row: with no summary in the
        // conversation there is nothing to put back, so the undo is not dispatched
        // and the refusal is the notice it is owed.
        let facts = command_availability(
            self.session.inner_memory(),
            &session_id,
            self.compaction.settings(),
        )
        .await;
        let _ = self
            .bus
            .facts()
            .publish(FactRecord::CommandAvailability(facts.clone()));
        if let CompactionAvailability::Unavailable(reason) = facts.uncompact {
            // The refusal is footer feedback on the transient lane, exactly as the
            // compact refusal beside it is.
            let _ = self.bus.narration().publish(NarrationEvent::SystemMessage {
                kind: NoticeKind::Warning,
                text: reason,
            });
            return Ok(());
        }

        // The undo reads the session's own rig-memory log and writes the
        // restored conversation back: the entries the newest summary replaced
        // are what comes back. `undo::uncompact` publishes the outcome.
        let result = crate::conversation::compaction::undo::uncompact(
            &session_id,
            self.session.inner_memory(),
            source,
            self.bus.stream(),
            self.bus.narration(),
            self.bus.lifecycle(),
        )
        .await;
        if result.is_ok() {
            // The restored context is what the next decision meters whole, and
            // the store answered: clear both session-scoped inputs, as a
            // successful compaction does.
            reset_session_scoped_inputs(&self.store_latch, &self.meter);
            // The summary is gone, so the pair flips back: the restored entries are
            // what a sweep would cut, and the undo has nothing left to put back.
            self.publish_compaction_availability().await;
        }
        result
    }

    async fn load_session(&mut self, session_id: &str) -> Result<Vec<UiMessageSnapshot>, String> {
        let memory = Arc::clone(self.session.memory());

        // Phase 1: exact match; Phase 2: suffix, then contains, over the
        // sessions the rig-memory store holds.
        let matched_id = if rig_holds(&memory, session_id).await? {
            session_id.to_string()
        } else {
            let sessions = memory
                .session_ids()
                .await
                .map_err(|e| format!("Failed to list sessions: {e}"))?;
            fuzzy_session_id(&sessions, session_id)?
        };

        // Phase 3: update state and hydrate. The facts are read once; the same
        // read answers the join, the statuses, and the turns.
        let facts = rig_session_facts(&memory, &matched_id).await;
        let entries = rig_messages(&memory, &matched_id, &facts.entry_turns()).await?;
        reset_session_scoped_inputs(&self.store_latch, &self.meter);
        self.final_session_id = Some(matched_id.clone());
        self.session.inner_memory().warn_repairs(&matched_id).await;
        // The switch starts a new session's usage: the totals cover the
        // session the runtime is attached to, not the one it left.
        self.session_usage.reset();
        // The session the surface now shows is the one `/compact` answers for.
        self.publish_compaction_availability().await;

        Ok(crate::session::resolver::hydrate_transcript_messages(
            &entries,
            &self.cwd,
            &facts.status_map(),
            &facts.turns,
            &facts.completion_records(),
        ))
    }

    async fn list_sessions(&self, cwd: &std::path::Path) -> Result<Vec<SessionInfo>, String> {
        self.picker_catalog().with_cwd(cwd).list_sessions().await
    }

    async fn attach_session(&mut self, session_id: &str) -> Result<Vec<UiMessageSnapshot>, String> {
        let memory = Arc::clone(self.session.memory());
        // One facts read answers the keyed join, the statuses, and the turns: the
        // attach path joins exactly as the startup resolver does.
        let facts = rig_session_facts(&memory, session_id).await;
        let entries = if rig_holds(&memory, session_id).await? {
            rig_messages(&memory, session_id, &facts.entry_turns()).await?
        } else {
            Vec::new()
        };

        // Switch the runtime to the derived session.
        reset_session_scoped_inputs(&self.store_latch, &self.meter);
        self.final_session_id = Some(session_id.to_string());
        self.session.inner_memory().warn_repairs(session_id).await;
        // The attach starts a new session's usage: the totals cover the
        // session the runtime is attached to, not the one it left.
        self.session_usage.reset();
        // The session the surface now shows is the one `/compact` answers for: a
        // rehydrated session that ends in its compaction says so at once.
        self.publish_compaction_availability().await;

        let (statuses, turns) = (facts.status_map(), &facts.turns);
        Ok(crate::session::resolver::hydrate_transcript_messages(
            &entries,
            &self.cwd,
            &statuses,
            turns,
            &facts.completion_records(),
        ))
    }
}

/// Clear the hook inputs that describe the session the runtime is leaving.
///
/// Every active-session switch (`clear_session`, `new_session`, `load_session`,
/// `attach_session`) goes through here: a store-dead latch and a last reported
/// token count belong to one conversation, so neither survives a switch to
/// another.
fn reset_session_scoped_inputs(
    store_latch: &crate::hook::StoreLatch,
    meter: &crate::hook::AnchorMeter,
) {
    *store_latch
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    meter.reset();
}

/// A fuzzy pass over stored session ids: the narrower suffix pass, then the
/// substring pass.
#[derive(Clone, Copy)]
enum FuzzyPass {
    Suffix,
    Contains,
}

impl FuzzyPass {
    fn matches(self, id: &str, needle: &str) -> bool {
        match self {
            Self::Suffix => id.ends_with(needle),
            Self::Contains => id.contains(needle),
        }
    }
}

/// The stored session id `session_id` names, matched by suffix first and by
/// substring second, case-insensitively. A pass that matches more than one id
/// is ambiguous: it rejects with the candidate ids rather than resolving to
/// whichever the store happened to list first.
fn fuzzy_session_id(sessions: &[String], session_id: &str) -> Result<String, String> {
    let needle = session_id.to_ascii_lowercase();
    for pass in [FuzzyPass::Suffix, FuzzyPass::Contains] {
        let mut candidates: Vec<String> = Vec::new();
        for id in sessions {
            if pass.matches(&id.to_ascii_lowercase(), &needle) && !candidates.contains(id) {
                candidates.push(id.clone());
            }
        }
        match candidates.as_slice() {
            [] => {}
            [only] => return Ok(only.clone()),
            many => {
                return Err(format!(
                    "Session '{session_id}' is ambiguous; it matches {} sessions: {}",
                    many.len(),
                    many.join(", ")
                ));
            }
        }
    }
    Err(format!("Session '{session_id}' not found"))
}

/// Whether the rig-memory store holds a log for `session_id`.
async fn rig_holds(
    memory: &crate::session::CachedMemory,
    session_id: &str,
) -> Result<bool, String> {
    memory
        .rig_holds(session_id)
        .await
        .map_err(|e| format!("Failed to open session '{session_id}': {e}"))
}

/// The entries of `session_id`, read from the rig-memory store: each message
/// with the author the store records for it, joined to the turn that persisted
/// it by rig's key — the same keyed join the startup resolver makes.
async fn rig_messages(
    memory: &crate::session::CachedMemory,
    session_id: &str,
    turns: &std::collections::HashMap<agnt_storage::MessageKey, i64>,
) -> Result<Vec<crate::session::resolver::StoredEntry>, String> {
    let store = memory
        .rig_store(session_id)
        .await
        .map_err(|e| format!("Failed to open session '{session_id}': {e}"))?;
    let session = session_id.to_owned();
    let loaded =
        crate::session::blocking::on_pool(move || rig_memory::load(&*store, &session)).await;
    let conversation = match loaded {
        Ok(Ok(conversation)) => conversation,
        Ok(Err(e)) => return Err(format!("Failed to load session '{session_id}': {e}")),
        Err(e) => return Err(format!("Failed to load session '{session_id}': {e}")),
    };
    Ok(conversation
        .entries()
        .map(|entry| {
            let key = crate::session::settle::entry_keys([entry]);
            crate::session::resolver::StoredEntry {
                message: entry.message.clone(),
                author: entry.author.cloned(),
                turn_seq: key.first().and_then(|key| turns.get(key)).copied(),
            }
        })
        .collect())
}

/// The facts of `session_id`: the entry attributions, the call statuses, and the
/// settled turns, read once from the fact tables. A session whose facts cannot
/// be read hydrates as one that carries none: its rows read their stored
/// verdict and no entry carries a turn.
async fn rig_session_facts(
    memory: &crate::session::CachedMemory,
    session_id: &str,
) -> crate::session::settle::SessionFacts {
    use crate::session::settle::SessionFacts;
    let facts = match memory.facts().await {
        Ok(facts) => facts,
        Err(error) => {
            log::warn!("failed to open the session's fact tables for '{session_id}': {error}");
            return SessionFacts::default();
        }
    };
    match facts.read(session_id).await {
        Ok(facts) => facts,
        Err(error) => {
            log::warn!("failed to read the tool statuses for '{session_id}': {error}");
            SessionFacts::default()
        }
    }
}

impl<Prov, Tools, Sess, Persona, Multi> AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager<
            InnerMemory = crate::session::CachedMemory,
            Memory = crate::conversation::state::memory::MemoryOf,
        >,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    // ── Phase I accessor methods ────────────────────────────────────

    /// Spawn a future on the tokio runtime.
    pub fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.runtime.spawn(future)
    }

    /// Return a clone of the interactive-mode pending-decision map.
    ///
    /// The orchestrator's main thread calls this before spawning the worker so it
    /// can hold its own `Arc` clone and manipulate the map when the user delivers
    /// a permission decision through the TUI (see `PermissionStage`).
    ///
    /// Returns `None` in TTY mode.
    pub fn interactive_pending_arc(&self) -> Option<PendingPermissions> {
        self.interactive_pending.as_ref().map(Arc::clone)
    }

    pub fn provider_name(&self) -> &str {
        &self.provider.provider_config().provider
    }

    pub fn model(&self) -> &str {
        &self.provider.provider_config().model
    }

    pub fn max_context_tokens(&self) -> Option<u64> {
        self.provider
            .provider_config()
            .max_context_tokens
            .map(u64::from)
    }

    pub fn startup_plugin_config(&self) -> Option<&crate::config::PluginConfig> {
        self.provider.startup_plugin_config()
    }

    pub fn agent_identity(&self) -> Option<&str> {
        self.persona.agent_identity()
    }

    pub fn persona_body_len(&self) -> Option<usize> {
        self.persona.persona_body_len()
    }

    pub fn agent_description(&self) -> Option<&str> {
        self.persona.agent_description()
    }

    pub fn agent_icon(&self) -> Option<&str> {
        self.persona.agent_icon()
    }

    pub fn mcp_caller_cwd(&self) -> Option<&std::path::Path> {
        self.mcp_state.mcp_caller_cwd()
    }

    pub fn mcp_lifecycle_projection(&self) -> &[crate::tools::mcp::runtime::McpServerLifecycle] {
        self.mcp_state.mcp_lifecycle_projection()
    }

    pub fn available_agent_summaries(&self) -> &[crate::protocol::persona::PersonaSummary] {
        self.multi_agent.available_agent_summaries()
    }

    // ── Model identity and switching ────────────────────────────────

    /// The active model configuration.
    pub fn provider_config(&self) -> &crate::config::Config {
        self.provider.provider_config()
    }

    /// The active model configuration, mutably.
    ///
    /// The primitive the model-switch paths are built from:
    /// [`Self::rename_model`] changes the name through it, and a surface that
    /// simulates a provider it cannot reach (the session selector's failure
    /// path) rewrites the block here.
    pub fn provider_config_mut(&mut self) -> &mut crate::config::Config {
        self.provider.provider_config_mut()
    }

    /// Drop the cached provider client, so the next build creates a new one.
    ///
    /// [`Self::rename_model`] leaves the cache alone on purpose: the erased
    /// model is rebuilt from the cached client, which no model name changes.
    pub fn invalidate_provider_cache(&mut self) {
        self.provider.invalidate_cache();
    }

    /// Rename the active model, returning the name it replaced.
    ///
    /// A surface that swaps the model without the core switch — ACP's session
    /// selector does — rebuilds from the cached client with
    /// [`Self::build_dyn_model`] and installs the result with
    /// [`Self::replace_dyn_model`]. A failed rebuild restores the previous name
    /// with a second call. The context-window gate and the session record are
    /// deliberately absent here: [`ModelSwitching::switch_model`] is the gated
    /// switch.
    pub fn rename_model(&mut self, model: &str) -> String {
        std::mem::replace(
            &mut self.provider.provider_config_mut().model,
            model.to_string(),
        )
    }

    /// Build the erased completion model from the cached client.
    pub async fn build_dyn_model(
        &mut self,
    ) -> Result<rig::DynModel<rig::operation::Completion>, LabeledError> {
        self.provider.build_dyn_model().await
    }

    /// Install `model` as the runtime's shared model.
    ///
    /// Installing also clears the staleness a switch set: the caller built this
    /// model for the config in force, so it is what the next use must serve.
    pub fn replace_dyn_model(&self, model: rig::DynModel<rig::operation::Completion>) {
        self.dyn_model.install(model);
    }

    /// The engine handle the composition root installed.
    ///
    /// The part is carried for the surfaces that execute Nu closures against it;
    /// no path in this crate reads it back.
    pub fn engine(&self) -> Arc<dyn ClosureEvaluator> {
        Arc::clone(&self.engine)
    }

    /// The agent snapshot this session publishes its identity from.
    pub fn agent_context(&self) -> &crate::agent_context::AgentContext {
        &self.agent_context
    }

    // ── Session surface ──────────────────────────────────────────────

    /// A handle on the runtime's bus.
    ///
    /// The ACP session manager holds it to publish and subscribe on the
    /// session's channels without locking the runtime. Handing the whole bus
    /// out is the shape ARCH-8 counts; a session manager that took only the
    /// channels it uses would not need this accessor, so narrowing it belongs
    /// to the bus slice.
    pub fn bus_handle(&self) -> crate::bus::Bus {
        self.bus.clone()
    }

    /// The session's cumulative usage cells, shared with the runtime.
    ///
    /// A clone of the handle reads the same cells; unlike
    /// [`SessionPersistence::session_usage`] it needs no runtime lock.
    pub fn session_usage_handle(&self) -> crate::hook::TurnUsage {
        self.session_usage.clone()
    }

    /// The persona directory the agent selector reads.
    pub fn agents_dir(&self) -> &std::path::Path {
        &self.paths.agents_dir
    }

    /// The resolved application paths.
    pub fn paths(&self) -> &crate::config::Paths {
        &self.paths
    }

    /// The agents config the persona resolver reads.
    pub fn agents_config(&self) -> &crate::config::AgentsConfig {
        self.multi_agent.agents_config()
    }

    // ── Tools and permissions ────────────────────────────────────────

    /// The tool definitions the model can see: registered tools filtered by the
    /// MCP registry and the permission policy.
    pub fn visible_tool_definitions(&self) -> Vec<crate::types::ToolDefinition> {
        self.tools.active_definitions(
            self.mcp_state.mcp_registry(),
            self.permission_state.permissions(),
        )
    }

    /// The permission policy in force.
    pub fn permissions(&self) -> &crate::tools::authz::PermissionsConfig {
        self.permission_state.permissions()
    }

    /// The session's grant cache, shared with the policy in force.
    pub fn session_grants(&self) -> Arc<Mutex<crate::tools::authz::SessionGrantCache>> {
        self.permission_state.session_grants_arc()
    }

    /// Every tool definition registered with the runtime, before the MCP and
    /// permission filters.
    pub fn tool_definitions(&self) -> &[crate::types::ToolDefinition] {
        self.tools.tool_definitions()
    }

    /// Log the permission policy summary once for this session.
    ///
    /// [`CoreRuntime::execute_turn`] calls it before the first turn; a surface
    /// that reports the policy before any turn runs calls it itself.
    pub fn emit_permission_summary(&mut self) {
        self.permission_state.emit_startup_summary_once();
    }

    // ── Compaction and persona ───────────────────────────────────────

    /// The hook-driven compaction machinery: the compactor, carrying rig's
    /// compaction settings and the spec it is fitted to.
    pub fn compaction(&self) -> &crate::conversation::compaction::compactor::NuCompactor {
        &self.compaction
    }

    /// The persona body the active agent resolved, when it has one.
    pub fn agent_persona_body(&self) -> Option<&str> {
        self.persona.agent_persona_body()
    }

    /// The cached `AGENTS.md` chain the preamble carries, when loaded.
    pub fn cached_agents_chain(&self) -> Option<&str> {
        self.persona.cached_agents_chain()
    }

    // ── End Phase I accessor methods ────────────────────────────────
}

// region:    --- Plugin session

impl<Prov, Tools, Sess, Persona, Multi> AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager<
            InnerMemory = crate::session::CachedMemory,
            Memory = crate::conversation::state::memory::MemoryOf,
        >,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    /// Install the session's plugins, then take the catalog the turn dispatches on.
    ///
    /// The order is the loader's contract: a plugin registers its tools into the
    /// tool server while it loads, so the catalog is read after the load, and the
    /// tools a discovered plugin declares reach the turn. A directory that holds no
    /// plugin leaves the catalog exactly as composed.
    ///
    /// The directory resolves in this order, highest first: the `--plugin-path`
    /// flag, `AGENT_PLUGIN_PATH`, `[plugins].path`, then the config directory's
    /// own `plugins` subdirectory.
    ///
    /// The load is fail-open: the host logs and skips a plugin that cannot load,
    /// so the session runs with the plugins that did. Nothing here can fail a
    /// session, so the seam answers nothing.
    pub async fn load_plugins(&mut self) {
        let Some(config) = self.provider.startup_plugin_config() else {
            return;
        };
        let plugins_dir = config.plugins.resolve_dir(
            self.paths.config_dir(),
            self.provider.provider_config().plugin_path.as_deref(),
        );
        self.plugin_host
            .load(&plugins_dir, self.agent_context.clone())
            .await;
        self.tools
            .adopt_registered(self.tool_server_handle.snapshot().definitions());
    }

    /// Subscribe the session's plugins to the process-wide agent channel.
    ///
    /// The session's own events already ride its bus; the two agent-class
    /// notifications do not, because the process starts and stops once while
    /// sessions come and go. The session's snapshot travels with the
    /// subscription, because a process-wide record carries no identity of its
    /// own: the observer reads the persona and model from it at each dispatch.
    ///
    /// Answers the observer task, or `None` when no plugin declared an
    /// agent-class capability: the zero-handler case spawns nothing.
    pub fn observe_agent_events(&self, agent_tx: &AgentTx) -> Option<JoinHandle<()>> {
        self.plugin_host
            .observe_agent(agent_tx, self.agent_context.clone())
    }

    /// Take the session-class observer task, so a surface drains the session's
    /// own beats before it publishes the process-wide agent stop.
    ///
    /// Answers the observer task, or `None` when no plugin declared a
    /// session-class capability.
    pub fn observe_session_events(&mut self) -> Option<SessionObserver> {
        self.plugin_host.take_session_observer()
    }

    /// End the session: the session's observer delivers what is queued and ends,
    /// bounded by the drain deadline, before the process exits.
    pub async fn shutdown_plugins(&mut self) {
        self.plugin_host.shutdown().await;
    }
}

// endregion: --- Plugin session

// region:    --- Constructors

use super::runtime_build::RuntimeBuildParams;
use super::runtime_parts::RuntimeParts;

impl AgentConversationRuntime {
    /// Compose the runtime from the parts a composition root supplies and the
    /// configuration only this constructor knows how to apply.
    ///
    /// `parts` carries what cannot be derived — provider, tools, session,
    /// persona, multi-agent state, engine, bus — one named field each, so a
    /// composition site that omits a part does not compile. Everything else is
    /// built here: the erased models, the MCP and permission state, the hook
    /// context and the compaction config.
    pub async fn compose(
        parts: RuntimeParts,
        config: RuntimeBuildParams,
    ) -> Result<Self, LabeledError> {
        use super::state::mcp::McpState;
        use super::state::permission::PermissionState;
        use crate::config::defaults;
        use crate::conversation::compaction::compactor::NuCompactor;
        use rig::DynModel;
        use rig::operation::Completion;

        let RuntimeParts {
            mut provider,
            tools,
            session,
            persona,
            multi,
            engine,
            bus,
        } = parts;
        // The active model configuration. `RuntimeBuildParams` carries it in its
        // own `config` field; every model identity below is derived from it.
        let active_config = config.config;

        // The child-priority policy is a startup fact: the degraded warning is
        // recorded once, here, and each spawn decides from the same PATH value.
        crate::child_priority::ChildPriority::probe().warn_if_degraded();

        // Extract max_tool_result_bytes before the config is consumed below.
        let max_tool_result_bytes = active_config
            .max_tool_result_bytes
            .unwrap_or(defaults::MAX_TOOL_RESULT_BYTES);
        // The agent snapshot reports the model the runtime starts on. Every switch
        // refreshes it from the post-switch state.
        let agent_context = config.agent_context;
        agent_context.set_model(crate::protocol::picker::format_active_model_identity(
            &active_config.provider,
            &active_config.model,
        ));
        // Resolve the repetition-guard flag before the config is consumed below:
        // when unset, the guard defaults to enabled.
        let repetition_guard = active_config
            .repetition_guard
            .unwrap_or(defaults::REPETITION_GUARD_ENABLED);
        // The summarizer is the active model: every compaction call and the notes
        // call run on it. The planning spec is the active model's too: rig-memory
        // sizes each summarized portion to its context window.
        let compaction_config = &active_config;
        log::info!(
            "compaction model: {}/{} (the active model)",
            compaction_config.provider,
            compaction_config.model
        );
        // The compaction settings ARE rig's `[compaction]` table: a missing block
        // leaves rig's own defaults, and a key rig does not define was refused by
        // the loader, not silently dropped here.
        let compaction_settings = config
            .plugin_config
            .as_ref()
            .and_then(|plugin_config| plugin_config.compaction)
            .unwrap_or_default();

        // The shared model is the single point of model identity: the agent is
        // built from it on every turn. It is constructed eagerly at startup so it
        // is ready for any operation (including `/compact` before the first turn),
        // and a switch marks it stale for its next use to rebuild.
        let (dyn_model, _wire_vendor) = provider
            .build_dyn_model()
            .await
            .map_err(|e| LabeledError::new(format!("Failed to build model: {e}")))?;
        let dyn_model = crate::conversation::state::provider::ModelSlot::from_model(dyn_model);

        // The planning spec follows the build: rig files a spec under the vendor
        // its wire reports, so the resolution takes that name. A config spelling
        // rig does not register therefore costs the session no compaction.
        let compaction_spec = crate::conversation::compaction::compactor::resolve_model_spec_for(
            compaction_config,
            config.plugin_config.as_ref(),
            provider.wire_vendor(),
        );

        // The compactor summarizes with the active model: the runtime's own
        // shared model cell, so every model rebuild reaches it, unless a
        // composition root built the model itself. It is a standalone service
        // invoked directly by the hook's compaction logic and by `/compact`.
        let compactor_model: Arc<Mutex<DynModel<Completion>>> = match config.compactor_model {
            Some(compactor_model) => compactor_model,
            None => dyn_model.cell(),
        };
        let compactor = NuCompactor::from_shared_model(
            compactor_model,
            bus.clone(),
            compaction_settings,
            compaction_spec,
        );

        // Surface what reading the session repaired, such as an image whose blob is
        // gone. A session that cannot be read still opens; the next save reports it.
        if let Some(session_id) = config.final_session_id.as_deref() {
            session.warn_repairs(session_id).await;
        }

        let compaction = compactor;

        // The session's plugins: the composition root loads them through this host
        // ([`PluginHost::load`]), which installs each declared handler and spawns
        // the session observer as its last step. Delivery is the observer's; load
        // dispatches no notification. A runtime composed with a host that loaded
        // nothing runs no plugin, and fires no notification on an empty list. The
        // host carries the resolved config, so a plugin's `agent-config` reads what
        // the user configured rather than an empty default.
        let plugin_host = crate::plugin::PluginHost::new(
            config.cwd.clone(),
            config.tool_server_handle.clone(),
            bus.clone(),
            config.plugin_config.clone().unwrap_or_default(),
        );

        Ok(Self {
            runtime: config.runtime,
            tool_server_handle: config.tool_server_handle,
            provider,
            tools,
            mcp_state: McpState::new(
                config.mcp_runtime,
                config.mcp_lifecycle_projection,
                config.mcp_server_configs,
                config.mcp_caller_cwd,
                config.mcp_registry,
                max_tool_result_bytes,
                config.vault,
            ),
            engine,
            plugin_host,
            final_session_id: config.final_session_id,
            permission_state: PermissionState::new(
                config.base_permissions,
                config.effective_permissions,
                config.cli_permissions_overlay,
                crate::tools::authz::SessionGrantCache::default(),
                config.permissions_startup_summary,
            ),
            session,
            persona,
            multi_agent: multi,
            cwd: config.cwd,
            paths: config.paths,
            interactive_pending: None,
            _gate_teardown: None,
            circuit_breaker: Arc::new(Mutex::new(McpCircuitBreaker::default())),
            doom_state: Arc::new(Mutex::new(crate::hook::DoomLoopState::default())),
            output_repetition: Arc::new(Mutex::new(
                crate::hook::output_repetition::RepetitionState::default(),
            )),
            repetition_guard,
            meter: crate::hook::AnchorMeter::default(),
            bus,
            agent_context,
            session_usage: crate::hook::TurnUsage::default(),
            store_latch: Default::default(),
            dyn_model,
            compaction,
        })
    }
}

// endregion: --- Constructors

// region:    --- Support

impl<Prov, Tools, Sess, Persona, Multi> AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager<InnerMemory = crate::session::CachedMemory>,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    /// Publish whether the compaction commands would do their work in the session
    /// now.
    ///
    /// One read, one publication: a surface derives each command's availability
    /// from this fact, and both the sweep and the undo consult the same answer
    /// before they dispatch. Recomputed where the answer changes — a session
    /// switch, the end of a turn, and the end of a rewrite. A runtime with no
    /// session attached publishes nothing.
    ///
    /// `&mut self` because the bus publication is the effect this method exists
    /// for, and the borrow keeps the caller's future `Send` without demanding
    /// `Sync` from every manager a runtime is generic over.
    async fn publish_compaction_availability(&mut self) {
        let Some(session_id) = self.final_session_id.as_deref() else {
            return;
        };
        let facts = command_availability(
            self.session.inner_memory(),
            session_id,
            self.compaction.settings(),
        )
        .await;
        let _ = self
            .bus
            .facts()
            .publish(FactRecord::CommandAvailability(facts));
    }
}

// endregion: --- Support

// region:    --- Seams

impl crate::conversation::contracts::DecisionSource for AgentConversationRuntime {
    /// Set the permission decision source of the composed runtime.
    ///
    /// `Some` installs the interactive surface's bridge: the gate publishes a
    /// request and parks the call until the surface answers on the map. `None`
    /// keeps the pre-determined policy, where `ask` resolves to deny.
    fn with_decision_source(self, resolver: Option<PendingPermissions>) -> Self {
        let gate_teardown = resolver.as_ref().map(|pending| {
            GateTeardown::new(
                Arc::clone(pending),
                self.bus.dispositions().clone(),
                self.bus.facts().clone(),
            )
        });
        Self {
            interactive_pending: resolver,
            _gate_teardown: gate_teardown,
            ..self
        }
    }
}

impl crate::conversation::contracts::RuntimeAccess for AgentConversationRuntime {
    fn paths(&self) -> &crate::config::Paths {
        Self::paths(self)
    }

    fn agent_context(&self) -> &crate::agent_context::AgentContext {
        Self::agent_context(self)
    }

    fn bus_handle(&self) -> crate::bus::Bus {
        Self::bus_handle(self)
    }

    fn provider_name(&self) -> &str {
        Self::provider_name(self)
    }

    fn model(&self) -> &str {
        Self::model(self)
    }

    fn mcp_caller_cwd(&self) -> Option<&std::path::Path> {
        Self::mcp_caller_cwd(self)
    }

    fn mcp_lifecycle_projection(&self) -> &[crate::tools::mcp::runtime::McpServerLifecycle] {
        Self::mcp_lifecycle_projection(self)
    }

    fn available_agent_summaries(&self) -> &[crate::protocol::persona::PersonaSummary] {
        Self::available_agent_summaries(self)
    }

    fn agent_identity(&self) -> Option<&str> {
        Self::agent_identity(self)
    }

    fn agent_icon(&self) -> Option<&str> {
        Self::agent_icon(self)
    }

    fn startup_plugin_config(&self) -> Option<&crate::config::PluginConfig> {
        Self::startup_plugin_config(self)
    }

    fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.spawn(future)
    }
}

impl crate::conversation::contracts::PluginSession for AgentConversationRuntime {
    async fn load_plugins(&mut self) {
        Self::load_plugins(self).await
    }

    fn observe_agent_events(&self, agent_tx: &AgentTx) -> Option<JoinHandle<()>> {
        Self::observe_agent_events(self, agent_tx)
    }

    fn observe_session_events(&mut self) -> Option<SessionObserver> {
        Self::observe_session_events(self)
    }

    async fn shutdown_plugins(&mut self) {
        Self::shutdown_plugins(self).await
    }

    fn plugin_summary(&self) -> Vec<crate::bus::FactRecord> {
        self.plugin_host.summary().to_vec()
    }
}

// endregion: --- Seams

#[cfg(test)]
#[path = "../../test/conversation/runtime.rs"]
mod runtime_test;

/// The plugin journey's harness hand-constructs this runtime, so its tests are
/// declared here, beside the fields they set. The files live in `test/plugin/`.
#[cfg(test)]
#[path = "../../test/plugin/mod.rs"]
mod plugin_test;
