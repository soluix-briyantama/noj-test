//! Deterministic YAML schema for API collections, folders, and requests (#559, #626, #640).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Map;

use crate::api::auth::AuthConfig;
use crate::api::implicit_headers::ImplicitHeaderAction;
use crate::api::signing::SignatureAttachment;
use crate::api::HttpVersionPref;
use crate::workspace::Extra;

/// Current YAML schema version for API collection/folder/request files.
pub const API_SCHEMA_VERSION: u32 = 1;

fn default_true() -> bool {
    true
}

fn default_max_redirects() -> u8 {
    10
}

fn default_connect_timeout_ms() -> u64 {
    10_000
}

fn default_read_timeout_ms() -> u64 {
    30_000
}

fn is_default_settings(s: &ApiRequestSettings) -> bool {
    *s == ApiRequestSettings::default()
}

fn is_default_body(b: &RequestBodySpec) -> bool {
    matches!(b, RequestBodySpec::None)
}

fn is_default_auth(a: &AuthConfig) -> bool {
    matches!(a, AuthConfig::Inherit)
}

/// Editable key/value row used for query params, headers, and URL-encoded form fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyValueRow {
    pub key: String,
    pub value: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl KeyValueRow {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            enabled: true,
            description: None,
        }
    }
}

/// Per-request transport and protocol settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiRequestSettings {
    #[serde(default)]
    pub http_version: HttpVersionPref,
    #[serde(default = "default_true")]
    pub auto_encode_url: bool,
    #[serde(default = "default_true")]
    pub follow_redirects: bool,
    #[serde(default = "default_max_redirects")]
    pub max_redirects: u8,
    #[serde(default = "default_connect_timeout_ms")]
    pub connect_timeout_ms: u64,
    #[serde(default = "default_read_timeout_ms")]
    pub read_timeout_ms: u64,
    #[serde(default = "default_true")]
    pub verify_tls: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub implicit_header_overrides: BTreeMap<String, ImplicitHeaderAction>,
}

impl Default for ApiRequestSettings {
    fn default() -> Self {
        Self {
            http_version: HttpVersionPref::AlpnDefault,
            auto_encode_url: true,
            follow_redirects: true,
            max_redirects: default_max_redirects(),
            connect_timeout_ms: default_connect_timeout_ms(),
            read_timeout_ms: default_read_timeout_ms(),
            verify_tls: true,
            implicit_header_overrides: BTreeMap::new(),
        }
    }
}

/// Multipart form-data field entry (text or file reference).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FormField {
    Text {
        key: String,
        value: String,
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
    File {
        key: String,
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content_type: Option<String>,
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
}

/// Request body specification persisted in YAML.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum RequestBodySpec {
    #[default]
    None,
    Json {
        raw: String,
    },
    Raw {
        content: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content_type: Option<String>,
    },
    UrlEncoded {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        fields: Vec<KeyValueRow>,
    },
    FormData {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        fields: Vec<FormField>,
    },
    Binary {
        file_path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content_type: Option<String>,
    },
}

/// Source expression for script-free response variable extraction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "expr", rename_all = "camelCase")]
pub enum ExtractionSource {
    JsonPath(String),
    Header(String),
    Regex(String),
}

/// Target scope where an extracted variable value is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExtractionTargetScope {
    #[default]
    Local,
    Environment,
    Collection,
    Global,
}

/// Script-free post-response variable extraction rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractionRule {
    pub name: String,
    pub source: ExtractionSource,
    #[serde(default)]
    pub target_scope: ExtractionTargetScope,
    pub target_var: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

/// Persisted API request definition (`collections/<col>/.../<req>.yml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiRequestFile {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub method: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<KeyValueRow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<KeyValueRow>,
    #[serde(default, skip_serializing_if = "is_default_body")]
    pub body: RequestBodySpec,
    #[serde(default, skip_serializing_if = "is_default_auth")]
    pub auth: AuthConfig,
    #[serde(default, skip_serializing_if = "SignatureAttachment::is_inherit")]
    pub signature: SignatureAttachment,
    #[serde(default, skip_serializing_if = "is_default_settings")]
    pub settings: ApiRequestSettings,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extractions: Vec<ExtractionRule>,
    #[serde(flatten, default, skip_serializing_if = "Map::is_empty")]
    pub extra: Extra,
}

impl ApiRequestFile {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        method: impl Into<String>,
        url: impl Into<String>,
    ) -> Self {
        Self {
            schema_version: API_SCHEMA_VERSION,
            id: id.into(),
            name: name.into(),
            description: None,
            method: method.into(),
            url: url.into(),
            params: Vec::new(),
            headers: Vec::new(),
            body: RequestBodySpec::None,
            auth: AuthConfig::Inherit,
            signature: SignatureAttachment::Inherit,
            settings: ApiRequestSettings::default(),
            extractions: Vec::new(),
            extra: Extra::new(),
        }
    }
}

/// Persisted API folder definition (`collections/<col>/<folder>/_folder.yml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiFolderFile {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<KeyValueRow>,
    #[serde(default, skip_serializing_if = "is_default_auth")]
    pub auth: AuthConfig,
    #[serde(default, skip_serializing_if = "SignatureAttachment::is_inherit")]
    pub signature: SignatureAttachment,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, String>,
    #[serde(flatten, default, skip_serializing_if = "Map::is_empty")]
    pub extra: Extra,
}

impl ApiFolderFile {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            schema_version: API_SCHEMA_VERSION,
            id: id.into(),
            name: name.into(),
            description: None,
            order: Vec::new(),
            headers: Vec::new(),
            auth: AuthConfig::Inherit,
            signature: SignatureAttachment::Inherit,
            variables: BTreeMap::new(),
            extra: Extra::new(),
        }
    }
}

/// Persisted API collection root (`collections/<slug>/_collection.yml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiCollectionFile {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<KeyValueRow>,
    #[serde(default, skip_serializing_if = "is_default_auth")]
    pub auth: AuthConfig,
    #[serde(default, skip_serializing_if = "SignatureAttachment::is_inherit")]
    pub signature: SignatureAttachment,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, String>,
    #[serde(flatten, default, skip_serializing_if = "Map::is_empty")]
    pub extra: Extra,
}

impl ApiCollectionFile {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            schema_version: API_SCHEMA_VERSION,
            id: id.into(),
            name: name.into(),
            description: None,
            order: Vec::new(),
            headers: Vec::new(),
            auth: AuthConfig::Inherit,
            signature: SignatureAttachment::Inherit,
            variables: BTreeMap::new(),
            extra: Extra::new(),
        }
    }
}

/// Sorts item IDs by their display name (case-insensitive, with ID tie-breaker).
pub fn sort_item_ids(
    ids: &[String],
    names: &BTreeMap<String, String>,
    ascending: bool,
) -> Vec<String> {
    let mut out = ids.to_vec();
    out.sort_by(|a, b| {
        let na = names
            .get(a)
            .map(String::as_str)
            .unwrap_or(a.as_str())
            .to_ascii_lowercase();
        let nb = names
            .get(b)
            .map(String::as_str)
            .unwrap_or(b.as_str())
            .to_ascii_lowercase();
        let ord = na.cmp(&nb).then_with(|| a.cmp(b));
        if ascending {
            ord
        } else {
            ord.reverse()
        }
    });
    out
}

/// Orders `available` item IDs according to `explicit` ordering, dropping stale IDs
/// and appending any newly discovered items in their original `available` order.
pub fn apply_explicit_order(explicit: &[String], available: &[String]) -> Vec<String> {
    let available_set: BTreeSet<&str> = available.iter().map(String::as_str).collect();
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(available.len());

    for id in explicit {
        if available_set.contains(id.as_str()) && seen.insert(id.as_str()) {
            out.push(id.clone());
        }
    }
    for id in available {
        if seen.insert(id.as_str()) {
            out.push(id.clone());
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn request_roundtrip_preserves_unknown_extra_fields() {
        let json = r#"{
            "schemaVersion": 1,
            "id": "req-1",
            "name": "Get Users",
            "method": "GET",
            "url": "https://api.example.com/users",
            "futureField": {"nested": true}
        }"#;
        let parsed: ApiRequestFile = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.schema_version, API_SCHEMA_VERSION);
        assert_eq!(parsed.settings, ApiRequestSettings::default());
        assert!(parsed.extra.contains_key("futureField"));

        let reserialized = serde_json::to_string(&parsed).unwrap();
        assert!(reserialized.contains("futureField"));
        // Default fields should be skipped
        assert!(!reserialized.contains("\"params\""));
        assert!(!reserialized.contains("\"settings\""));
    }

    #[test]
    fn sort_and_explicit_order_helpers() {
        let ids = vec!["3".to_owned(), "1".to_owned(), "2".to_owned()];
        let names = BTreeMap::from([
            ("1".to_owned(), "beta".to_owned()),
            ("2".to_owned(), "Alpha".to_owned()),
            ("3".to_owned(), "gamma".to_owned()),
        ]);
        assert_eq!(sort_item_ids(&ids, &names, true), vec!["2", "1", "3"]);
        assert_eq!(sort_item_ids(&ids, &names, false), vec!["3", "1", "2"]);

        let explicit = vec![
            "2".to_owned(),
            "stale".to_owned(),
            "2".to_owned(),
            "3".to_owned(),
        ];
        let available = vec![
            "1".to_owned(),
            "2".to_owned(),
            "3".to_owned(),
            "4".to_owned(),
        ];
        assert_eq!(
            apply_explicit_order(&explicit, &available),
            vec!["2", "3", "1", "4"]
        );
    }
}
