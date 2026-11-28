use std::time::{Duration, Instant};

use mdns_sd::{Receiver, ResolvedService, ServiceDaemon, ServiceEvent, ServiceInfo};
use tokio::sync::mpsc;

use crate::discovery::static_discovery::StaticPeerDiscovery;
use crate::discovery::{
    DiscoveryService, PeerDiscovery, PeerEvent, mdns_hostname, mdns_name_for_switch,
    mesh_discovery_tag, mesh_service_type,
};
use crate::{AgentCard, Peer};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn test_card(name: &str, port: u16) -> AgentCard {
    AgentCard {
        name: name.to_string(),
        url: format!("http://127.0.0.1:{port}"),
        skills: vec![],
        ..Default::default()
    }
}

/// Convert raw resolved-service fields into a [`Peer`].
///
/// This mirrors the mapping inside [`peer_from_service`] so we can unit-test
/// the conversion logic without constructing an `mdns_sd::ResolvedService`
/// (which has no public constructor).
fn peer_from_fields(name: &str, address: &str, port: u16, hostname: &str) -> Peer {
    Peer {
        name: name.to_string(),
        url: format!("http://{address}:{port}"),
        host: hostname.to_string(),
        port,
        card: None,
        discovered_at: std::time::Instant::now(),
    }
}

/// Synthetic service info used by the ignored mDNS smoke tests.
fn build_test_service_info(agent_name: &str, port: u16, mesh_key: &str) -> Result<ServiceInfo> {
    let props: Vec<(&str, &str)> = vec![("name", agent_name), ("mesh_key", mesh_key)];
    let info = ServiceInfo::new(
        "_nu-agent-a2a._tcp.local.",
        agent_name,
        &format!("{agent_name}.local."),
        "127.0.0.1",
        port,
        props.as_slice(),
    )
    .map_err(|e| format!("{e:?}"))?;
    Ok(info)
}

/// Await a resolved mDNS service whose fullname contains `needle`, within
/// `budget`. Returns `None` when the budget expires or the channel closes.
fn wait_for_resolved(
    receiver: &Receiver<ServiceEvent>,
    needle: &str,
    budget: Duration,
) -> Option<Box<ResolvedService>> {
    let deadline = Instant::now() + budget;
    while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
        match receiver.recv_timeout(remaining) {
            Ok(ServiceEvent::ServiceResolved(resolved))
                if resolved.get_fullname().contains(needle) =>
            {
                return Some(resolved);
            }
            Ok(_) => {}
            Err(_) => return None,
        }
    }
    None
}

// ---------------------------------------------------------------------------
// peer_from_fields tests (pure conversion logic)
// ---------------------------------------------------------------------------

/// Verify the pure field-mapping function produces a correct [`Peer`].
#[test]
fn test_peer_from_fields_populates_correctly() -> Result<()> {
    let peer = peer_from_fields("my-agent", "192.168.1.10", 8080, "my-agent.local.");

    assert_eq!(peer.name, "my-agent");
    assert_eq!(peer.url, "http://192.168.1.10:8080");
    assert_eq!(peer.host, "my-agent.local.");
    assert_eq!(peer.port, 8080);
    assert!(peer.card.is_none());
    Ok(())
}

/// Verify the field-mapping function handles port 0.
#[test]
fn test_peer_from_fields_port_zero() -> Result<()> {
    let peer = peer_from_fields("zero-port", "127.0.0.1", 0, "zero-port.local.");
    assert_eq!(peer.port, 0);
    assert_eq!(peer.url, "http://127.0.0.1:0");
    Ok(())
}

/// Verify that [`peer_url_from_service`] uses the TXT `url` property when
/// present, rather than constructing from the mDNS address list.
///
/// NOTE: Requires a working mDNS responder on the host.
#[ignore]
#[test]
fn test_peer_url_from_txt_property() -> Result<()> {
    let daemon = ServiceDaemon::new().map_err(|e| format!("{e:?}"))?;

    // Register with a url TXT property that differs from the address-based URL.
    let props: Vec<(&str, &str)> = vec![
        ("name", "txt-url-agent"),
        ("mesh_key", "test-mesh"),
        ("url", "http://127.0.0.1:9999"),
    ];
    let info = ServiceInfo::new(
        "_nu-agent-a2a._tcp.local.",
        "txt-url-agent",
        "txt-url-agent.local.",
        "127.0.0.1",
        9999,
        props.as_slice(),
    )
    .map_err(|e| format!("{e:?}"))?;
    daemon.register(info).map_err(|e| format!("{e:?}"))?;

    let receiver = daemon
        .browse("_nu-agent-a2a._tcp.local.")
        .map_err(|e| format!("{e:?}"))?;

    let resolved = wait_for_resolved(&receiver, "txt-url-agent", Duration::from_secs(3))
        .ok_or("Should discover txt-url-agent via mDNS")?;
    let url = crate::discovery::peer_url_from_service(&resolved);
    assert_eq!(
        url, "http://127.0.0.1:9999",
        "peer_url_from_service should use TXT url property"
    );

    let _ = daemon.shutdown();
    Ok(())
}

/// Integration test using raw mdns-sd daemon calls (no wrappers).
///
/// NOTE: Requires a working mDNS responder on the host.
#[ignore]
#[test]
fn test_raw_mdns_sd_register_and_browse() -> Result<()> {
    let daemon = ServiceDaemon::new().map_err(|e| format!("{e:?}"))?;

    let info = build_test_service_info("raw-test-agent", 6666, "test-mesh")?;
    daemon.register(info).map_err(|e| format!("{e:?}"))?;

    let receiver = daemon
        .browse("_nu-agent-a2a._tcp.local.")
        .map_err(|e| format!("{e:?}"))?;

    // Wait up to 3 seconds for our own service.
    let found = wait_for_resolved(&receiver, "raw-test-agent", Duration::from_secs(3)).is_some();
    assert!(found, "Should discover raw-test-agent via mDNS");
    let _ = daemon.shutdown();
    Ok(())
}

// ---------------------------------------------------------------------------
// PeerDiscovery — Noop
// ---------------------------------------------------------------------------

/// Verify that [`PeerDiscovery::Noop`] can be created and all methods
/// are safe no-ops.
#[tokio::test]
async fn test_peer_discovery_noop() -> Result<()> {
    let mut discovery = PeerDiscovery::Noop;
    discovery.start("noop", 0, &AgentCard::default(), "mesh");
    assert!(discovery.take_peer_rx().is_none());
    discovery.shutdown();
    Ok(())
}

// ---------------------------------------------------------------------------
// StaticPeerDiscovery
// ---------------------------------------------------------------------------

/// Verify that [`StaticPeerDiscovery`] with no peers returns a receiver
/// that is immediately empty (no events).
#[test]
fn test_static_discovery_empty_peers() -> Result<()> {
    let mut discovery = StaticPeerDiscovery::new(vec![]);
    let mut rx = discovery.take_peer_rx().ok_or("should have peer_rx")?;
    assert!(
        rx.try_recv().is_err(),
        "no events expected for empty peer list"
    );
    Ok(())
}

/// Verify that [`StaticPeerDiscovery::start`] and [`shutdown`] are safe
/// no-ops.
#[test]
fn test_static_discovery_start_shutdown_noop() -> Result<()> {
    let mut discovery = StaticPeerDiscovery::new(vec![]);
    discovery.start("any", 0, &AgentCard::default(), "mesh");
    discovery.shutdown();
    Ok(())
}

// ---------------------------------------------------------------------------
// mdns_name_for_switch — port-suffix logic
// ---------------------------------------------------------------------------

#[test]
fn test_mdns_name_for_switch_appends_port_suffix_when_old_name_had_it() -> Result<()> {
    // When the old mDNS name ends with `-{port}`, the new name must also
    // carry the suffix.
    let result = mdns_name_for_switch("researcher-12345", "reviewer", 12345);
    assert_eq!(result, "reviewer-12345");
    Ok(())
}

#[test]
fn test_mdns_name_for_switch_does_not_append_port_suffix_when_old_name_lacks_it() -> Result<()> {
    // When the old mDNS name does NOT end with `-{port}`, the new name is
    // used verbatim.
    let result = mdns_name_for_switch("researcher", "reviewer", 12345);
    assert_eq!(result, "reviewer");
    Ok(())
}

#[test]
fn test_mdns_name_for_switch_handles_partial_port_match() -> Result<()> {
    // The suffix must match the full `-{port}` pattern, not just a substring.
    let result = mdns_name_for_switch("researcher-123", "reviewer", 12345);
    assert_eq!(result, "reviewer");
    Ok(())
}

#[test]
fn test_mdns_name_for_switch_handles_same_name_different_port() -> Result<()> {
    // Same name but different port — suffix should not be appended.
    let result = mdns_name_for_switch("agent-8080", "agent", 9090);
    assert_eq!(result, "agent");
    Ok(())
}

// ---------------------------------------------------------------------------
// Mesh-scoped name derivations
// ---------------------------------------------------------------------------

/// WHEN mesh_discovery_tag receives a resolved mesh key, THE mesh_discovery_tag
/// function SHALL return exactly 6 lowercase hex characters.
#[test]
fn test_discovery_service_mesh_discovery_tag_is_six_lowercase_hex() -> Result<()> {
    // -- Exec
    let tag = mesh_discovery_tag("abc1234");

    // -- Check
    assert_eq!(tag.len(), 6, "the tag is 6 hex digits, got: {tag}");
    assert!(
        tag.chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
        "the tag is lowercase hex, got: {tag}"
    );
    Ok(())
}

/// WHEN mesh_discovery_tag sees the same key twice it SHALL answer the same
/// tag, and different keys SHALL answer different tags.
#[test]
fn test_discovery_service_mesh_discovery_tag_is_stable_and_distinct() -> Result<()> {
    // -- Setup & Fixtures: the derived cwd key and two explicit keys.
    let derived = crate::mesh_key::default_mesh_key(std::path::Path::new("/work/repo"));

    // -- Exec & Check: equal inputs, equal tags.
    assert_eq!(
        mesh_discovery_tag(&derived),
        mesh_discovery_tag(&derived),
        "one key derives one tag"
    );

    // -- Exec & Check: different inputs, different tags.
    let first = mesh_discovery_tag("mesh-one");
    let second = mesh_discovery_tag("mesh-two");
    assert_ne!(first, second, "two meshes never share a tag");
    Ok(())
}

/// WHEN mesh_service_type receives a mesh key, THE mesh_service_type function
/// SHALL return a type whose service-name portion fits the 15-byte limit
/// mdns-sd enforces.
#[test]
fn test_discovery_service_mesh_service_type_fits_the_dns_service_name_limit() -> Result<()> {
    // -- Exec
    let ty = mesh_service_type("abc1234");

    // -- Check: the shape mdns-sd accepts, and a name portion under 16 bytes.
    let name = ty
        .strip_prefix('_')
        .and_then(|rest| rest.strip_suffix("._tcp.local."))
        .ok_or("type should read _<name>._tcp.local.")?;
    assert_eq!(
        name,
        format!("nua2a-{}", mesh_discovery_tag("abc1234")),
        "the type carries the mesh tag"
    );
    assert!(
        name.len() <= 15,
        "mdns-sd rejects a service name over 15 bytes, got {name} ({} bytes)",
        name.len()
    );
    Ok(())
}

/// WHEN mdns_hostname receives an agent, a port and a mesh key, THE mdns_hostname
/// function SHALL return `{agent}-{port}-{tag}.local.`: unique per agent, port
/// and mesh, because address claims are network-global.
#[test]
fn test_discovery_service_mdns_hostname_carries_agent_port_and_tag() -> Result<()> {
    // -- Exec
    let host = mdns_hostname("developer", 61057, "abc1234");

    // -- Check
    assert_eq!(
        host,
        format!("developer-61057-{}.local.", mesh_discovery_tag("abc1234"))
    );
    Ok(())
}

/// WHEN an agent name carries case, separators or runs of punctuation, THE
/// mdns_hostname function SHALL fold it to one DNS-safe lowercase run.
#[test]
fn test_discovery_service_mdns_hostname_sanitizes_the_agent_name() -> Result<()> {
    // -- Exec
    let host = mdns_hostname("  Dev_Agent..v2  ", 1234, "abc1234");

    // -- Check: lowercase, punctuation collapsed to one hyphen, ends trimmed.
    assert_eq!(
        host,
        format!("dev-agent-v2-1234-{}.local.", mesh_discovery_tag("abc1234"))
    );
    Ok(())
}

/// WHEN the agent name sanitizes to nothing, THE mdns_hostname function SHALL
/// fall back to `agent` rather than emit an empty label.
#[test]
fn test_discovery_service_mdns_hostname_falls_back_for_an_empty_name() -> Result<()> {
    // -- Exec & Check
    for name in ["", "   ", "!!!"] {
        let host = mdns_hostname(name, 1234, "abc1234");
        assert_eq!(
            host,
            format!("agent-1234-{}.local.", mesh_discovery_tag("abc1234")),
            "{name:?} falls back to the agent label"
        );
    }
    Ok(())
}

/// WHEN an agent name is longer than a DNS label allows, THE mdns_hostname
/// function SHALL cap the label at 63 bytes and still end it with the unique
/// port and mesh suffix.
#[test]
fn test_discovery_service_mdns_hostname_caps_the_label_at_63_bytes() -> Result<()> {
    // -- Setup & Fixtures: a name far longer than a DNS label.
    let long_name = "a".repeat(200);

    // -- Exec
    let host = mdns_hostname(&long_name, 61057, "abc1234");

    // -- Check: the label fits, keeps its unique suffix, and stays DNS-safe.
    let label = host
        .strip_suffix(".local.")
        .ok_or("host is a .local. name")?;
    assert!(
        label.len() <= 63,
        "a DNS label is at most 63 bytes, got {} bytes",
        label.len()
    );
    assert!(
        label.ends_with(&format!("-61057-{}", mesh_discovery_tag("abc1234"))),
        "the cap keeps the port and mesh suffix: {label}"
    );
    assert!(!label.starts_with('-') && !label.ends_with('-'), "{label}");
    assert!(
        label
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
        "the label is DNS-safe, got: {label}"
    );
    Ok(())
}

/// WHEN build_service_info builds a registration, THE build_service_info
/// function SHALL claim the derived hostname and register under the derived
/// mesh service type, leaving the TXT properties unchanged.
#[test]
fn test_discovery_service_build_service_info_derives_type_and_hostname() -> Result<()> {
    // -- Setup & Fixtures
    let port = 61057;
    let mesh_key = "abc1234";
    let card = test_card("developer", port);

    // -- Exec
    let info = crate::discovery::service::build_service_info("developer", port, &card, mesh_key)
        .map_err(|e| format!("{e:?}"))?;

    // -- Check: the derived pair, not the baked-in constants.
    assert_eq!(info.get_type(), mesh_service_type(mesh_key));
    assert_eq!(
        info.get_hostname(),
        mdns_hostname("developer", port, mesh_key)
    );
    assert_eq!(info.get_port(), port);
    assert_ne!(info.get_hostname(), "a2a.local.");
    assert_ne!(info.get_type(), "_nu-agent-a2a._tcp.local.");

    // -- Check: the TXT properties the callers rely on are untouched.
    assert_eq!(
        info.get_property_val_str("mesh_key"),
        Some(mesh_key),
        "the mesh key still scopes the record"
    );
    assert_eq!(
        info.get_property_val_str("url"),
        Some(format!("http://127.0.0.1:{port}").as_str()),
        "the URL property still carries the connection address"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// PeerDiscovery — fullname and rename dispatch
// ---------------------------------------------------------------------------

#[test]
fn test_peer_discovery_fullname_noop() -> Result<()> {
    let discovery = PeerDiscovery::Noop;
    assert!(discovery.fullname().is_none());
    Ok(())
}

#[test]
fn test_peer_discovery_fullname_static() -> Result<()> {
    let discovery = PeerDiscovery::Static(StaticPeerDiscovery::new(vec![]));
    assert!(discovery.fullname().is_none());
    Ok(())
}

#[test]
fn test_peer_discovery_rename_noop_does_not_panic() -> Result<()> {
    let mut discovery = PeerDiscovery::Noop;
    discovery.rename(
        "old._nu-agent-a2a._tcp.local.",
        "new-name",
        12345,
        &test_card("new-name", 12345),
        "test-mesh",
    );
    // Should not panic — no-op is fine.
    Ok(())
}

#[test]
fn test_peer_discovery_rename_static_does_not_panic() -> Result<()> {
    let mut discovery = PeerDiscovery::Static(StaticPeerDiscovery::new(vec![]));
    discovery.rename(
        "old._nu-agent-a2a._tcp.local.",
        "new-name",
        12345,
        &test_card("new-name", 12345),
        "test-mesh",
    );
    // Should not panic — no-op is fine.
    Ok(())
}

// ---------------------------------------------------------------------------
// DiscoveryService — struct construction (noop smoke test)
// ---------------------------------------------------------------------------

#[test]
fn discovery_service_noop_does_not_crash() -> Result<()> {
    let service = DiscoveryService { _daemon: None };
    drop(service);
    Ok(())
}

// ---------------------------------------------------------------------------
// PeerEvent dispatch tests
// ---------------------------------------------------------------------------

/// Verify that sending a [`PeerEvent::PeerDiscovered`] through the channel
/// preserves event order.
#[tokio::test]
async fn test_peer_event_roundtrip_discovered() -> Result<()> {
    let (tx, mut rx) = mpsc::channel::<PeerEvent>(16);

    let peer = Box::new(peer_from_fields("alpha", "10.0.0.1", 9001, "alpha.local."));
    tx.send(PeerEvent::PeerDiscovered(peer))
        .await
        .map_err(|e| format!("{e:?}"))?;
    drop(tx);

    let event = rx
        .recv()
        .await
        .ok_or("should receive PeerEvent after send")?;
    match event {
        PeerEvent::PeerDiscovered(p) => {
            assert_eq!(p.name, "alpha");
            assert_eq!(p.port, 9001);
        }
        other => panic!("Expected PeerDiscovered, got: {other:?}"),
    }
    Ok(())
}

/// Verify that sending multiple discovered events in sequence works.
#[tokio::test]
async fn test_peer_event_roundtrip_multiple() -> Result<()> {
    let (tx, mut rx) = mpsc::channel::<PeerEvent>(16);

    let alpha = Box::new(peer_from_fields("alpha", "10.0.0.1", 9001, "alpha.local."));
    let beta = Box::new(peer_from_fields("beta", "10.0.0.2", 9002, "beta.local."));
    tx.send(PeerEvent::PeerDiscovered(alpha))
        .await
        .map_err(|e| format!("{e:?}"))?;
    tx.send(PeerEvent::PeerDiscovered(beta))
        .await
        .map_err(|e| format!("{e:?}"))?;
    drop(tx);

    let mut names = Vec::new();
    while let Some(event) = rx.recv().await {
        if let PeerEvent::PeerDiscovered(p) = event {
            names.push(p.name);
        }
    }

    assert!(names.iter().any(|n| n == "alpha"));
    assert!(names.iter().any(|n| n == "beta"));
    Ok(())
}

/// Verify that sending a [`PeerEvent::PeerLost`] is received correctly.
#[tokio::test]
async fn test_peer_event_roundtrip_lost() -> Result<()> {
    let (tx, mut rx) = mpsc::channel::<PeerEvent>(16);

    let peer = Box::new(peer_from_fields(
        "removable",
        "10.0.0.1",
        9001,
        "removable.local.",
    ));
    tx.send(PeerEvent::PeerDiscovered(peer))
        .await
        .map_err(|e| format!("{e:?}"))?;
    tx.send(PeerEvent::PeerLost("removable".to_string()))
        .await
        .map_err(|e| format!("{e:?}"))?;
    drop(tx);

    let mut discovered = false;
    let mut lost = false;

    while let Some(event) = rx.recv().await {
        match event {
            PeerEvent::PeerDiscovered(p) => {
                if p.name == "removable" {
                    discovered = true;
                }
            }
            PeerEvent::PeerLost(name) => {
                if name == "removable" {
                    lost = true;
                }
            }
        }
    }

    assert!(discovered, "Should have received PeerDiscovered");
    assert!(lost, "Should have received PeerLost");
    Ok(())
}

// ---------------------------------------------------------------------------
// StaticPeerDiscovery — configured peers
// ---------------------------------------------------------------------------

/// Verify that [`StaticPeerDiscovery`] emits all configured peers through
/// the channel on first call to [`take_peer_rx`].
#[tokio::test]
async fn test_static_discovery_emits_configured_peers() -> Result<()> {
    let peers = vec![
        Peer {
            name: "alpha".into(),
            url: "http://10.0.0.1:9001".into(),
            host: "alpha.local.".into(),
            port: 9001,
            ..Default::default()
        },
        Peer {
            name: "beta".into(),
            url: "http://10.0.0.2:9002".into(),
            host: "beta.local.".into(),
            port: 9002,
            ..Default::default()
        },
    ];

    let mut discovery = StaticPeerDiscovery::new(peers);
    let mut rx = discovery.take_peer_rx().ok_or("should have peer_rx")?;

    // Collect all events non-blockingly.
    let mut names: Vec<String> = Vec::new();
    while let Ok(event) = rx.try_recv() {
        if let PeerEvent::PeerDiscovered(peer) = event {
            names.push(peer.name.clone());
        }
    }

    assert_eq!(names.len(), 2, "should emit two peers");
    assert!(names.contains(&"alpha".to_string()));
    assert!(names.contains(&"beta".to_string()));

    // Second call returns None.
    assert!(
        discovery.take_peer_rx().is_none(),
        "second take should be None"
    );
    Ok(())
}
