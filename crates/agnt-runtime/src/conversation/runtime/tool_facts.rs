//! The tool permission fact: the panel rows a surface folds when the tool
//! surface changes while a Tools panel is already open.

use crate::bus::{FactRecord, Facts};
use crate::protocol::ToolPermissionSnapshot;

// region:    --- Functions

/// Publish `runtime`'s tool permission rows as one [`FactRecord::ToolPermissions`]
/// fact.
///
/// Best effort, as every fact publication is: the state change the caller made
/// has already taken effect, and a closed bus must not undo it. The rows are read
/// fresh from the snapshot on every call, so two calls over the same state publish
/// equal rows.
pub(super) fn publish_tool_permissions<R>(runtime: &R, facts: &Facts)
where
    R: ToolPermissionSnapshot,
{
    let _ = facts.publish(FactRecord::ToolPermissions {
        rows: runtime.tool_permission_snapshot(),
    });
}

// endregion: --- Functions
