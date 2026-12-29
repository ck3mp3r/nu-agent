//! The turn the runtime executes: the prompt composition, the executor it
//! builds, and the end it classifies.

use std::sync::{Arc, Mutex};

use super::super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use super::super::turn::TurnEnd;
use super::AgentRuntime;
use super::build_system_preamble;
use crate::conversation::managers::SessionManager;
use crate::conversation::state::permission::GateTeardown;
use crate::error::RuntimeError;
use crate::plugin::on_prompt::PromptBudget;
use crate::protocol::contracts::CoreRuntime;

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
        task_id: Option<String>,
    ) -> TurnEnd {
        use super::super::turn::TurnFailure;
        use super::super::turn::executor::{
            ExecuteInput, ExecuteOutcome, ToolInfra, TurnExecutor, build_response,
        };
        use crate::hook::{
            ChannelGatePermissionResolver, InteractivePermissionResolver, PolicyPermissionResolver,
        };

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

        // Build system preamble from cached components. The parts are the
        // session's fixed material only: the turn's own context rides the user
        // message, so these bytes hold from turn to turn.
        let cwd_str = self.cwd.to_str().map(|s| format!("Working directory: {s}"));
        let preamble = build_system_preamble(
            cwd_str.as_deref(),
            self.provider.provider_config().preamble.as_deref(),
            self.persona.agent_persona_body(),
            self.persona.cached_agents_chain(),
            self.persona.cached_available_skills(),
        );

        log::debug!(
            "execute_turn: preamble present={}, preamble_len={}",
            preamble.is_some(),
            preamble.as_ref().map_or(0, |p| p.len())
        );

        // The compactor summarizes against the same system preamble this turn
        // runs under, so a summary carries the constraints that steer the
        // session even when no message restates them.
        self.compaction.set_preamble(preamble.clone());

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

        // The trigger's estimate counts the request the agent sends, so the
        // meter takes the same fixed inputs the request carries: this turn's
        // preamble, and those tool definitions as JSON.
        let tools = match serde_json::to_string(&visible_tool_definitions) {
            Ok(json) => Some(json),
            Err(error) => {
                log::warn!("execute_turn: tool definitions not counted: {error}");
                None
            }
        };
        self.meter.set_fixed_inputs(preamble.clone(), tools);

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
            // The turn runs on the model the slot holds: `ensure_active_model`
            // built it above, so the slot serves it. The turn takes its own
            // handle on it, so a switch landing after this turn cannot change
            // the model this one already read.
            let Some(turn_model) = self.dyn_model.try_built() else {
                return TurnEnd::Failed(TurnFailure::from_error(RuntimeError::Custom(
                    "the session has no model to run this turn on".to_string(),
                )));
            };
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
                    store_latch: self.store_latch.clone(),
                    pending_summary: crate::hook::chain::PendingSummary::default(),
                    turn_usage: crate::hook::TurnUsage::default(),
                    session_usage: self.session_usage.clone(),
                    bus: self.bus.clone(),
                    cwd: self.cwd.clone(),
                },
                Arc::new(Mutex::new(turn_model)),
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
                )
                .with_plugin_previews(self.plugin_host.previews());
                executor
                    .execute(
                        ExecuteInput {
                            prompt,
                            preamble,
                            augmentation,
                            context,
                            task_id,
                        },
                        resolver,
                        self.final_session_id.as_deref(),
                    )
                    .await
            } else if let Some(channels) = self.gate_channels.clone() {
                // The surface hosts the gate: the resolver publishes the card on
                // the surface's ask channel and the record the surface settles is
                // the answer. The pre-determined policy would deny an ask without
                // the surface that can answer it ever seeing one.
                let permission_resolver = ChannelGatePermissionResolver {
                    channels,
                    permissions: Arc::clone(&permissions),
                    session_grants: Arc::clone(&session_grants),
                    closure_registry: Arc::clone(&closure_registry),
                    mcp_registry: Arc::clone(&mcp_registry),
                    cwd: self.cwd.clone(),
                    previews: self.plugin_host.previews(),
                    turn_tools: None,
                };
                executor
                    .execute(
                        ExecuteInput {
                            prompt,
                            preamble,
                            augmentation,
                            context,
                            task_id,
                        },
                        permission_resolver,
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
                    turn_tools: None,
                };
                executor
                    .execute(
                        ExecuteInput {
                            prompt,
                            preamble,
                            augmentation,
                            context,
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
