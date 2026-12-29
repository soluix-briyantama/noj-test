//! Nearest-wins inheritance resolver for API auth and headers (#642).

use serde::{Deserialize, Serialize};

use crate::api::auth::AuthConfig;
use crate::api::schema::KeyValueRow;
use crate::api::signing::SignatureAttachment;

/// Provenance of an inherited auth configuration or header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum InheritedSource {
    Request,
    Folder { id: String, name: String },
    Collection { id: String, name: String },
    Default,
}

/// Effective request header along with its inheritance provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectiveHeader {
    pub key: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub source: InheritedSource,
}

/// Resolves effective authentication using nearest-wins precedence:
/// `request -> nearest folder -> ... -> outermost folder -> collection -> Default(None)`.
///
/// `folder_chain` is ordered root-to-leaf (outermost folder first, immediate parent folder last).
pub fn resolve_effective_auth(
    collection: (&str, &str, &AuthConfig),
    folder_chain: &[(&str, &str, &AuthConfig)],
    request_auth: &AuthConfig,
) -> (AuthConfig, InheritedSource) {
    if !matches!(request_auth, AuthConfig::Inherit) {
        return (request_auth.clone(), InheritedSource::Request);
    }
    for &(id, name, auth) in folder_chain.iter().rev() {
        if !matches!(auth, AuthConfig::Inherit) {
            return (
                auth.clone(),
                InheritedSource::Folder {
                    id: id.to_owned(),
                    name: name.to_owned(),
                },
            );
        }
    }
    if !matches!(collection.2, AuthConfig::Inherit) {
        return (
            collection.2.clone(),
            InheritedSource::Collection {
                id: collection.0.to_owned(),
                name: collection.1.to_owned(),
            },
        );
    }
    (AuthConfig::None, InheritedSource::Default)
}

/// Resolves effective signature attachment using nearest-wins precedence:
/// `request -> nearest folder -> ... -> outermost folder -> collection -> Default(Disabled)`.
///
/// `folder_chain` is ordered root-to-leaf (outermost folder first, immediate parent folder last).
pub fn resolve_effective_signature(
    collection: (&str, &str, &SignatureAttachment),
    folder_chain: &[(&str, &str, &SignatureAttachment)],
    request_signature: &SignatureAttachment,
) -> (SignatureAttachment, InheritedSource) {
    if !matches!(request_signature, SignatureAttachment::Inherit) {
        return (request_signature.clone(), InheritedSource::Request);
    }
    for &(id, name, sig) in folder_chain.iter().rev() {
        if !matches!(sig, SignatureAttachment::Inherit) {
            return (
                sig.clone(),
                InheritedSource::Folder {
                    id: id.to_owned(),
                    name: name.to_owned(),
                },
            );
        }
    }
    if !matches!(collection.2, SignatureAttachment::Inherit) {
        return (
            collection.2.clone(),
            InheritedSource::Collection {
                id: collection.0.to_owned(),
                name: collection.1.to_owned(),
            },
        );
    }
    (SignatureAttachment::Disabled, InheritedSource::Default)
}

/// Resolves effective headers using nearest-wins case-insensitive override:
/// `collection -> outermost folder -> ... -> nearest folder -> request`.
/// Disabled rows and empty header names are skipped.
///
/// `folder_chain` is ordered root-to-leaf (outermost folder first, immediate parent folder last).
pub fn resolve_effective_headers(
    collection: (&str, &str, &[KeyValueRow]),
    folder_chain: &[(&str, &str, &[KeyValueRow])],
    request_headers: &[KeyValueRow],
) -> Vec<EffectiveHeader> {
    let mut out: Vec<EffectiveHeader> = Vec::new();

    let mut apply_layer = |rows: &[KeyValueRow], source: &InheritedSource| {
        for row in rows {
            if !row.enabled || row.key.trim().is_empty() {
                continue;
            }
            let entry = EffectiveHeader {
                key: row.key.clone(),
                value: row.value.clone(),
                description: row.description.clone(),
                source: source.clone(),
            };
            if let Some(existing) = out
                .iter_mut()
                .find(|h| h.key.eq_ignore_ascii_case(&row.key))
            {
                *existing = entry;
            } else {
                out.push(entry);
            }
        }
    };

    let col_src = InheritedSource::Collection {
        id: collection.0.to_owned(),
        name: collection.1.to_owned(),
    };
    apply_layer(collection.2, &col_src);

    for &(id, name, rows) in folder_chain {
        let folder_src = InheritedSource::Folder {
            id: id.to_owned(),
            name: name.to_owned(),
        };
        apply_layer(rows, &folder_src);
    }

    apply_layer(request_headers, &InheritedSource::Request);
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::api::secrets::SecretRef;

    #[test]
    fn nearest_folder_auth_wins_over_outer_and_collection() {
        let col_auth = AuthConfig::Bearer {
            token_ref: SecretRef::new("col_tok"),
            prefix: "Bearer".to_owned(),
        };
        let outer_auth = AuthConfig::Bearer {
            token_ref: SecretRef::new("outer_tok"),
            prefix: "Bearer".to_owned(),
        };
        let inner_auth = AuthConfig::Inherit;

        let (resolved, src) = resolve_effective_auth(
            ("c1", "Core", &col_auth),
            &[("f1", "Outer", &outer_auth), ("f2", "Inner", &inner_auth)],
            &AuthConfig::Inherit,
        );
        assert_eq!(resolved, outer_auth);
        assert_eq!(
            src,
            InheritedSource::Folder {
                id: "f1".to_owned(),
                name: "Outer".to_owned(),
            }
        );

        // Request-level explicit None overrides everything
        let (none_auth, none_src) = resolve_effective_auth(
            ("c1", "Core", &col_auth),
            &[("f1", "Outer", &outer_auth)],
            &AuthConfig::None,
        );
        assert_eq!(none_auth, AuthConfig::None);
        assert_eq!(none_src, InheritedSource::Request);

        // All Inherit -> Default(None)
        let (def_auth, def_src) = resolve_effective_auth(
            ("c1", "Core", &AuthConfig::Inherit),
            &[],
            &AuthConfig::Inherit,
        );
        assert_eq!(def_auth, AuthConfig::None);
        assert_eq!(def_src, InheritedSource::Default);
    }

    #[test]
    fn headers_override_case_insensitively_and_skip_disabled() {
        let col_headers = vec![
            KeyValueRow::new("X-Tenant", "col-tenant"),
            KeyValueRow::new("Accept", "application/xml"),
        ];
        let mut disabled = KeyValueRow::new("X-Tenant", "disabled-val");
        disabled.enabled = false;
        let folder_headers = vec![
            KeyValueRow::new("x-tenant", "folder-tenant"),
            disabled,
            KeyValueRow::new("X-Trace", "folder-trace"),
        ];
        let req_headers = vec![KeyValueRow::new("ACCEPT", "application/json")];

        let effective = resolve_effective_headers(
            ("c1", "Core", &col_headers),
            &[("f1", "Users", &folder_headers)],
            &req_headers,
        );

        assert_eq!(effective.len(), 3);
        assert_eq!(effective[0].value, "folder-tenant");
        assert_eq!(
            effective[0].source,
            InheritedSource::Folder {
                id: "f1".to_owned(),
                name: "Users".to_owned(),
            }
        );
        assert_eq!(effective[1].value, "application/json");
        assert_eq!(effective[1].source, InheritedSource::Request);
        assert_eq!(effective[2].value, "folder-trace");
    }

    #[test]
    fn signature_inheritance_nearest_wins() {
        let col_sig = SignatureAttachment::Profile {
            profile_id: "col-prof".to_owned(),
        };
        let folder_sig = SignatureAttachment::Profile {
            profile_id: "folder-prof".to_owned(),
        };
        let (eff, src) = resolve_effective_signature(
            ("c1", "Payments", &col_sig),
            &[("f1", "SNAP", &folder_sig)],
            &SignatureAttachment::Inherit,
        );
        assert_eq!(eff, folder_sig);
        assert_eq!(
            src,
            InheritedSource::Folder {
                id: "f1".to_owned(),
                name: "SNAP".to_owned(),
            }
        );

        let (eff_dis, src_dis) = resolve_effective_signature(
            ("c1", "Payments", &col_sig),
            &[("f1", "SNAP", &folder_sig)],
            &SignatureAttachment::Disabled,
        );
        assert_eq!(eff_dis, SignatureAttachment::Disabled);
        assert_eq!(src_dis, InheritedSource::Request);

        let (eff_def, src_def) = resolve_effective_signature(
            ("c1", "Payments", &SignatureAttachment::Inherit),
            &[],
            &SignatureAttachment::Inherit,
        );
        assert_eq!(eff_def, SignatureAttachment::Disabled);
        assert_eq!(src_def, InheritedSource::Default);
    }
}
