//! The plugin boundary's two JSON transforms: JSON in, engine data out, and
//! back again.

use nu_protocol::Span;

use crate::plugin::json;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// Every JSON shape the manifest can carry survives the trip into the engine and
/// back, so a declared tool's arguments and answer keep their shape.
#[test]
fn test_plugin_json_round_trips_every_data_shape() -> Result<()> {
    // -- Setup & Fixtures
    let span = Span::test_data();
    let document = serde_json::json!({
        "name": "Ada",
        "count": 2,
        "ratio": 0.5,
        "tags": ["one", "two"],
        "flag": true,
        "none": null
    });

    // -- Exec
    let value =
        json::value_of(&document, span).ok_or("every JSON shape must have an engine form")?;
    let round_tripped = json::json_of(&value);

    // -- Check
    assert_eq!(
        round_tripped.as_ref(),
        Some(&document),
        "the trip into the engine and back must preserve the document"
    );
    Ok(())
}

/// An integer too large for the engine's `int` keeps its value as a float rather
/// than failing the call.
#[test]
fn test_plugin_json_keeps_an_oversized_integer_as_a_float() -> Result<()> {
    // -- Setup & Fixtures
    let span = Span::test_data();
    let document = serde_json::json!(u64::MAX);

    // -- Exec
    let value = json::value_of(&document, span).ok_or("a number must have an engine form")?;

    // -- Check
    assert!(
        matches!(value, nu_protocol::Value::Float { .. }),
        "a number beyond `int` must stay a number, not vanish; got {value:?}"
    );
    Ok(())
}
