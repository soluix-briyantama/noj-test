//! Implicit HTTP header resolution with per-request override and suppression (#493).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Default `User-Agent` header value sent when not overridden or suppressed.
pub const DEFAULT_USER_AGENT: &str = concat!("Nodra-NOJ-Test/", env!("CARGO_PKG_VERSION"));

/// Action applied to an implicit HTTP header.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImplicitHeaderAction {
    #[default]
    Default,
    Override(String),
    Suppress,
}

/// Resolved implicit header ready for UI inspection or wire serialization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedImplicitHeader {
    pub name: String,
    pub value: String,
    pub action: ImplicitHeaderAction,
    pub overridden_by_user: bool,
}

/// Computes the effective implicit HTTP headers (`Host`, `User-Agent`, `Accept`,
/// `Accept-Encoding`, `Content-Length`, `Connection`) given the target host,
/// optional body length, explicit user headers, and per-request override actions.
pub fn resolve_implicit_headers(
    host: &str,
    content_length: Option<usize>,
    user_headers: &[(String, String)],
    actions: &BTreeMap<String, ImplicitHeaderAction>,
) -> Vec<ResolvedImplicitHeader> {
    let mut defaults: Vec<(&str, String)> = Vec::with_capacity(6);
    if !host.is_empty() {
        defaults.push(("Host", host.to_owned()));
    }
    defaults.push(("User-Agent", DEFAULT_USER_AGENT.to_owned()));
    defaults.push(("Accept", "*/*".to_owned()));
    defaults.push(("Accept-Encoding", "gzip, deflate, br, zstd".to_owned()));
    if let Some(len) = content_length {
        defaults.push(("Content-Length", len.to_string()));
    }
    defaults.push(("Connection", "keep-alive".to_owned()));

    let mut out = Vec::with_capacity(defaults.len());
    for (name, default_value) in defaults {
        let action = lookup_action_ci(actions, name).cloned().unwrap_or_default();
        if matches!(action, ImplicitHeaderAction::Suppress) {
            continue;
        }

        if let Some((_, user_val)) = user_headers
            .iter()
            .rev()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
        {
            out.push(ResolvedImplicitHeader {
                name: name.to_owned(),
                value: user_val.clone(),
                action,
                overridden_by_user: true,
            });
            continue;
        }

        let value = match &action {
            ImplicitHeaderAction::Override(v) => v.clone(),
            ImplicitHeaderAction::Default | ImplicitHeaderAction::Suppress => default_value,
        };
        out.push(ResolvedImplicitHeader {
            name: name.to_owned(),
            value,
            action,
            overridden_by_user: false,
        });
    }

    out
}

fn lookup_action_ci<'a>(
    actions: &'a BTreeMap<String, ImplicitHeaderAction>,
    name: &str,
) -> Option<&'a ImplicitHeaderAction> {
    actions
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn resolves_defaults_override_suppress_and_user_override() {
        let mut actions = BTreeMap::new();
        actions.insert(
            "user-agent".to_owned(),
            ImplicitHeaderAction::Override("CustomAgent/2.0".to_owned()),
        );
        actions.insert("connection".to_owned(), ImplicitHeaderAction::Suppress);

        let user_headers = vec![("accept".to_owned(), "application/json".to_owned())];
        let resolved =
            resolve_implicit_headers("api.example.com", Some(42), &user_headers, &actions);

        let names: Vec<&str> = resolved.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "Host",
                "User-Agent",
                "Accept",
                "Accept-Encoding",
                "Content-Length"
            ]
        );

        assert_eq!(resolved[0].value, "api.example.com");
        assert!(!resolved[0].overridden_by_user);

        assert_eq!(resolved[1].value, "CustomAgent/2.0");
        assert_eq!(
            resolved[1].action,
            ImplicitHeaderAction::Override("CustomAgent/2.0".to_owned())
        );

        assert_eq!(resolved[2].value, "application/json");
        assert!(resolved[2].overridden_by_user);

        assert_eq!(resolved[4].value, "42");
    }

    #[test]
    fn omits_host_and_content_length_when_absent() {
        let resolved = resolve_implicit_headers("", None, &[], &BTreeMap::new());
        let names: Vec<&str> = resolved.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["User-Agent", "Accept", "Accept-Encoding", "Connection"]
        );
    }
}
