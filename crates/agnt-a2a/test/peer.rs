use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------------------
// PeerCache — unit tests
// ---------------------------------------------------------------------------

#[test]
fn test_add_and_list() {
    let cache = PeerCache::default();
    cache.add_or_update(Peer {
        name: "a".into(),
        url: "http://127.0.0.1:1".into(),
        host: "127.0.0.1".into(),
        port: 1,
        card: None,
        discovered_at: std::time::Instant::now(),
    });
    cache.add_or_update(Peer {
        name: "b".into(),
        url: "http://127.0.0.1:2".into(),
        host: "127.0.0.1".into(),
        port: 2,
        card: None,
        discovered_at: std::time::Instant::now(),
    });
    cache.add_or_update(Peer {
        name: "c".into(),
        url: "http://127.0.0.1:3".into(),
        host: "127.0.0.1".into(),
        port: 3,
        card: None,
        discovered_at: std::time::Instant::now(),
    });
    assert_eq!(cache.list().len(), 3);
}

#[test]
fn test_add_and_get() -> Result<()> {
    let cache = PeerCache::default();
    cache.add_or_update(Peer {
        name: "alice".into(),
        url: "http://127.0.0.1:8080".into(),
        host: "127.0.0.1".into(),
        port: 8080,
        card: None,
        discovered_at: std::time::Instant::now(),
    });
    let peer = cache.get("alice").ok_or("should find alice peer")?;
    assert_eq!(peer.name, "alice");
    assert_eq!(peer.url, "http://127.0.0.1:8080");
    Ok(())
}

#[test]
fn test_add_and_get_card() -> Result<()> {
    let cache = PeerCache::default();
    let card = AgentCard {
        name: "alice".into(),
        ..Default::default()
    };
    cache.add_or_update(Peer {
        name: "alice".into(),
        url: "http://127.0.0.1:8080".into(),
        host: "127.0.0.1".into(),
        port: 8080,
        card: Some(card.clone()),
        discovered_at: std::time::Instant::now(),
    });
    let card = cache.card("alice").ok_or("should find alice card")?;
    assert_eq!(card.name, "alice");
    Ok(())
}

#[test]
fn test_add_then_remove() {
    let cache = PeerCache::default();
    cache.add_or_update(Peer {
        name: "alice".into(),
        ..Default::default()
    });
    cache.remove("alice");
    assert!(cache.get("alice").is_none());
    assert!(cache.list().is_empty());
}

#[test]
fn test_add_update() -> Result<()> {
    let cache = PeerCache::default();
    cache.add_or_update(Peer {
        name: "alice".into(),
        url: "http://127.0.0.1:8080".into(),
        host: "127.0.0.1".into(),
        port: 8080,
        card: None,
        discovered_at: std::time::Instant::now(),
    });
    cache.add_or_update(Peer {
        name: "alice".into(),
        url: "http://127.0.0.1:9090".into(),
        host: "127.0.0.1".into(),
        port: 9090,
        card: None,
        discovered_at: std::time::Instant::now(),
    });
    let peer = cache.get("alice").ok_or("should find alice peer")?;
    assert_eq!(peer.port, 9090);
    Ok(())
}

#[test]
fn test_get_nonexistent() {
    let cache = PeerCache::default();
    assert!(cache.get("nobody").is_none());
}

#[test]
fn test_card_nonexistent() {
    let cache = PeerCache::default();
    assert!(cache.card("nobody").is_none());
}

#[test]
fn test_concurrent_access() -> Result<()> {
    use std::sync::Arc;
    let cache = Arc::new(PeerCache::default());
    let mut handles = vec![];
    for i in 0..10u16 {
        let c = cache.clone();
        handles.push(std::thread::spawn(move || {
            c.add_or_update(Peer {
                name: format!("agent-{i}"),
                url: format!("http://127.0.0.1:{}", 60000 + i),
                host: "127.0.0.1".into(),
                port: 60000 + i,
                ..Default::default()
            });
            c.get(&format!("agent-{i}"));
        }));
    }
    for h in handles {
        h.join().map_err(|_| "worker thread panicked")?;
    }
    assert_eq!(cache.list().len(), 10);
    Ok(())
}

#[test]
fn peer_cache_updates_on_name_change() {
    let cache = PeerCache::default();
    cache.add_or_update(Peer {
        name: "researcher-12345".into(),
        url: "http://127.0.0.1:9999".into(),
        host: "127.0.0.1".into(),
        port: 9999,
        card: None,
        discovered_at: std::time::Instant::now(),
    });
    assert!(cache.get("researcher-12345").is_some());

    // Simulate agent switch: remove old name, add new name
    cache.remove("researcher-12345");
    cache.add_or_update(Peer {
        name: "reviewer".into(),
        url: "http://127.0.0.1:9999".into(),
        host: "127.0.0.1".into(),
        port: 9999,
        card: None,
        discovered_at: std::time::Instant::now(),
    });

    let peers = cache.list();
    let names: Vec<&str> = peers.iter().map(|p| p.name.as_str()).collect();
    assert!(
        names.contains(&"reviewer"),
        "list should contain the new name 'reviewer', got: {names:?}"
    );
    assert!(
        !names.contains(&"researcher-12345"),
        "list should NOT contain the old name 'researcher-12345', got: {names:?}"
    );
}

// ---------------------------------------------------------------------------
// PeerCache — url dedupe and tombstones
// ---------------------------------------------------------------------------

fn peer_at(name: &str, port: u16) -> Peer {
    Peer {
        name: name.into(),
        url: format!("http://127.0.0.1:{port}"),
        host: "127.0.0.1".into(),
        port,
        card: None,
        discovered_at: std::time::Instant::now(),
    }
}

/// WHEN a discovery carries a url the cache already holds under another name,
/// THEN the cache SHALL keep exactly one entry for that url.
#[test]
fn test_peer_cache_add_or_update_dedupes_by_url() -> Result<()> {
    // -- Setup & Fixtures
    let cache = PeerCache::default();

    // -- Exec
    cache.add_or_update(peer_at("bob", 52000));
    cache.add_or_update(peer_at("bob (99)", 52000));

    // -- Check
    assert_eq!(cache.list().len(), 1, "one entry per peer url");
    assert!(
        cache.get("bob").is_none(),
        "the renamed instance replaces the entry it duplicates"
    );
    let kept = cache
        .get("bob (99)")
        .ok_or("the latest instance name should be cached")?;
    assert_eq!(kept.url, "http://127.0.0.1:52000");
    Ok(())
}

/// WHEN a discovery carries a new url, THEN the cache SHALL keep the entries of
/// the other urls untouched.
#[test]
fn test_peer_cache_add_or_update_keeps_distinct_urls() -> Result<()> {
    // -- Setup & Fixtures
    let cache = PeerCache::default();

    // -- Exec
    cache.add_or_update(peer_at("bob", 52000));
    cache.add_or_update(peer_at("carol", 52001));

    // -- Check
    assert_eq!(cache.list().len(), 2, "distinct urls are distinct peers");
    assert_eq!(
        cache.get("bob").map(|peer| peer.url),
        Some("http://127.0.0.1:52000".to_string())
    );
    assert_eq!(
        cache.get("carol").map(|peer| peer.url),
        Some("http://127.0.0.1:52001".to_string())
    );
    Ok(())
}

/// WHILE a tombstone is younger than the rediscover interval, THEN the url SHALL
/// read as tombstoned; once the interval lapses it SHALL read as clear.
#[tokio::test(start_paused = true)]
async fn test_peer_cache_tombstone_lapses_at_rediscover_interval() -> Result<()> {
    // -- Setup & Fixtures
    let cache = PeerCache::default();
    let url = "http://127.0.0.1:52000";
    cache.tombstone(url);

    // -- Exec & Check
    assert!(cache.is_tombstoned(url), "a fresh tombstone blocks its url");
    assert!(
        !cache.is_tombstoned("http://127.0.0.1:52001"),
        "an untombstoned url is never blocked"
    );
    tokio::time::advance(crate::constants::REDISCOVER_INTERVAL).await;
    assert!(
        !cache.is_tombstoned(url),
        "the tombstone lapses once the rediscover interval passes"
    );
    Ok(())
}
