// region:    --- Modules

pub(crate) mod availability;
pub mod compactor;
pub(crate) mod engine;
pub(crate) mod estimate;
pub(crate) mod file_ops;
pub(crate) mod handback;
pub(crate) mod planning;
pub(crate) mod serialize;
pub(crate) mod summary;
pub(crate) mod supersede;
pub(crate) mod undo;

pub(crate) use availability::{NOTHING_TO_SUMMARIZE, command_availability};

// endregion: --- Modules

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/conversation/compaction/compactor.rs"]
mod compactor_test;

#[cfg(test)]
#[path = "../../../test/conversation/compaction/summary/templates.rs"]
mod summary_templates_test;

#[cfg(test)]
#[path = "../../../test/conversation/compaction/summary/preamble.rs"]
mod summary_preamble_test;

#[cfg(test)]
#[path = "../../../test/conversation/compaction/summary/support.rs"]
mod summary_support_test;

#[cfg(test)]
#[path = "../../../test/conversation/compaction/handback.rs"]
mod handback_test;

#[cfg(test)]
#[path = "../../../test/conversation/compaction/file_ops.rs"]
mod file_ops_test;

#[cfg(test)]
#[path = "../../../test/conversation/compaction/estimate.rs"]
mod estimate_test;

#[cfg(test)]
#[path = "../../../test/conversation/compaction/engine.rs"]
mod engine_test;

#[cfg(test)]
#[path = "../../../test/conversation/compaction/serialize/serialize.rs"]
mod serialize_test;

#[cfg(test)]
#[path = "../../../test/conversation/compaction/serialize/fit.rs"]
mod fit_test;

#[cfg(test)]
#[path = "../../../test/conversation/compaction/serialize/truncated.rs"]
mod truncated_test;

#[cfg(test)]
#[path = "../../../test/conversation/compaction/serialize/support.rs"]
mod serialize_support_test;

// endregion: --- Tests
