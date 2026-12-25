use super::*;

use agnt_runtime::tools::closure::ClosureParameter;
use nu_protocol::{BlockId, Span, Spanned, Value, engine::Closure};
use serde_json::json;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

/// A closure whose parameters are `params`, in order.
fn resolved_with(params: Vec<ClosureParameter>) -> ResolvedClosure {
    ResolvedClosure {
        closure: Spanned {
            item: Closure {
                block_id: BlockId::new(0),
                captures: Vec::new(),
            },
            span: Span::unknown(),
        },
        params,
    }
}

fn param(name: &str) -> ClosureParameter {
    ClosureParameter {
        name: name.to_string(),
        is_required: true,
    }
}

// endregion: --- Test Support

// region:    --- Tests

/// WHEN the arguments are an object, THE call SHALL feed the closure's
/// parameters in `params` order, an absent parameter answering nothing.
#[test]
fn test_command_agent_closure_support_resolved_positional_args_fill_parameters_in_order()
-> Result<()> {
    // -- Setup & Fixtures
    let resolved = resolved_with(vec![param("x"), param("y")]);

    // -- Exec
    let positional = resolved.positional_args(&json!({ "y": 2 }))?;

    // -- Check
    assert_eq!(
        positional,
        vec![
            Value::nothing(Span::unknown()),
            Value::int(2, Span::unknown())
        ],
        "an object's fields fill the parameters in order, absent ones answering nothing"
    );
    Ok(())
}

/// WHEN the argument is any other value, THE value SHALL be the closure's one
/// positional argument.
#[test]
fn test_command_agent_closure_support_resolved_positional_args_pass_a_bare_value_through()
-> Result<()> {
    // -- Setup & Fixtures
    let resolved = resolved_with(vec![param("x")]);

    // -- Exec
    let positional = resolved.positional_args(&json!("bare"))?;

    // -- Check
    assert_eq!(
        positional,
        vec![Value::string("bare", Span::unknown())],
        "a bare value is the closure's one positional argument"
    );
    Ok(())
}

#[test]
fn test_command_agent_closure_support_conversion_json_to_nu_value_scalars() -> Result<()> {
    // -- Setup & Fixtures
    let span = Span::unknown();

    // -- Exec & Check
    assert_eq!(json_to_nu_value(&json!(null), span)?, Value::nothing(span));
    assert_eq!(
        json_to_nu_value(&json!(true), span)?,
        Value::bool(true, span)
    );
    assert_eq!(json_to_nu_value(&json!(42), span)?, Value::int(42, span));
    assert_eq!(json_to_nu_value(&json!(-7), span)?, Value::int(-7, span));
    assert_eq!(
        json_to_nu_value(&json!(1.5), span)?,
        Value::float(1.5, span)
    );
    assert_eq!(
        json_to_nu_value(&json!("hi"), span)?,
        Value::string("hi", span)
    );
    Ok(())
}

#[test]
fn test_command_agent_closure_support_conversion_json_to_nu_value_containers() -> Result<()> {
    // -- Setup & Fixtures
    let span = Span::unknown();
    let json = json!({"a": [1, "two", null], "b": {"c": true}});

    // -- Exec
    let value = json_to_nu_value(&json, span)?;

    // -- Check
    assert_eq!(nu_value_to_json(&value)?, json);
    Ok(())
}

#[test]
fn test_command_agent_closure_support_conversion_nu_value_to_json_scalars() -> Result<()> {
    // -- Setup & Fixtures
    let span = Span::unknown();

    // -- Exec & Check
    assert_eq!(nu_value_to_json(&Value::nothing(span))?, json!(null));
    assert_eq!(nu_value_to_json(&Value::bool(false, span))?, json!(false));
    assert_eq!(nu_value_to_json(&Value::int(-7, span))?, json!(-7));
    assert_eq!(nu_value_to_json(&Value::float(2.25, span))?, json!(2.25));
    assert_eq!(nu_value_to_json(&Value::string("s", span))?, json!("s"));
    Ok(())
}

#[test]
fn test_command_agent_closure_support_conversion_nu_value_to_json_containers() -> Result<()> {
    // -- Setup & Fixtures
    let span = Span::unknown();
    let value = Value::list(
        vec![
            Value::int(1, span),
            Value::record(
                nu_protocol::record! { "k" => Value::string("v", span) },
                span,
            ),
        ],
        span,
    );

    // -- Exec & Check
    assert_eq!(nu_value_to_json(&value)?, json!([1, {"k": "v"}]));
    Ok(())
}

#[test]
fn test_command_agent_closure_support_conversion_nu_value_to_json_unsupported_type_errors()
-> Result<()> {
    // -- Setup & Fixtures
    let span = Span::unknown();

    // -- Exec
    let err = nu_value_to_json(&Value::duration(1, span))
        .err()
        .ok_or("duration must not convert to JSON")?;

    // -- Check
    assert_eq!(err.error, "Unsupported value type");
    Ok(())
}

#[test]
fn test_command_agent_closure_support_conversion_nu_value_to_json_non_finite_float_errors()
-> Result<()> {
    // -- Setup & Fixtures
    let span = Span::unknown();

    // -- Exec
    let err = nu_value_to_json(&Value::float(f64::NAN, span))
        .err()
        .ok_or("NaN must not convert to JSON")?;

    // -- Check
    assert_eq!(err.error, "Invalid float value");
    Ok(())
}

// endregion: --- Tests
