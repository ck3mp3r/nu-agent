use mdns_sd::{ServiceDaemon, ServiceInfo};

use crate::{A2aError, AgentCard, peer::Peer};

/// Build a ServiceInfo for mDNS registration without registering it.
///
/// Extracted from [`DiscoveryService::register`] so that callers (e.g.
/// [`MdnsPeerDiscovery::rename`](crate::discovery::mdns_discovery::MdnsPeerDiscovery::rename))
/// can build a new `ServiceInfo` without going through the full register flow.
pub(crate) fn build_service_info(
    agent_name: &str,
    port: u16,
    card: &AgentCard,
    mesh_key: &str,
) -> Result<ServiceInfo, A2aError> {
    let properties = build_txt_properties(agent_name, port, card, mesh_key);

    // Convert Vec<(String, String)> to a slice of (&str, &str) refs.
    let prop_refs: Vec<(&str, &str)> = properties
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();

    // The hostname is mandatory for the mDNS SRV record (RFC 6763)
    // but is never resolved — enable_addr_auto populates A records
    // with all host IPs (127.0.0.1 + external interfaces).
    //
    // Address claims are network-global, so the hostname carries the agent,
    // the port and the mesh: two agents of two meshes never claim one name,
    // and mdns-sd never renames this record mid-run.
    let hostname = mdns_hostname(agent_name, port, mesh_key);
    let service_type = mesh_service_type(mesh_key);

    let info = ServiceInfo::new(
        &service_type,
        agent_name,
        &hostname,
        "", // ip — empty at creation, daemon fills in via addr_auto
        port,
        // Pass the slice explicitly — `&[(K, V)]` implements
        // `IntoTxtProperties` when K, V: ToString.
        &prop_refs[..],
    )
    .map_err(|e| A2aError::Internal(format!("mdns-sd service info: {e}")))?
    .enable_addr_auto(); // daemon populates host IPs from all interfaces

    Ok(info)
}

/// Build TXT properties as key-value pairs for mDNS advertisement.
fn build_txt_properties(
    agent_name: &str,
    port: u16,
    card: &AgentCard,
    mesh_key: &str,
) -> Vec<(String, String)> {
    let mut properties = Vec::new();
    properties.push(("name".to_string(), agent_name.to_string()));
    properties.push(("version".to_string(), env!("CARGO_PKG_VERSION").to_string()));
    properties.push(("url".to_string(), format!("http://127.0.0.1:{port}")));
    properties.push(("mesh_key".to_string(), mesh_key.to_string()));

    if let Some(desc) = &card.description {
        let truncated: String = desc.chars().take(255).collect();
        properties.push(("description".to_string(), truncated));
    }
    if !card.skills.is_empty() {
        let skill_ids: String = card
            .skills
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>()
            .join(",")
            .chars()
            .take(255)
            .collect();
        properties.push(("skills".to_string(), skill_ids));
    }
    properties
}

/// Extract the instance name from a full mDNS service name.
///
/// The fullname has the form `<instance>.<service_type>.<domain>`.  We split
/// at the first unescaped `.` and return the instance part.  This mirrors
/// `zeroconf`'s `ServiceDiscovery::name()` which returned just the instance.
pub(crate) fn peer_name_from_fullname(fullname: &str) -> String {
    // Simple split at first '.' — agent names rarely contain dots.  An
    // escaped dot (`\.`) in the instance portion is not handled here, but
    // mdns-sd handles it during registration.
    fullname.split('.').next().unwrap_or(fullname).to_string()
}

/// Extract the address portion of an mdns-sd [`ScopedIp`].
fn format_scoped_ip(addr: &mdns_sd::ScopedIp) -> String {
    // ScopedIp implements Display, producing either an IPv4 or IPv6 string
    // (with IPv6 scope suffix when applicable).
    addr.to_string()
}

/// The mesh tag: the first 6 lowercase hex digits of SHA-256 over the resolved
/// mesh key string.
///
/// The tag is the one place a mesh turns into a name: equal keys answer equal
/// tags, so every derivation of one mesh agrees, whatever the key's shape (a
/// derived 7-hex cwd key or an explicit `AGENT_MESH_KEY`).
///
/// The derivations below serve this crate's own registration and browsing, so
/// they stay crate-private: an unconsumed public surface is a violation the
/// ARCH-6 ledger records, and a registration fix adds none.
pub(crate) fn mesh_discovery_tag(mesh_key: &str) -> String {
    use sha2::Digest;
    let hash = sha2::Sha256::digest(mesh_key.as_bytes());
    hex::encode(&hash[..])[..6].to_string()
}

/// The mesh-scoped mDNS service type: `_nua2a-<tag>._tcp.local.`.
///
/// A browser queries only its own mesh's type, so one mesh never sees another's
/// registrations. The name portion measures 12 bytes, inside the 15-byte limit
/// mdns-sd enforces on a service name (`nua2a-` plus the 6-hex tag).
pub(crate) fn mesh_service_type(mesh_key: &str) -> String {
    format!("_nua2a-{}._tcp.local.", mesh_discovery_tag(mesh_key))
}

/// The per-agent mDNS hostname: `{agent}-{port}-{tag}.local.`.
///
/// A/AAAA claims are network-global, so the label carries the agent AND the
/// mesh: two agents, or two meshes, never claim one address record. The agent
/// name folds to one DNS-safe run (lowercase, `-` for everything else, runs
/// collapsed, ends trimmed) and an empty result falls back to `agent`. The
/// label is capped at 63 bytes — the DNS limit — and the cap cuts the agent
/// part, never the port and mesh suffix that keep the name unique.
pub(crate) fn mdns_hostname(agent_name: &str, port: u16, mesh_key: &str) -> String {
    const LABEL_MAX: usize = 63;

    let mut label = sanitize_agent_label(agent_name);
    if label.is_empty() {
        label.push_str("agent");
    }
    let suffix = format!("-{port}-{}", mesh_discovery_tag(mesh_key));
    let room = LABEL_MAX.saturating_sub(suffix.len());
    if label.len() > room {
        label.truncate(room);
        label.truncate(label.trim_end_matches('-').len());
    }

    format!("{label}{suffix}.local.")
}

/// Fold an agent name into one DNS-safe label run.
///
/// Lowercase, every non-`[a-z0-9]` character becomes `-`, runs collapse to one,
/// and leading/trailing hyphens are dropped.
fn sanitize_agent_label(agent_name: &str) -> String {
    let mut out = String::with_capacity(agent_name.len());
    for c in agent_name.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// The mDNS instance name an agent switch lands on: the new agent name, with
/// the old name's `-{port}` suffix carried over.
///
/// A startup name carries `-{port}` when the agent declared none of its own,
/// so the new name must carry the suffix too for the mDNS service name to stay
/// unique and DNS-legal.
///
/// Returns the new mDNS instance name without the `.{mesh_service_type}`
/// suffix — the caller appends that.
pub fn mdns_instance_name(old_mdns_name: &str, new_agent_name: &str, port: u16) -> String {
    if old_mdns_name.ends_with(&format!("-{port}")) {
        format!("{new_agent_name}-{port}")
    } else {
        new_agent_name.to_string()
    }
}

// ---------------------------------------------------------------------------
// DiscoveryService — mDNS service registration
// ---------------------------------------------------------------------------

/// Registers this agent as an mDNS service on its mesh's derived type
/// (`_nua2a-<tag>._tcp.local.`), claiming a per-agent hostname.
///
/// Uses the pure-Rust [`ServiceDaemon`] from the `mdns-sd` crate — no C FFI
/// dependency (fixes SIGBUS on aarch64 Nix builds).
pub(crate) struct DiscoveryService {
    pub(crate) _daemon: Option<ServiceDaemon>,
}

impl DiscoveryService {
    /// Register a new A2A agent as an mDNS service, using a shared daemon.
    ///
    /// The daemon is shared with the [`DiscoveryBrowser`] so that both
    /// registration and browsing go through a single mDNS responder.
    pub fn register(
        daemon: ServiceDaemon,
        agent_name: &str,
        port: u16,
        card: &AgentCard,
        mesh_key: &str,
    ) -> Result<Self, A2aError> {
        let info = build_service_info(agent_name, port, card, mesh_key)?;

        daemon
            .register(info)
            .map_err(|e| A2aError::Internal(format!("mdns-sd register: {e}")))?;

        Ok(Self {
            _daemon: Some(daemon),
        })
    }
}

/// Extract the peer URL from a resolved mDNS service.
///
/// Prefers the TXT `url` property (stable across mDNS re-resolutions).
/// Falls back to constructing from the address list.
pub(crate) fn peer_url_from_service(service: &mdns_sd::ResolvedService) -> String {
    // Prefer the TXT url property — the agent publishes
    // url=http://127.0.0.1:{port} at registration time.  This is stable
    // across mDNS re-resolutions, unlike the address list which may
    // contain IPv6 link-local scoped addresses (fe80::...) that break
    // reqwest HTTP connections.
    if let Some(url) = service.get_properties().get_property_val_str("url") {
        return url.to_string();
    }

    // Fall back to constructing from address — prefer IPv4 over IPv6.
    let address = service
        .get_addresses()
        .iter()
        // Prefer non-loopback IPv4 — works for both local (server binds
        // 0.0.0.0:0) and cross-machine connections.  Loopback (127.0.0.1)
        // would fail on a remote host because it points to the wrong
        // machine's localhost.
        .find(|a| a.is_ipv4() && !a.is_loopback())
        .or_else(|| service.get_addresses().iter().find(|a| a.is_ipv4()))
        .or_else(|| service.get_addresses().iter().next())
        .map(format_scoped_ip)
        .unwrap_or_else(|| "127.0.0.1".to_string());
    format!("http://{address}:{}", service.get_port())
}

/// Convert an mdns-sd [`ResolvedService`](mdns_sd::ResolvedService) into a [`Peer`].
///
/// This extracts the fields and produces a [`Peer`] with no agent card (the
/// card is fetched separately in the browse loop).
pub(crate) fn peer_from_service(service: &mdns_sd::ResolvedService) -> Peer {
    let name = peer_name_from_fullname(service.get_fullname());
    let url = peer_url_from_service(service);

    Peer {
        name,
        url,
        host: service.get_hostname().to_string(),
        port: service.get_port(),
        card: None,
        discovered_at: std::time::Instant::now(),
    }
}
