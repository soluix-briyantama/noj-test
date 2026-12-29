//! Domain model for API request signature profiles, algorithms, components,
//! transforms, placements, and inheritance attachment (`E29`, `#828`).

use serde::{Deserialize, Serialize};

use crate::api::json_cst::CstPath;
use crate::api::secrets::SecretRef;
use crate::workspace::Extra;

/// Current YAML schema version for signature profile files (`collections/_signatures/*.sig.yml`).
pub const SIGNATURE_PROFILE_SCHEMA_VERSION: u32 = 1;

fn default_true() -> bool {
    true
}

/// Cryptographic hash algorithms supported for HMAC and component hashing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HashAlgo {
    Md5,
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

/// Cryptographic hash algorithms supported for RSA PKCS#1 v1.5 signing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RsaHashAlgo {
    Sha256,
    Sha384,
    Sha512,
}

/// Interpretation of the raw HMAC secret bytes before computing the MAC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HmacKeyEncoding {
    #[default]
    PlainText,
    Base64Decoded,
}

/// Text encoding applied to the final raw signature bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SignatureEncoding {
    #[default]
    HexLower,
    HexUpper,
    Base64,
    Base64Url,
}

/// Optional newline appended at the end of the assembled canonical signing string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrailingNewline {
    #[default]
    None,
    Lf,
    CrLf,
}

impl TrailingNewline {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
        }
    }
}

/// Percent-encoding mode for the `UrlEncode` component transform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UrlEncodeMode {
    #[default]
    Rfc3986,
    FormPlus,
}

/// Timestamp formatting mode for `Timestamp` components and `FormatTimestamp` transforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimestampFormat {
    #[default]
    UnixSeconds,
    UnixMillis,
    Iso8601Utc,
    Iso8601Offset,
}

/// Timestamp generation configuration for a signature profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimestampConfig {
    #[serde(default)]
    pub format: TimestampFormat,
    /// Numeric timezone offset in minutes (e.g. `420` for `+07:00`), used by `Iso8601Offset`.
    #[serde(default)]
    pub tz_offset_minutes: i32,
}

/// Nonce generation format for a signature profile.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum NonceFormat {
    #[default]
    UuidV4,
    AlphaNumeric {
        length: usize,
    },
    Hex {
        byte_len: usize,
    },
}

/// Nonce generation configuration for a signature profile.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NonceConfig {
    #[serde(default)]
    pub format: NonceFormat,
}

/// Input source for a signing component (`AR6.3`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ComponentSource {
    Method,
    Path,
    PathAndQuery,
    Query,
    Header {
        name: String,
        #[serde(default = "default_true")]
        case_insensitive: bool,
    },
    BodyRaw,
    BodyJsonMinified,
    Timestamp,
    Nonce,
    Literal {
        value: String,
    },
    Variable {
        name: String,
    },
    ExtractedField {
        name: String,
    },
}

/// Deterministic transform step applied sequentially to a signing component (`AR6.4`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TransformStep {
    Trim,
    Lowercase,
    Uppercase,
    JsonMinify,
    Hash {
        algo: HashAlgo,
    },
    HexEncode {
        #[serde(default)]
        uppercase: bool,
    },
    HexDecode,
    Base64Encode,
    Base64UrlEncode,
    UrlEncode {
        #[serde(default)]
        mode: UrlEncodeMode,
    },
    SortLines,
    SortQueryParams,
    FormatTimestamp {
        format: TimestampFormat,
        #[serde(default)]
        tz_offset_minutes: i32,
    },
    Join {
        separator: String,
    },
}

/// Ordered component entry within a canonical signing string.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SigningComponent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub source: ComponentSource,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transforms: Vec<TransformStep>,
}

impl SigningComponent {
    pub fn new(source: ComponentSource) -> Self {
        Self {
            label: None,
            source,
            transforms: Vec::new(),
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn with_transforms(mut self, transforms: Vec<TransformStep>) -> Self {
        self.transforms = transforms;
        self
    }
}

/// Target location where the computed signature is placed on the outbound request (`AR6.18`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SignaturePlacement {
    Header { name: String },
    QueryParam { name: String },
    BodyJsonField { path: CstPath },
}

/// Cryptographic signing algorithm specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SignatureAlgorithm {
    Hmac {
        hash: HashAlgo,
        secret_ref: SecretRef,
        #[serde(default)]
        key_encoding: HmacKeyEncoding,
    },
    RsaPkcs1v15 {
        hash: RsaHashAlgo,
        private_key_ref: SecretRef,
    },
    Custom {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hash: Option<HashAlgo>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        secret_ref: Option<SecretRef>,
        #[serde(default)]
        key_encoding: HmacKeyEncoding,
    },
}

/// Complete executable specification for generating and placing a request signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureProfileSpec {
    pub algorithm: SignatureAlgorithm,
    #[serde(default)]
    pub components: Vec<SigningComponent>,
    #[serde(default)]
    pub separator: String,
    #[serde(default)]
    pub trailing_newline: TrailingNewline,
    #[serde(default)]
    pub output_encoding: SignatureEncoding,
    #[serde(default)]
    pub placements: Vec<SignaturePlacement>,
    #[serde(default)]
    pub timestamp: TimestampConfig,
    #[serde(default)]
    pub nonce: NonceConfig,
}

/// Persisted signature profile YAML document (`collections/_signatures/<slug>.sig.yml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureProfileFile {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub spec: SignatureProfileSpec,
    #[serde(flatten, default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub extra: Extra,
}

impl SignatureProfileFile {
    pub fn new(id: impl Into<String>, name: impl Into<String>, spec: SignatureProfileSpec) -> Self {
        Self {
            schema_version: SIGNATURE_PROFILE_SCHEMA_VERSION,
            id: id.into(),
            name: name.into(),
            description: None,
            spec,
            extra: Extra::new(),
        }
    }
}

/// How a collection, folder, or request attaches a signature profile (`AR6.13`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SignatureAttachment {
    #[default]
    Inherit,
    Disabled,
    Profile {
        profile_id: String,
    },
    Inline(Box<SignatureProfileSpec>),
}

impl SignatureAttachment {
    pub fn is_inherit(&self) -> bool {
        matches!(self, Self::Inherit)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn signature_profile_file_json_roundtrip() {
        let spec = SignatureProfileSpec {
            algorithm: SignatureAlgorithm::Hmac {
                hash: HashAlgo::Sha256,
                secret_ref: SecretRef::new("sig_key"),
                key_encoding: HmacKeyEncoding::PlainText,
            },
            components: vec![
                SigningComponent::new(ComponentSource::Method).with_label("method"),
                SigningComponent::new(ComponentSource::Path),
            ],
            separator: "\n".to_owned(),
            trailing_newline: TrailingNewline::None,
            output_encoding: SignatureEncoding::HexLower,
            placements: vec![SignaturePlacement::Header {
                name: "X-Signature".to_owned(),
            }],
            timestamp: TimestampConfig::default(),
            nonce: NonceConfig::default(),
        };
        let file = SignatureProfileFile::new("prof-1", "Simple HMAC", spec);
        let json = serde_json::to_string(&file).unwrap();
        let decoded: SignatureProfileFile = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, file);
    }

    #[test]
    fn signature_attachment_default_is_inherit() {
        let a = SignatureAttachment::default();
        assert!(a.is_inherit());
        assert_eq!(a, SignatureAttachment::Inherit);
    }
}
