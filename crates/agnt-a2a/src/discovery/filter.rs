use mdns_sd::TxtProperties;

/// Reason a peer was rejected by a filter.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterRejection {
    /// The resolved service has 127.0.0.1 in its addresses and its port
    /// matches ours — it's our own mDNS registration.
    SelfPortMatch { port: u16 },
    /// The peer advertises a different mesh key.
    MeshKeyMismatch { peer_key: String, our_key: String },
    /// The peer has no mesh_key in its TXT records.
    MissingMeshKey { fullname: String },
}

impl std::fmt::Display for FilterRejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FilterRejection::SelfPortMatch { port } => {
                write!(f, "self-match (port {port} with localhost)")
            }
            FilterRejection::MeshKeyMismatch { peer_key, our_key } => {
                write!(
                    f,
                    "mesh key mismatch: peer has {peer_key}, we have {our_key}"
                )
            }
            FilterRejection::MissingMeshKey { fullname } => {
                write!(f, "peer {fullname} missing mesh_key in TXT records")
            }
        }
    }
}

/// Concrete filter types available in the filter chain.
#[derive(Debug, Clone)]
pub enum Filter {
    /// Reject peers whose port matches our own AND have 127.0.0.1 in their
    /// resolved addresses. This identifies the agent's own mDNS registration
    /// regardless of what mDNS renames the instance name to.
    SelfPort(u16),
    /// Reject peers whose mesh_key differs from ours.
    MeshKey(String),
}

/// Result of a single filter check.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FilterDecision {
    Accept,
    Reject(FilterRejection),
}

impl Filter {
    /// This filter's decision for one resolved peer.
    ///
    /// `peer_has_localhost` is true when the peer's resolved addresses contain
    /// `127.0.0.1`. That is only true for services on the same machine — remote
    /// machines never include 127.0.0.1 in their mDNS responses.
    pub(crate) fn check(
        &self,
        props: &TxtProperties,
        peer_port: u16,
        peer_has_localhost: bool,
    ) -> FilterDecision {
        match self {
            Self::SelfPort(own_port) => {
                if peer_has_localhost && peer_port == *own_port {
                    FilterDecision::Reject(FilterRejection::SelfPortMatch { port: *own_port })
                } else {
                    FilterDecision::Accept
                }
            }
            Self::MeshKey(mesh_key) => match props.get_property_val_str("mesh_key") {
                Some(peer_key) if peer_key != mesh_key => {
                    FilterDecision::Reject(FilterRejection::MeshKeyMismatch {
                        peer_key: peer_key.to_string(),
                        our_key: mesh_key.to_string(),
                    })
                }
                Some(_) => FilterDecision::Accept,
                None => FilterDecision::Reject(FilterRejection::MissingMeshKey {
                    fullname: "unknown".to_string(),
                }),
            },
        }
    }
}

/// Run all filters in order.  Returns `Ok(())` if all filters accept, or the
/// first [`FilterRejection`] reason.
pub fn check_all(
    filters: &[Filter],
    _fullname: &str,
    props: &TxtProperties,
    peer_port: u16,
    peer_has_localhost: bool,
) -> Result<(), FilterRejection> {
    for filter in filters {
        if let FilterDecision::Reject(reason) = filter.check(props, peer_port, peer_has_localhost) {
            return Err(reason);
        }
    }
    Ok(())
}

/// Build the default filter chain for an A2A agent.
///
/// Filters are evaluated in order:
/// 1. Self-exclusion — skip our own mDNS announcements.
/// 2. Mesh-key scoping — only accept peers in the same mesh.
pub fn build_filters(own_port: u16, mesh_key: &str) -> Vec<Filter> {
    vec![
        Filter::SelfPort(own_port),
        Filter::MeshKey(mesh_key.to_string()),
    ]
}
