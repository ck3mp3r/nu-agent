//! The session's own state and the synchronous work over it: the eval of a
//! script, a closure or a declared tool's command.

// region:    --- Modules

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use nu_protocol::ast::{Block, Pipeline};
use nu_protocol::debugger::WithoutDebug;
use nu_protocol::engine::{Closure, EngineState, Stack, StateWorkingSet};
use nu_protocol::shell_error::generic::GenericError;
use nu_protocol::{DeclId, PipelineData, ShellError, Signals, Signature, Span, Spanned, Value};

use crate::plugin::json;

use super::{EngineError, EvalClass, Result, ToolGate, lock};

// endregion: --- Modules

// region:    --- Constants

/// The file name the parser records for a script that came from no file: a source
/// string the host evaluates, whose spans belong to no path on disk.
const SCRIPT_NAME: &str = "plugin";

// endregion: --- Constants

// region:    --- Types

/// The state one session's evaluation serialises on.
///
/// The two cells are locked in one order everywhere — state, then stack — so a
/// nested eval cannot deadlock against its caller.
pub(super) struct SessionEngine {
    /// The session's declarations and parsed blocks.
    pub(super) state: Mutex<EngineState>,
    /// The session's variables and env overlays.
    pub(super) stack: Mutex<Stack>,
    /// The signals a tool evaluation runs under: the session's own interrupt
    /// source, which a turn cancel sets.
    pub(super) tool_signals: Signals,
    /// The turn's interrupt gate, when the host runs this session: every tool
    /// evaluation takes it, and the turn's scope exit clears the flag through it.
    pub(super) gate: Option<ToolGate>,
}

// endregion: --- Types

// region:    --- SessionEngine

impl SessionEngine {
    /// Run `source` as a plugin script and answer what it produced.
    pub(super) fn evaluate_script(&self, source: &str) -> Result<Value> {
        let mut state = lock(&self.state);
        let mut stack = lock(&self.stack);
        let (answer, _commands) = run_script(&mut state, &mut stack, source, None)?;
        Ok(answer)
    }

    /// Run `closure` with `positional` bound to its parameters.
    pub(super) fn evaluate_closure(
        &self,
        closure: &Spanned<Closure>,
        positional: Vec<Value>,
        input: Option<Value>,
    ) -> Result<Value> {
        let state = lock(&self.state);
        let stack = lock(&self.stack);
        let input = input.map_or_else(PipelineData::empty, |value| {
            PipelineData::value(value, None)
        });
        let execution =
            nu_engine::ClosureEvalOnce::try_new(&state, &stack, closure.item.clone(), closure.span)
                .map_err(EngineError::eval)?
                .add_args(positional)
                .map_err(EngineError::eval)?
                .run_with_input(input)
                .map_err(EngineError::eval)?;
        execution
            .into_value(closure.span)
            .map_err(EngineError::eval)
    }

    /// Call the script's own command `command` with `arguments` bound to its
    /// positional parameters, in signature order, under the interrupt source
    /// `class` names.
    ///
    /// The class's signals are injected into the session state here, under the
    /// state lock the evaluation holds for its whole length, and the signals the
    /// state carried are restored before the lock is released: no evaluation ever
    /// sees another class's interrupt source, and none outlives the eval that set
    /// it. A handler runs under a flag nothing sets, so a turn cancel cannot take
    /// a beat with it; a tool call runs under the turn's flag, so the same cancel
    /// still kills the process group that call started.
    pub(super) fn evaluate_tool(
        &self,
        command: &str,
        arguments: &serde_json::Value,
        class: EvalClass,
    ) -> Result<serde_json::Value> {
        let mut state = lock(&self.state);
        let stack = lock(&self.stack);
        let restored = state.signals().clone();
        state.set_signals(self.signals_for(class));
        let gate = self.tool_gate(class);
        if let Some(gate) = &gate {
            gate.enter();
        }
        let answer = call_command(&state, &stack, command, arguments);
        state.set_signals(restored);
        if let Some(gate) = gate {
            gate.leave();
        }
        let value = answer?;
        json::json_of(&value).ok_or_else(|| EngineError::Arguments {
            command: command.to_string(),
            message: "the tool's answer has no JSON form".to_string(),
        })
    }

    /// The interrupt source `class` evaluates under.
    ///
    /// The two handler classes are built a flag of their own that nothing ever
    /// sets, so their evaluations run to completion whatever the session does.
    fn tool_gate(&self, class: EvalClass) -> Option<ToolGate> {
        match class {
            EvalClass::Tool => self.gate.clone(),
            EvalClass::Lifecycle | EvalClass::Prompt => None,
        }
    }

    fn signals_for(&self, class: EvalClass) -> Signals {
        match class {
            EvalClass::Tool => self.tool_signals.clone(),
            EvalClass::Lifecycle | EvalClass::Prompt => {
                Signals::new(Arc::new(AtomicBool::new(false)))
            }
        }
    }
}

// endregion: --- SessionEngine

// region:    --- Support

/// Parse and run `source` into the session, answering what it produced and the
/// name of every command it defined.
///
/// `script` is the file `source` was read from, when it has one. The parser keeps
/// that file on its own file stack for the parse, so a `use` statement in the
/// script resolves relative to the script's directory — the plugin's — and not to
/// the session's cwd.
///
/// One pipeline per block is what makes the cancel check between pipelines
/// possible: the engine runs them one at a time, so the session's flag is read
/// at each boundary.
pub(super) fn run_script(
    state: &mut EngineState,
    stack: &mut Stack,
    source: &str,
    script: Option<&Path>,
) -> Result<(Value, Vec<String>)> {
    let defined_from = state.num_decls();
    let block = script_block(state, source, script)?;
    let span = block.span.unwrap_or_else(Span::unknown);
    let mut answer = Value::nothing(span);

    for pipeline in &block.pipelines {
        state.signals().check(&span).map_err(EngineError::eval)?;
        let pipeline = pipeline_block(state, pipeline)?;
        let execution =
            nu_engine::eval_block::<WithoutDebug>(state, stack, &pipeline, PipelineData::empty())
                .map_err(EngineError::eval)?;
        let returned = execution.early_return;
        answer = execution.body.into_value(span).map_err(EngineError::eval)?;
        if returned {
            break;
        }
    }

    let commands = (defined_from..state.num_decls())
        .map(|index| state.get_decl(DeclId::new(index)).name().to_string())
        .collect();
    Ok((answer, commands))
}

/// Call the script's own command `command` with `arguments` bound to its
/// positional parameters, in signature order.
pub(super) fn call_command(
    state: &EngineState,
    stack: &Stack,
    command: &str,
    arguments: &serde_json::Value,
) -> Result<Value> {
    let decl_id = state
        .find_decl(command.as_bytes(), &[])
        .ok_or_else(|| EngineError::MissingCommand(command.to_string()))?;
    let decl = state.get_decl(decl_id);
    let block_id = decl
        .block_id()
        .ok_or_else(|| EngineError::MissingCommand(command.to_string()))?;
    let span = state.get_block(block_id).span.unwrap_or_else(Span::unknown);
    state.signals().check(&span).map_err(EngineError::eval)?;

    let positional =
        positional_arguments(&decl.signature(), arguments, span).map_err(|message| {
            EngineError::Arguments {
                command: command.to_string(),
                message,
            }
        })?;
    let closure = Closure {
        block_id,
        captures: Vec::new(),
    };

    let execution = nu_engine::ClosureEvalOnce::try_new(state, stack, closure, span)
        .map_err(EngineError::eval)?
        .add_args(positional)
        .map_err(EngineError::eval)?
        .run_with_input(PipelineData::empty())
        .map_err(EngineError::eval)?;
    execution.into_value(span).map_err(EngineError::eval)
}

/// Parse `source` into the session's state and answer its block.
///
/// A file-backed script goes onto the parser's file stack first, under its own
/// path: that path is the base the parser resolves the script's `use` statements
/// against, so `use helpers.nu *` finds the plugin directory's `helpers.nu`.
///
/// A `def` body is compiled to IR while it is parsed, and the compiler's failure
/// is recorded rather than raised. Reading the recorded errors here is what makes
/// a handler whose body does not compile fail the load, instead of registering
/// with no compiled block and answering "Can't evaluate block in IR mode" at the
/// first eval — an error that names neither the handler nor the construct.
fn script_block(
    state: &mut EngineState,
    source: &str,
    script: Option<&Path>,
) -> Result<Arc<Block>> {
    let mut working_set = StateWorkingSet::new(state);
    let name = script.map_or_else(
        || SCRIPT_NAME.to_string(),
        |script| script.display().to_string(),
    );
    let stacked = push_script(&mut working_set, script);
    let block = nu_parser::parse(&mut working_set, Some(&name), source.as_bytes(), false);
    if stacked {
        working_set.files.pop();
    }
    if let Some(error) = working_set.parse_errors.first() {
        let error = ShellError::from(GenericError::new(name, error.to_string(), error.span()));
        return Err(EngineError::eval(error));
    }
    if let Some(error) = working_set.compile_errors.first() {
        return Err(EngineError::Compile(error.clone()));
    }
    let delta = working_set.render();
    state.merge_delta(delta).map_err(EngineError::eval)?;
    Ok(block)
}

/// Put `script` on the parser's file stack, and answer whether it landed there.
///
/// The stack is what the parser reads the base of a relative `use` from, so the
/// script's own file is what makes its imports directory-relative. A file the
/// stack refuses — the same script imported from itself — is a parse error, and
/// nothing was pushed for the caller to pop.
fn push_script(working_set: &mut StateWorkingSet, script: Option<&Path>) -> bool {
    let Some(script) = script else {
        return false;
    };
    if let Err(error) = working_set
        .files
        .push(script.to_path_buf(), Span::unknown())
    {
        working_set.error(error);
        return false;
    }
    true
}

/// `pipeline` as a block of its own, compiled to IR.
///
/// One pipeline per block is what makes the cancel check between pipelines
/// possible: the engine runs them one at a time, so the session's flag is read
/// at each boundary. Each block compiles on its own; the parse happened once.
fn pipeline_block(state: &EngineState, pipeline: &Pipeline) -> Result<Block> {
    let mut block = Block::from(std::iter::once(pipeline.clone()));
    block.ir_block = Some(nu_engine::compile(&StateWorkingSet::new(state), &block)?);
    Ok(block)
}

/// The positional values `arguments` names, in the order `signature` declares
/// them.
///
/// A declared tool's parameters are named, and the command that implements the
/// tool declares the same names in the order it takes them. A rest parameter has
/// no single name to read, so it receives nothing: a declared tool maps its
/// arguments to named parameters.
fn positional_arguments(
    signature: &Signature,
    arguments: &serde_json::Value,
    span: Span,
) -> core::result::Result<Vec<Value>, String> {
    let named = arguments
        .as_object()
        .ok_or_else(|| "the arguments must be a JSON object".to_string())?;
    let mut positional = Vec::new();
    for parameter in signature
        .required_positional
        .iter()
        .chain(signature.optional_positional.iter())
    {
        let Some(value) = named.get(&parameter.name) else {
            if signature
                .required_positional
                .iter()
                .any(|required| required.name == parameter.name)
            {
                return Err(format!("the argument `{}` is required", parameter.name));
            }
            break;
        };
        positional.push(
            json::value_of(value, span)
                .ok_or_else(|| format!("the argument `{}` has no engine form", parameter.name))?,
        );
    }
    Ok(positional)
}

// endregion: --- Support
