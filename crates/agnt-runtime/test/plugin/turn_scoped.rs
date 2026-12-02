//! The turn-scoped rule: the text a session's prompt filters compose rides the
//! turn's user message and never the system block.
//!
//! A system block whose bytes change every turn busts the provider's prefix
//! cache from that block onward. The block must therefore hold the same bytes
//! with a per-turn filter loaded as without one, and the filter's answer must
//! be a part of the turn's own user message.

use nu_protocol::Span;
use rig::test_utils::{MockCompletionModel, MockStreamEvent};

use super::Result;
use super::harness::*;
use crate::conversation::turn::TurnEnd;
use crate::protocol::contracts::CoreRuntime;

/// WHEN a plugin's `on_prompt` returns per-turn text, THE request's system block
/// SHALL be byte-identical to the same turn run with no plugin, every turn.
#[tokio::test]
async fn test_plugin_turn_scoped_augmentation_keeps_the_system_block_byte_identical() -> Result<()>
{
    // -- Setup & Fixtures: one root, so both runtimes render one cwd; the first
    // loads the recall filter, the control loads no plugin.
    let owner = tempfile::tempdir()?;
    let prompts = ["remember the milk", "order more tea"];
    let mut with_plugin =
        PluginHarness::build_at(owner.path(), "on-prompt", replay_model(prompts.len())).await?;
    let mut without_plugin = PluginHarness::build_without_plugins_at(
        owner.path(),
        "on-prompt",
        replay_model(prompts.len()),
    )
    .await?;

    // -- Exec: the same prompts through both runtimes
    for prompt in prompts {
        for harness in [&mut with_plugin, &mut without_plugin] {
            let end = harness
                .runtime
                .execute_turn(prompt.to_string(), None, Span::test_data(), None)
                .await;
            assert!(
                matches!(end, TurnEnd::Completed { .. }),
                "the turn must complete; got {end:?}"
            );
        }
    }

    // -- Check: every turn's system block holds the same bytes as the
    // plugin-less turn's, and only the decorated turn carries the filter's text.
    let decorated = with_plugin.requests();
    let plain = without_plugin.requests();
    assert_eq!(decorated.len(), prompts.len(), "one model call per turn");
    assert_eq!(plain.len(), prompts.len(), "one model call per turn");
    for (turn, (decorated, plain)) in decorated.iter().zip(&plain).enumerate() {
        let decorated_system =
            system_text(decorated).ok_or("the plugin turn sends a system block")?;
        let plain_system = system_text(plain).ok_or("the control turn sends a system block")?;
        assert_eq!(
            decorated_system, plain_system,
            "turn {turn}: the system block must hold the same bytes with a per-turn filter \
             as without one"
        );
        let parts = prompt_parts(decorated);
        assert!(
            parts
                .iter()
                .any(|part| part.contains(&format!("RECALL[{}]", prompts[turn]))),
            "turn {turn}: the filter's text must ride the turn; got {parts:?}"
        );
    }
    assert_eq!(
        prompt_parts(&plain[0]),
        vec!["remember the milk".to_string()],
        "the plugin-less turn's user message carries the prompt alone"
    );
    Ok(())
}

// region:    --- Support

/// A model that answers `turns` turns with the same short reply.
fn replay_model(turns: usize) -> MockCompletionModel {
    let turns: Vec<Vec<MockStreamEvent>> = (0..turns)
        .map(|_| {
            vec![
                MockStreamEvent::Text("noted".to_string()),
                MockStreamEvent::final_response_with_default_usage(),
            ]
        })
        .collect();
    MockCompletionModel::from_stream_turns(turns)
}

// endregion: --- Support
