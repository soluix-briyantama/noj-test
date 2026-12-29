//! Explicit outbound network egress policy and purpose allowlist (#691).

use std::net::IpAddr;

use serde::{Deserialize, Serialize};

/// Explicit purpose classification for every outbound network request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NetworkPurpose {
    ApiCall,
    OAuth,
    ConnectionTest,
    PacLoad,
    Introspection,
    UpdateCheck,
}

/// Decision returned by an `OutboundPolicy` check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutboundDecision {
    Allow,
    Deny { reason: String },
}

impl OutboundDecision {
    /// Returns `true` when the outbound request is permitted.
    pub fn is_allowed(&self) -> bool {
        matches!(self, Self::Allow)
    }
}

/// Policy gate evaluated before any outbound network connection is opened.
pub trait OutboundPolicy: Send + Sync {
    fn check(&self, purpose: NetworkPurpose, host: &str) -> OutboundDecision;
}

/// Default outbound policy enforcing explicit purpose allowlist, update-check toggle,
/// and optional offline mode (loopback-only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefaultOutboundPolicy {
    pub offline_mode: bool,
    pub allow_update_check: bool,
}

impl DefaultOutboundPolicy {
    pub const fn new(offline_mode: bool, allow_update_check: bool) -> Self {
        Self {
            offline_mode,
            allow_update_check,
        }
    }
}

impl OutboundPolicy for DefaultOutboundPolicy {
    fn check(&self, purpose: NetworkPurpose, host: &str) -> OutboundDecision {
        if purpose == NetworkPurpose::UpdateCheck && !self.allow_update_check {
            return OutboundDecision::Deny {
                reason: "update checks are disabled by outbound policy".to_owned(),
            };
        }

        if self.offline_mode && !is_loopback_host(host) {
            return OutboundDecision::Deny {
                reason: format!("offline mode blocks non-loopback host '{host}'"),
            };
        }

        OutboundDecision::Allow
    }
}

/// Returns `true` if `host` refers to a local loopback interface (`localhost`, `*.localhost`,
/// `127.0.0.0/8`, or `::1`, with or without IPv6 brackets).
pub fn is_loopback_host(host: &str) -> bool {
    let trimmed = host.trim();
    if trimmed.is_empty() {
        return false;
    }
    let unbracketed = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed);

    if unbracketed.eq_ignore_ascii_case("localhost")
        || unbracketed.to_ascii_lowercase().ends_with(".localhost")
    {
        return true;
    }

    unbracketed
        .parse::<IpAddr>()
        .is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn default_policy_allows_api_purposes_when_online() {
        let policy = DefaultOutboundPolicy {
            offline_mode: false,
            allow_update_check: false,
        };
        for purpose in [
            NetworkPurpose::ApiCall,
            NetworkPurpose::OAuth,
            NetworkPurpose::ConnectionTest,
            NetworkPurpose::PacLoad,
            NetworkPurpose::Introspection,
        ] {
            assert_eq!(
                policy.check(purpose, "api.example.test"),
                OutboundDecision::Allow
            );
        }
        assert!(matches!(
            policy.check(NetworkPurpose::UpdateCheck, "github.com"),
            OutboundDecision::Deny { .. }
        ));
    }

    #[test]
    fn allow_update_check_permits_update_when_online() {
        let policy = DefaultOutboundPolicy {
            offline_mode: false,
            allow_update_check: true,
        };
        assert_eq!(
            policy.check(NetworkPurpose::UpdateCheck, "github.com"),
            OutboundDecision::Allow
        );
    }

    #[test]
    fn offline_mode_allows_loopback_and_blocks_external_hosts() {
        let policy = DefaultOutboundPolicy {
            offline_mode: true,
            allow_update_check: true,
        };
        for loopback in [
            "127.0.0.1",
            "127.0.0.2",
            "::1",
            "[::1]",
            "localhost",
            "API.LOCALHOST",
        ] {
            assert_eq!(
                policy.check(NetworkPurpose::ApiCall, loopback),
                OutboundDecision::Allow,
                "expected loopback host {loopback} to be allowed"
            );
        }
        for external in ["example.com", "8.8.8.8", "192.168.1.1", ""] {
            assert!(
                matches!(
                    policy.check(NetworkPurpose::ApiCall, external),
                    OutboundDecision::Deny { .. }
                ),
                "expected external host {external} to be denied in offline mode"
            );
        }
        // Offline mode also blocks external update checks even when allow_update_check is true.
        assert!(matches!(
            policy.check(NetworkPurpose::UpdateCheck, "github.com"),
            OutboundDecision::Deny { .. }
        ));
    }
}
