//! Built-in editable signature profile templates including OP-7 verified
//! Bank Indonesia SNAP v1.0/v1.1 presets (`#863`, `#865`).

use serde::{Deserialize, Serialize};

use crate::api::secrets::SecretRef;
use crate::api::signing::model::{
    ComponentSource, HashAlgo, HmacKeyEncoding, NonceConfig, RsaHashAlgo, SignatureAlgorithm,
    SignatureEncoding, SignaturePlacement, SignatureProfileSpec, SigningComponent, TimestampConfig,
    TimestampFormat, TrailingNewline, TransformStep,
};

/// Built-in signature template that instantiates an editable `SignatureProfileSpec`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureTemplate {
    pub id: String,
    pub name: String,
    pub description: String,
    pub spec: SignatureProfileSpec,
}

/// Returns all built-in signature templates as editable copies.
pub fn built_in_signature_templates() -> Vec<SignatureTemplate> {
    vec![
        SignatureTemplate {
            id: "simple-hmac-header".to_owned(),
            name: "Simple HMAC Header".to_owned(),
            description: "Signs METHOD\\nPATH\\nTIMESTAMP using HMAC-SHA256 (lowercase hex) in header X-Signature.".to_owned(),
            spec: SignatureProfileSpec {
                algorithm: SignatureAlgorithm::Hmac {
                    hash: HashAlgo::Sha256,
                    secret_ref: SecretRef::new("signing_secret"),
                    key_encoding: HmacKeyEncoding::PlainText,
                },
                components: vec![
                    SigningComponent::new(ComponentSource::Method).with_label("Method"),
                    SigningComponent::new(ComponentSource::Path).with_label("Path"),
                    SigningComponent::new(ComponentSource::Timestamp).with_label("Timestamp"),
                ],
                separator: "\n".to_owned(),
                trailing_newline: TrailingNewline::None,
                output_encoding: SignatureEncoding::HexLower,
                placements: vec![SignaturePlacement::Header {
                    name: "X-Signature".to_owned(),
                }],
                timestamp: TimestampConfig {
                    format: TimestampFormat::UnixSeconds,
                    tz_offset_minutes: 0,
                },
                nonce: NonceConfig::default(),
            },
        },
        SignatureTemplate {
            id: "rsa-sha256-header".to_owned(),
            name: "RSA-SHA256 Header".to_owned(),
            description: "Signs METHOD\\nPATH\\nTIMESTAMP using RSA PKCS#1 v1.5 SHA-256 (Base64) in header X-Signature.".to_owned(),
            spec: SignatureProfileSpec {
                algorithm: SignatureAlgorithm::RsaPkcs1v15 {
                    hash: RsaHashAlgo::Sha256,
                    private_key_ref: SecretRef::new("signing_private_key"),
                },
                components: vec![
                    SigningComponent::new(ComponentSource::Method).with_label("Method"),
                    SigningComponent::new(ComponentSource::Path).with_label("Path"),
                    SigningComponent::new(ComponentSource::Timestamp).with_label("Timestamp"),
                ],
                separator: "\n".to_owned(),
                trailing_newline: TrailingNewline::None,
                output_encoding: SignatureEncoding::Base64,
                placements: vec![SignaturePlacement::Header {
                    name: "X-Signature".to_owned(),
                }],
                timestamp: TimestampConfig {
                    format: TimestampFormat::UnixSeconds,
                    tz_offset_minutes: 0,
                },
                nonce: NonceConfig::default(),
            },
        },
        SignatureTemplate {
            id: "bi-snap-asymmetric-token".to_owned(),
            name: "BI SNAP Asymmetric Token (B2B)".to_owned(),
            description: "OP-7 verified Bank Indonesia SNAP v1.0/v1.1 asymmetric B2B access token signature (POST /v1.0/access-token/b2b): RSA-PKCS1-v1_5-SHA256 over client_id|X-TIMESTAMP (+07:00), Base64 in X-SIGNATURE.".to_owned(),
            spec: SignatureProfileSpec {
                algorithm: SignatureAlgorithm::RsaPkcs1v15 {
                    hash: RsaHashAlgo::Sha256,
                    private_key_ref: SecretRef::new("bi_snap_private_key"),
                },
                components: vec![
                    SigningComponent::new(ComponentSource::Variable {
                        name: "client_id".to_owned(),
                    })
                    .with_label("Client ID"),
                    SigningComponent::new(ComponentSource::Timestamp).with_label("X-TIMESTAMP"),
                ],
                separator: "|".to_owned(),
                trailing_newline: TrailingNewline::None,
                output_encoding: SignatureEncoding::Base64,
                placements: vec![SignaturePlacement::Header {
                    name: "X-SIGNATURE".to_owned(),
                }],
                timestamp: TimestampConfig {
                    format: TimestampFormat::Iso8601Offset,
                    tz_offset_minutes: 7 * 60,
                },
                nonce: NonceConfig::default(),
            },
        },
        SignatureTemplate {
            id: "bi-snap-symmetric-transactional".to_owned(),
            name: "BI SNAP Symmetric Transactional".to_owned(),
            description: "OP-7 verified Bank Indonesia SNAP v1.0/v1.1 symmetric transactional signature: HMAC-SHA512 keyed by client_secret over HTTPMethod:RelativeUrl:AccessToken:Lowercase(HexEncode(SHA-256(JsonMinify(RequestBody)))):X-TIMESTAMP (+07:00), Base64 in X-SIGNATURE.".to_owned(),
            spec: SignatureProfileSpec {
                algorithm: SignatureAlgorithm::Hmac {
                    hash: HashAlgo::Sha512,
                    secret_ref: SecretRef::new("client_secret"),
                    key_encoding: HmacKeyEncoding::PlainText,
                },
                components: vec![
                    SigningComponent::new(ComponentSource::Method).with_label("HTTPMethod"),
                    SigningComponent::new(ComponentSource::Path).with_label("RelativeUrl"),
                    SigningComponent::new(ComponentSource::Variable {
                        name: "access_token".to_owned(),
                    })
                    .with_label("AccessToken"),
                    SigningComponent::new(ComponentSource::BodyRaw)
                        .with_label("BodyHash")
                        .with_transforms(vec![
                            TransformStep::JsonMinify,
                            TransformStep::Hash {
                                algo: HashAlgo::Sha256,
                            },
                            TransformStep::HexEncode { uppercase: false },
                            TransformStep::Lowercase,
                        ]),
                    SigningComponent::new(ComponentSource::Timestamp).with_label("X-TIMESTAMP"),
                ],
                separator: ":".to_owned(),
                trailing_newline: TrailingNewline::None,
                output_encoding: SignatureEncoding::Base64,
                placements: vec![SignaturePlacement::Header {
                    name: "X-SIGNATURE".to_owned(),
                }],
                timestamp: TimestampConfig {
                    format: TimestampFormat::Iso8601Offset,
                    tz_offset_minutes: 7 * 60,
                },
                nonce: NonceConfig::default(),
            },
        },
    ]
}

/// Looks up a built-in signature template by ID.
pub fn find_signature_template(id: &str) -> Option<SignatureTemplate> {
    built_in_signature_templates()
        .into_iter()
        .find(|t| t.id == id)
}
