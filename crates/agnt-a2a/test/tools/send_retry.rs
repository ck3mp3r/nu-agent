//! The send tool's failure-triggered peer refresh and its one retry.
//!
//! The retry decision is driven by a stub transport and a stub refresher: no
//! socket is opened, and the cache update the refresh causes is asserted
//! against the real [`PeerCache`].

use std::future::Future;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use super::{SendTransport, send_with_refresh};
use crate::tools::refresh::PeerRefresher;
use crate::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

const TARGET: &str = "build-dev";
const CACHED_URL: &str = "http://127.0.0.1:62643";
const FRESH_URL: &str = "http://127.0.0.1:62651";

/// WHEN the cached URL refuses the connection, THE send tool SHALL refresh the
/// peer entry and retry once against the refreshed URL.
#[tokio::test]
async fn test_tools_send_retry_connection_refused_refreshes_and_retries() -> Result<()> {
    // -- Setup & Fixtures
    let cache = Arc::new(PeerCache::default());
    cache.add_or_update(peer(TARGET, CACHED_URL));
    let transport = StubTransport::refusing(&[CACHED_URL]);
    let refresher = StubRefresher::answering(Some(peer(TARGET, FRESH_URL)));

    // -- Exec
    let sent = send(&transport, &refresher, &cache).await?;

    // -- Check
    assert_eq!(
        sent.url, FRESH_URL,
        "the retry must go to the refreshed URL"
    );
    assert_eq!(
        transport.urls(),
        vec![CACHED_URL.to_string(), FRESH_URL.to_string()],
        "one attempt at the cached URL, then exactly one at the refreshed URL"
    );
    assert_eq!(refresher.calls(), 1, "the refresh must run exactly once");
    assert_eq!(
        cache.get(TARGET).map(|peer| peer.url),
        Some(FRESH_URL.to_string()),
        "the refreshed URL must replace the stale entry in the cache"
    );
    Ok(())
}

/// WHEN the cached URL times out, THE send tool SHALL treat it as a stale peer
/// and refresh it exactly as a refused connection does.
#[tokio::test]
async fn test_tools_send_retry_timeout_also_refreshes() -> Result<()> {
    // -- Setup & Fixtures
    let cache = Arc::new(PeerCache::default());
    cache.add_or_update(peer(TARGET, CACHED_URL));
    let transport = StubTransport::timing_out(&[CACHED_URL]);
    let refresher = StubRefresher::answering(Some(peer(TARGET, FRESH_URL)));

    // -- Exec
    let sent = send(&transport, &refresher, &cache).await?;

    // -- Check
    assert_eq!(sent.url, FRESH_URL, "a timeout must refresh and retry too");
    assert_eq!(refresher.calls(), 1, "the refresh must run exactly once");
    Ok(())
}

/// WHEN the first attempt succeeds, THE send tool SHALL return without any
/// discovery round-trip and SHALL leave the cached entry unchanged.
#[tokio::test]
async fn test_tools_send_retry_first_attempt_success_never_refreshes() -> Result<()> {
    // -- Setup & Fixtures
    let cache = Arc::new(PeerCache::default());
    cache.add_or_update(peer(TARGET, CACHED_URL));
    let transport = StubTransport::refusing(&[]);
    let refresher = StubRefresher::answering(Some(peer(TARGET, FRESH_URL)));

    // -- Exec
    let sent = send(&transport, &refresher, &cache).await?;

    // -- Check
    assert_eq!(sent.url, CACHED_URL, "the first attempt must stand alone");
    assert_eq!(refresher.calls(), 0, "no refresh on a successful send");
    assert_eq!(
        transport.urls(),
        vec![CACHED_URL.to_string()],
        "exactly one attempt, at the cached URL"
    );
    assert_eq!(
        cache.get(TARGET).map(|peer| peer.url),
        Some(CACHED_URL.to_string()),
        "a live entry must keep its URL"
    );
    Ok(())
}

/// WHEN the refresh yields no peer, THE send tool SHALL return an error that
/// names the target agent and states the refresh outcome.
#[tokio::test]
async fn test_tools_send_retry_refresh_without_peer_names_target_and_outcome() -> Result<()> {
    // -- Setup & Fixtures
    let cache = Arc::new(PeerCache::default());
    cache.add_or_update(peer(TARGET, CACHED_URL));
    let transport = StubTransport::refusing(&[CACHED_URL]);
    let refresher = StubRefresher::answering(None);

    // -- Exec
    let error = match send(&transport, &refresher, &cache).await {
        Ok(_) => return Err("a refresh without a peer must not send".into()),
        Err(error) => error,
    };

    // -- Check
    assert!(
        error.contains(TARGET),
        "the refusal must name the target; got: {error}"
    );
    assert!(
        error.contains("refresh found no entry"),
        "the refusal must state the refresh outcome; got: {error}"
    );
    assert_eq!(
        transport.urls(),
        vec![CACHED_URL.to_string()],
        "no retry without a refreshed peer"
    );
    Ok(())
}

/// WHEN the retried send also fails, THE send tool SHALL return that failure
/// to the caller.
#[tokio::test]
async fn test_tools_send_retry_second_failure_is_returned() -> Result<()> {
    // -- Setup & Fixtures
    let cache = Arc::new(PeerCache::default());
    cache.add_or_update(peer(TARGET, CACHED_URL));
    let transport = StubTransport::timing_out(&[CACHED_URL, FRESH_URL]);
    let refresher = StubRefresher::answering(Some(peer(TARGET, FRESH_URL)));

    // -- Exec
    let error = match send(&transport, &refresher, &cache).await {
        Ok(_) => return Err("the retried send must fail".into()),
        Err(error) => error,
    };

    // -- Check
    assert!(
        error.contains(FRESH_URL),
        "the retry's own failure must reach the caller; got: {error}"
    );
    assert_eq!(
        transport.urls(),
        vec![CACHED_URL.to_string(), FRESH_URL.to_string()],
        "one refresh, one retry, then stop"
    );
    Ok(())
}

/// WHEN the failure is not a transport failure, THE send tool SHALL return it
/// without a discovery round-trip.
#[tokio::test]
async fn test_tools_send_retry_non_transport_error_is_not_retried() -> Result<()> {
    // -- Setup & Fixtures
    let cache = Arc::new(PeerCache::default());
    cache.add_or_update(peer(TARGET, CACHED_URL));
    let transport = StubTransport::rejecting(&[CACHED_URL]);
    let refresher = StubRefresher::answering(Some(peer(TARGET, FRESH_URL)));

    // -- Exec
    let error = match send(&transport, &refresher, &cache).await {
        Ok(_) => return Err("a rejected request must not send".into()),
        Err(error) => error,
    };

    // -- Check
    assert!(
        error.contains("JSON-RPC error"),
        "the server's refusal must reach the caller; got: {error}"
    );
    assert_eq!(
        refresher.calls(),
        0,
        "a live peer that refuses the request is not a stale URL"
    );
    Ok(())
}

// region:    --- Test Support

/// One send through the retry decision, with the cached URL as the first
/// attempt.
async fn send(
    transport: &StubTransport,
    refresher: &StubRefresher,
    cache: &PeerCache,
) -> core::result::Result<super::SentTask, String> {
    send_with_refresh(
        TARGET,
        CACHED_URL,
        transport,
        Some(refresher),
        cache,
        message(),
        None,
    )
    .await
}

/// The message every attempt carries.
fn message() -> Message {
    Message {
        role: Role::User,
        parts: vec![Part::Text {
            text: "delegate this".into(),
        }],
        message_id: "msg-1".into(),
        extensions: None,
        metadata: None,
    }
}

/// A cached peer named `name`, served at `url`.
fn peer(name: &str, url: &str) -> Peer {
    Peer {
        name: name.into(),
        url: url.into(),
        host: "127.0.0.1".into(),
        port: 0,
        card: None,
        discovered_at: Instant::now(),
    }
}

/// A transport that fails named URLs and records every URL it is asked for.
struct StubTransport {
    refused: Vec<&'static str>,
    timed_out: Vec<&'static str>,
    rejected: Vec<&'static str>,
    urls: Mutex<Vec<String>>,
}

impl StubTransport {
    /// Fails every URL in `refused` with a refused connection.
    fn refusing(refused: &[&'static str]) -> Self {
        Self {
            refused: refused.to_vec(),
            timed_out: vec![],
            rejected: vec![],
            urls: Mutex::new(vec![]),
        }
    }

    /// Fails every URL in `timed_out` with a timeout.
    fn timing_out(timed_out: &[&'static str]) -> Self {
        Self {
            refused: vec![],
            timed_out: timed_out.to_vec(),
            rejected: vec![],
            urls: Mutex::new(vec![]),
        }
    }

    /// Answers every URL in `rejected` with the server's own refusal.
    fn rejecting(rejected: &[&'static str]) -> Self {
        Self {
            refused: vec![],
            timed_out: vec![],
            rejected: rejected.to_vec(),
            urls: Mutex::new(vec![]),
        }
    }

    /// Every URL the retry decision asked for, in order.
    fn urls(&self) -> Vec<String> {
        self.urls.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl SendTransport for StubTransport {
    fn deliver(
        &self,
        url: &str,
        _message: Message,
        _context_id: Option<String>,
    ) -> impl Future<Output = core::result::Result<Task, A2aError>> + Send {
        self.urls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(url.to_string());

        let failure = if self.refused.contains(&url) {
            Some(A2aError::ConnectionRefused(format!("{url} refused")))
        } else if self.timed_out.contains(&url) {
            Some(A2aError::Timeout(format!("{url} timed out")))
        } else if self.rejected.contains(&url) {
            Some(A2aError::JsonRpcError {
                code: -32600,
                message: "busy".into(),
                data: None,
            })
        } else {
            None
        };

        async move {
            match failure {
                Some(error) => Err(error),
                None => Ok(sent_task("task-1")),
            }
        }
    }
}

/// A refresher that answers a fixed peer and counts its calls.
struct StubRefresher {
    answer: Option<Peer>,
    calls: AtomicUsize,
}

impl StubRefresher {
    /// Answers `answer` for every refresh.
    fn answering(answer: Option<Peer>) -> Self {
        Self {
            answer,
            calls: AtomicUsize::new(0),
        }
    }

    /// Every refresh asked of the stub.
    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl PeerRefresher for StubRefresher {
    async fn refresh(&self, _instance_name: &str) -> Option<Peer> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.answer.clone()
    }
}

/// A task named `id`, accepted by the peer.
fn sent_task(id: &str) -> Task {
    Task {
        id: id.to_string(),
        context_id: Some("ctx-1".into()),
        parent_task_id: None,
        status: TaskStatus {
            state: TaskState::Submitted,
            timestamp: chrono::Utc::now(),
            message: None,
        },
        history: None,
        artifacts: vec![],
        created_at: None,
        metadata: None,
    }
}

// endregion: --- Test Support
