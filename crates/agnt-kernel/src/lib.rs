//! agnt-kernel — the eventing substrate of nu-agent.
//!
//! Invariant 0: the kernel carries data, eventing mechanics, and canonical
//! vocabulary only. The vocabulary is part of the data plane: domain event and
//! wire names, including mechanism-derived event kinds (such as the `Mcp*`
//! kinds), the A2A protocol record vocabulary in `a2a`, and the one canonical
//! wire-name table a kernel type owns (`as_str`). What may not appear in this
//! crate is a surface's rendering or a consumer concern — no display, no
//! layout, no text shaped for one renderer — and the kernel must not depend on
//! any surface or transport crate.

// region:    --- Modules

pub mod a2a;
pub mod builtin;
pub mod bus;
pub mod plugin;
pub mod records;
pub mod vocabulary;

pub use a2a::{
    A2aTaskRecord, ExternalArtifact, ExternalDataContent, ExternalFileContent, ExternalMessage,
    ExternalPart, ExternalRole, ExternalTaskRecord, ExternalTaskState, ExternalTaskStatus,
};
pub use builtin::{BuiltinKind, ToolKind};
pub use plugin::{
    PluginCapability, PluginCommand, PluginCommandSummary, PluginManifest, PluginTool,
    UnknownCapability,
};
pub use vocabulary::ToolName;

pub use bus::{ActiveModel, ToolPermissionAction, ToolPermissionRow};

pub use records::{
    AutoResolution, CompactionRecord, CompactionSource, ErrorRecord, InferenceId, InferenceRecord,
    NoticeKind, NoticeRecord, PermissionDecision, PermissionRecord, PromptRecord, PromptStamps,
    RequestId, SessionId, SessionLifecycle, SessionRecord, StopCause, SummaryStage, ToolCall,
    ToolCallId, ToolErrorKind, ToolOutcome, ToolRecord, ToolSource, ToolStatus, TurnRecord, Usage,
};

// endregion: --- Modules

// region:    --- Tests

#[cfg(test)]
#[path = "../test/support.rs"]
pub(crate) mod test_support;

#[cfg(test)]
#[path = "../test/builtin.rs"]
mod builtin_test;

#[cfg(test)]
#[path = "../test/plugin.rs"]
mod plugin_test;

#[cfg(test)]
#[path = "../test/plugin/tool.rs"]
mod plugin_tool_test;

#[cfg(test)]
#[path = "../test/bus/test.rs"]
mod bus_test;

#[cfg(test)]
#[path = "../test/records/inference.rs"]
mod records_inference_test;

#[cfg(test)]
#[path = "../test/records/tool.rs"]
mod records_tool_test;

#[cfg(test)]
#[path = "../test/records/permission.rs"]
mod records_permission_test;

#[cfg(test)]
#[path = "../test/records/gate.rs"]
mod records_gate_test;

#[cfg(test)]
#[path = "../test/records/compaction.rs"]
mod records_compaction_test;

#[cfg(test)]
#[path = "../test/records/session.rs"]
mod records_session_test;

#[cfg(test)]
#[path = "../test/records/a2a.rs"]
mod records_a2a_test;

// endregion: --- Tests
