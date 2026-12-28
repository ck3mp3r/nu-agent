//! The startup banners a session opens with.

// region:    --- Types

/// The startup banners a session opens with, embedded at compile time.
///
/// The pool is content data — the text a [`BannerEntry`](super::BannerEntry)
/// carries — so it lives beside the entry, and every surface that opens a session
/// paints the same set in its own vocabulary.
pub const STARTUP_LOGOS: &[&str] = &[include_str!("../logos/00.txt")];

// endregion: --- Types
