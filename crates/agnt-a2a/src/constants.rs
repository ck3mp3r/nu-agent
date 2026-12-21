//! Crate-wide timing constants shared by the peer store and the builder.

use std::time::Duration;

/// Interval between mDNS re-queries that repopulate the peer cache, and the
/// horizon a tombstoned url stays out of it.
pub(crate) const REDISCOVER_INTERVAL: Duration = Duration::from_secs(300);
