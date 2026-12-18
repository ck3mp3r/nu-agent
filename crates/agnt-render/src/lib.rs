//! Backend-neutral render layer: the pure planner and the backend seam.

// region:    --- Modules

pub mod backend;
pub mod catalog;
pub mod footer;
pub mod gallery;
pub mod layout;
pub mod plain;
pub mod planner;
pub mod theme;
pub mod tool_view;
pub mod transcript;

pub use backend::{RowRect, TranscriptBackend};
pub use catalog::{LaneKind, LaneLine, RowHead};
pub use gallery::{Gallery, GallerySample, GallerySnapshot};
pub use plain::PlainBackend;
pub use planner::{EntryFamily, FramePlan, LayoutPlanner, PlannedItem};
pub use theme::{Color, Markdown, Palette, Theme, ThemeName};

// endregion: --- Modules

// region:    --- Tests

#[cfg(test)]
#[path = "../test/support.rs"]
pub(crate) mod test_support;

// endregion: --- Tests
