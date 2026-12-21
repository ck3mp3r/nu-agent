use std::collections::HashMap;
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::Instant;

use crate::AgentCard;
use crate::constants::REDISCOVER_INTERVAL;

/// A remote peer discovered via A2A mDNS.
#[derive(Clone)]
pub struct Peer {
    pub name: String,
    pub url: String,
    pub host: String,
    pub port: u16,
    pub card: Option<AgentCard>,
    pub discovered_at: Instant,
}

impl Default for Peer {
    fn default() -> Self {
        Self {
            name: String::new(),
            url: String::new(),
            host: String::new(),
            port: 0,
            card: None,
            discovered_at: Instant::now(),
        }
    }
}

impl Peer {
    /// This peer carrying `card`, freshly discovered at the instant it lands.
    pub(crate) fn with_card(mut self, card: AgentCard) -> Self {
        self.card = Some(card);
        self.discovered_at = Instant::now();
        self
    }

    /// Whether this peer brings `cache` something it does not hold.
    ///
    /// The cache is keyed by the mDNS instance name, so the same name is the
    /// same entry: a discovery changes it only when its URL or its card's name
    /// moved.
    pub(crate) fn is_new_in(&self, cache: &PeerCache) -> bool {
        let Some(cached) = cache.get(&self.name) else {
            return true;
        };
        cached.url != self.url
            || cached.card.as_ref().map(|card| &card.name)
                != self.card.as_ref().map(|card| &card.name)
    }
}

impl std::fmt::Debug for Peer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Peer")
            .field("name", &self.name)
            .field("url", &self.url)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("card", &self.card.as_ref().map(|c| &c.name))
            .field(
                "discovered_at_secs_ago",
                &self.discovered_at.elapsed().as_secs(),
            )
            .finish()
    }
}

/// A thread-safe cache of discovered peers, keyed by peer name.
pub struct PeerCache {
    peers: RwLock<HashMap<String, Peer>>,
    /// When each evicted peer url was last refused entry, so a rediscover
    /// cannot resurrect a peer that is provably gone.
    tombstones: RwLock<HashMap<String, tokio::time::Instant>>,
}

impl Clone for PeerCache {
    fn clone(&self) -> Self {
        let peers = self.read();
        let tombstones = self.read_tombstones();
        Self {
            peers: RwLock::new(peers.clone()),
            tombstones: RwLock::new(tombstones.clone()),
        }
    }
}

impl Default for PeerCache {
    fn default() -> Self {
        Self {
            peers: RwLock::new(HashMap::new()),
            tombstones: RwLock::new(HashMap::new()),
        }
    }
}

impl PeerCache {
    /// Add `peer`, replacing any entry the cache holds for the same url.
    ///
    /// mDNS renames a colliding instance to `bob (99)` while the peer keeps
    /// serving the same port, so one live agent can arrive under several
    /// names: the url is what identifies a peer, the name only keys its row.
    pub fn add_or_update(&self, peer: Peer) {
        let mut peers = self.write();
        peers.retain(|_, cached| cached.url != peer.url);
        peers.insert(peer.name.clone(), peer);
    }

    pub fn remove(&self, name: &str) {
        let mut peers = self.write();
        peers.remove(name);
    }

    pub fn get(&self, name: &str) -> Option<Peer> {
        let peers = self.read();
        peers.get(name).cloned()
    }

    pub(crate) fn list(&self) -> Vec<Peer> {
        let peers = self.read();
        peers.values().cloned().collect()
    }

    pub fn card(&self, name: &str) -> Option<AgentCard> {
        let peers = self.read();
        peers.get(name).and_then(|p| p.card.clone())
    }

    /// Keep `url` out of the cache for [`REDISCOVER_INTERVAL`] after now.
    ///
    /// Only eviction writes a tombstone: a suppressed rediscovery leaves the
    /// horizon where the eviction set it, so the url lapses into the cache
    /// again after one interval.
    pub(crate) fn tombstone(&self, url: &str) {
        let mut tombstones = self.write_tombstones();
        tombstones.insert(url.to_string(), tokio::time::Instant::now());
    }

    /// Whether `url` was tombstoned less than [`REDISCOVER_INTERVAL`] ago.
    pub(crate) fn is_tombstoned(&self, url: &str) -> bool {
        let tombstones = self.read_tombstones();
        tombstones
            .get(url)
            .is_some_and(|at| at.elapsed() < REDISCOVER_INTERVAL)
    }

    /// The peer map, recovered if a writer panicked mid-update.
    fn read(&self) -> RwLockReadGuard<'_, HashMap<String, Peer>> {
        self.peers.read().unwrap_or_else(|e| e.into_inner())
    }

    /// The peer map, recovered if a reader panicked mid-read.
    fn write(&self) -> RwLockWriteGuard<'_, HashMap<String, Peer>> {
        self.peers.write().unwrap_or_else(|e| e.into_inner())
    }

    /// The tombstone map, recovered if a writer panicked mid-update.
    fn read_tombstones(&self) -> RwLockReadGuard<'_, HashMap<String, tokio::time::Instant>> {
        self.tombstones.read().unwrap_or_else(|e| e.into_inner())
    }

    /// The tombstone map, recovered if a reader panicked mid-read.
    fn write_tombstones(&self) -> RwLockWriteGuard<'_, HashMap<String, tokio::time::Instant>> {
        self.tombstones.write().unwrap_or_else(|e| e.into_inner())
    }
}
