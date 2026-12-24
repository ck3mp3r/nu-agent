//! The closure contract: a closure literal the script evaluated is callable
//! through the engine's evaluator and answers its own value.

use nu_protocol::{Spanned, Value};

use crate::plugin::HostServices;
use crate::tools::closure::ClosureEvaluator;

use super::EmbeddedEngine;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

#[tokio::test]
async fn test_plugin_engine_eval_closure_answers_the_closures_value() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;
    let evaluated = engine.eval_script("{|x| $x + 1}").await?;
    let Value::Closure {
        val, internal_span, ..
    } = evaluated
    else {
        return Err(format!("a closure literal must evaluate to a closure: {evaluated:?}").into());
    };
    let closure = Spanned {
        item: *val,
        span: internal_span,
    };

    // -- Exec
    let value = engine.eval_closure(&closure, vec![Value::int(41, internal_span)], None)?;

    // -- Check
    assert_eq!(
        value.as_int()?,
        42,
        "the closure's own value must come back"
    );
    Ok(())
}

// endregion: --- Tests
