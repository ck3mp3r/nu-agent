//! The drain's own contract: the gate-lane sweep, beat by beat.
//!
//! The loops are driven through their real fixtures here, so the sweep's
//! decisions — what draws, in which order, and how many — are pinned without a
//! live runtime.

use super::*;

use agnt_runtime::protocol::events::{PermissionRecord, RequestId, SessionRecord, ToolCall};
use agnt_runtime::tools::handler::ToolSource;
use agnt_tty::renderer::UiRenderer;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the sweep is handed one beat and the lane holds nothing else, THEN THE
/// sweep SHALL draw that one beat and answer 1.
#[tokio::test]
async fn test_mode_drain_draw_permission_lane_draws_the_waking_beat_alone() -> Result<()> {
    // -- Setup & Fixtures: the lane, subscribed before the beat publishes.
    let bus = agnt_runtime::bus::Bus::default();
    let mut rx = bus.dispositions().subscribe();
    bus.dispositions()
        .publish(requested("perm-00000000000000a1"))
        .map_err(|e| format!("the drain must be subscribed before the beat: {e:?}"))?;
    let first = rx
        .recv()
        .await
        .map_err(|_| "the lane must hand the waking beat")?;
    let mut sink = StringSink::default();

    // -- Exec
    let count = super::draw_permission_lane(&mut rx, first, |record| {
        sink.draw(RenderInput::Record(record))
    });

    // -- Check
    assert_eq!(count, 1, "the waking beat is the only one drawn");
    assert_eq!(sink.drawn.len(), 1, "the renderer draws exactly one record");
    assert_eq!(
        sink.request_ids()?,
        vec!["perm-00000000000000a1".to_string()],
        "the beat reaches the renderer as the wrapped record it published"
    );
    Ok(())
}

/// WHEN the sweep is handed one beat with beats queued behind it, THEN THE
/// sweep SHALL draw them oldest-first, answer 1 + N, and leave the lane empty.
#[tokio::test]
async fn test_mode_drain_draw_permission_lane_draws_the_queue_oldest_first() -> Result<()> {
    // -- Setup & Fixtures: one waking beat and three queued behind it.
    let bus = agnt_runtime::bus::Bus::default();
    let mut rx = bus.dispositions().subscribe();
    let ids = [
        "perm-00000000000000b1",
        "perm-00000000000000b2",
        "perm-00000000000000b3",
        "perm-00000000000000b4",
    ];
    for id in ids {
        bus.dispositions()
            .publish(requested(id))
            .map_err(|e| format!("the drain must be subscribed before the beats: {e:?}"))?;
    }
    let first = rx
        .recv()
        .await
        .map_err(|_| "the lane must hand the waking beat")?;
    let mut sink = StringSink::default();

    // -- Exec
    let count = super::draw_permission_lane(&mut rx, first, |record| {
        sink.draw(RenderInput::Record(record))
    });

    // -- Check
    assert_eq!(
        count,
        ids.len(),
        "the waking beat and every queued beat draw"
    );
    assert_eq!(
        sink.request_ids()?,
        ids.iter().map(|id| id.to_string()).collect::<Vec<_>>(),
        "one wake draws the whole queue, in publication order"
    );
    assert!(
        rx.try_recv().is_err(),
        "the strict lane is drained to empty"
    );
    Ok(())
}

// region:    --- Test Support

/// The renderer a drain draws on, reduced to the records it received.
///
/// A drain hands its renderer one wrapped record per beat; keeping the records
/// is the whole of what this test needs from a surface.
#[derive(Default)]
struct StringSink {
    drawn: Vec<SessionRecord>,
}

impl StringSink {
    /// The request ids the drawn records name, in draw order.
    fn request_ids(&self) -> core::result::Result<Vec<String>, String> {
        self.drawn
            .iter()
            .map(|record| match record {
                SessionRecord::Permission(PermissionRecord::Requested { request_id, .. }) => {
                    Ok(request_id.as_str().to_string())
                }
                other => Err(format!(
                    "every drawn record must wrap a lane beat: {other:?}"
                )),
            })
            .collect()
    }
}

impl UiRenderer for StringSink {
    fn draw(&mut self, input: RenderInput<'_>) {
        if let RenderInput::Record(record) = input {
            self.drawn.push(record.clone());
        }
    }

    fn flush(&mut self) {}
}

/// A gate's opening beat, naming the request it opens.
fn requested(request_id: &str) -> PermissionRecord {
    PermissionRecord::Requested {
        request_id: RequestId::from_minted(request_id),
        call: ToolCall::new("nu", ToolSource::Builtin, "{}"),
        rule_identity: "global:*".to_string(),
        scope: "global".to_string(),
        pattern: "*".to_string(),
        target_field: None,
        mode: None,
        summary: "{}".to_string(),
        shows_preview: false,
        preview: None,
    }
}

// endregion: --- Test Support
