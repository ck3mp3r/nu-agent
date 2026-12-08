//! The peer refresh a failed send asks discovery for.
//!
//! A team member that respawns registers its mDNS instance name again on a new
//! ephemeral port, so the leader's cache keeps the dead URL until a sweep or a
//! rediscover lands. A send that meets the dead URL asks for one refresh instead
//! of waiting for those timers.

use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::agent::builder::{apply_peer_event, forward_peer_events};
use crate::discovery::{PeerDiscovery, PeerEvent};
use crate::peer::{Peer, PeerCache};

/// How long one refresh waits for discovery to re-announce the target.
///
/// The mDNS querier answers a fresh browse well inside this bound; a peer that
/// does not answer is treated as gone, and the send fails with the refresh
/// outcome named.
pub(crate) const PEER_REFRESH_TIMEOUT: Duration = Duration::from_secs(10);

/// The refresh a failed send asks for: one mDNS instance name in, the peer
/// discovery re-announces for it (or nothing) out.
///
/// Injected through [`A2aToolContext`](crate::tools::A2aToolContext) so the send
/// tool's retry decision runs without discovery and without a socket.
pub(crate) trait PeerRefresher {
    /// Re-resolve `instance_name` through discovery, or answer `None` when
    /// discovery hears nothing for it.
    fn refresh(&self, instance_name: &str) -> impl Future<Output = Option<Peer>> + Send;
}

/// [`PeerRefresher`] over the agent's discovery backend.
///
/// One refresh starts a fresh browse (`rediscover`) and listens to it for
/// [`PEER_REFRESH_TIMEOUT`]. Every event consumed while waiting lands in the
/// cache through [`apply_peer_event`], so the refresh drops no discovery; the
/// rest of the new browse keeps feeding the cache exactly as the periodic
/// rediscover does.
pub(crate) struct DiscoveryPeerRefresher {
    discovery: Arc<Mutex<PeerDiscovery>>,
    cache: Arc<PeerCache>,
    own_url: String,
}

impl DiscoveryPeerRefresher {
    pub(crate) fn new(
        discovery: Arc<Mutex<PeerDiscovery>>,
        cache: Arc<PeerCache>,
        own_url: String,
    ) -> Self {
        Self {
            discovery,
            cache,
            own_url,
        }
    }
}

impl PeerRefresher for DiscoveryPeerRefresher {
    async fn refresh(&self, instance_name: &str) -> Option<Peer> {
        // Lock, start the fresh browse, drop the guard: no await while held.
        let mut rx = {
            let mut discovery = lock_discovery(&self.discovery);
            discovery.rediscover()
        }?;

        let deadline = tokio::time::Instant::now() + PEER_REFRESH_TIMEOUT;
        let mut refreshed = None;
        loop {
            match tokio::time::timeout_at(deadline, rx.recv()).await {
                Ok(Some(event)) => {
                    apply_peer_event(&self.cache, &self.own_url, &event);
                    if let PeerEvent::PeerDiscovered(peer) = &event
                        && peer.name == instance_name
                    {
                        log::info!("peer refresh resolved '{instance_name}' at {}", peer.url);
                        refreshed = Some(peer.as_ref().clone());
                        break;
                    }
                }
                Ok(None) => break,
                Err(_elapsed) => {
                    log::warn!(
                        "peer refresh for '{instance_name}' heard nothing within {}s",
                        PEER_REFRESH_TIMEOUT.as_secs()
                    );
                    break;
                }
            }
        }

        // The fresh browse outlives this refresh: its remaining events go to
        // the same forwarder the periodic rediscover uses.
        tokio::spawn(forward_peer_events(
            rx,
            self.cache.clone(),
            self.own_url.clone(),
        ));

        refreshed
    }
}

/// The discovery backend, recovered if a caller panicked mid-restart.
fn lock_discovery(discovery: &Arc<Mutex<PeerDiscovery>>) -> MutexGuard<'_, PeerDiscovery> {
    discovery.lock().unwrap_or_else(|e| e.into_inner())
}
