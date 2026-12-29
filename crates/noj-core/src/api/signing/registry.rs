//! Signature algorithm and transform registries (`#829`).

use crate::api::signing::model::{SignatureAlgorithm, TransformStep};

/// Canonical signature algorithm identifiers.
pub const SIGNATURE_TYPE_IDS: &[&str] = &["hmac", "rsa-pkcs1-v1_5", "custom"];

/// Canonical transform step identifiers.
pub const TRANSFORM_IDS: &[&str] = &[
    "trim",
    "lowercase",
    "uppercase",
    "jsonMinify",
    "hash",
    "hexEncode",
    "hexDecode",
    "base64Encode",
    "base64UrlEncode",
    "urlEncode",
    "sortLines",
    "sortQueryParams",
    "formatTimestamp",
    "join",
];

/// Validation issue reported by `SignatureTypeRegistry` or `TransformRegistry`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryValidationError {
    pub code: &'static str,
    pub message: String,
}

/// Validates signature algorithm identifiers and configurations.
#[derive(Debug, Clone, Copy, Default)]
pub struct SignatureTypeRegistry;

impl SignatureTypeRegistry {
    pub fn supported_ids(&self) -> &'static [&'static str] {
        SIGNATURE_TYPE_IDS
    }

    pub fn is_supported(&self, id: &str) -> bool {
        SIGNATURE_TYPE_IDS.contains(&id)
    }

    pub fn algorithm_id(&self, algorithm: &SignatureAlgorithm) -> &'static str {
        match algorithm {
            SignatureAlgorithm::Hmac { .. } => "hmac",
            SignatureAlgorithm::RsaPkcs1v15 { .. } => "rsa-pkcs1-v1_5",
            SignatureAlgorithm::Custom { .. } => "custom",
        }
    }

    pub fn validate_algorithm(
        &self,
        algorithm: &SignatureAlgorithm,
    ) -> Result<(), RegistryValidationError> {
        match algorithm {
            SignatureAlgorithm::Hmac { secret_ref, .. } => {
                if secret_ref.name.trim().is_empty() {
                    return Err(RegistryValidationError {
                        code: "E-SIG-004",
                        message: "HMAC algorithm requires a non-empty secret reference name"
                            .to_owned(),
                    });
                }
            }
            SignatureAlgorithm::RsaPkcs1v15 {
                private_key_ref, ..
            } => {
                if private_key_ref.name.trim().is_empty() {
                    return Err(RegistryValidationError {
                        code: "E-SIG-004",
                        message:
                            "RSA PKCS#1 v1.5 algorithm requires a non-empty private key reference name"
                                .to_owned(),
                    });
                }
            }
            SignatureAlgorithm::Custom {
                secret_ref: Some(r),
                ..
            } if r.name.trim().is_empty() => {
                return Err(RegistryValidationError {
                    code: "E-SIG-004",
                    message: "Custom algorithm secret reference name must not be empty".to_owned(),
                });
            }
            SignatureAlgorithm::Custom { .. } => {}
        }
        Ok(())
    }
}

/// Validates component transform identifiers and step parameters.
#[derive(Debug, Clone, Copy, Default)]
pub struct TransformRegistry;

impl TransformRegistry {
    pub fn supported_ids(&self) -> &'static [&'static str] {
        TRANSFORM_IDS
    }

    pub fn is_supported(&self, id: &str) -> bool {
        TRANSFORM_IDS.contains(&id)
    }

    pub fn transform_id(&self, step: &TransformStep) -> &'static str {
        match step {
            TransformStep::Trim => "trim",
            TransformStep::Lowercase => "lowercase",
            TransformStep::Uppercase => "uppercase",
            TransformStep::JsonMinify => "jsonMinify",
            TransformStep::Hash { .. } => "hash",
            TransformStep::HexEncode { .. } => "hexEncode",
            TransformStep::HexDecode => "hexDecode",
            TransformStep::Base64Encode => "base64Encode",
            TransformStep::Base64UrlEncode => "base64UrlEncode",
            TransformStep::UrlEncode { .. } => "urlEncode",
            TransformStep::SortLines => "sortLines",
            TransformStep::SortQueryParams => "sortQueryParams",
            TransformStep::FormatTimestamp { .. } => "formatTimestamp",
            TransformStep::Join { .. } => "join",
        }
    }

    pub fn validate_step(&self, step: &TransformStep) -> Result<(), RegistryValidationError> {
        if let TransformStep::FormatTimestamp {
            tz_offset_minutes, ..
        } = step
        {
            if !(-1439..=1439).contains(tz_offset_minutes) {
                return Err(RegistryValidationError {
                    code: "E-SIG-005",
                    message: format!(
                        "timezone offset {tz_offset_minutes} minutes is outside -1439..=1439"
                    ),
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::api::secrets::SecretRef;
    use crate::api::signing::model::{HashAlgo, HmacKeyEncoding, TimestampFormat};

    #[test]
    fn registries_validate_algorithms_and_transforms() {
        let sig_reg = SignatureTypeRegistry;
        assert!(sig_reg.is_supported("hmac"));
        assert!(sig_reg.is_supported("rsa-pkcs1-v1_5"));
        assert!(sig_reg.is_supported("custom"));
        assert!(!sig_reg.is_supported("unknown"));

        let bad_hmac = SignatureAlgorithm::Hmac {
            hash: HashAlgo::Sha256,
            secret_ref: SecretRef::new("  "),
            key_encoding: HmacKeyEncoding::PlainText,
        };
        assert_eq!(
            sig_reg.validate_algorithm(&bad_hmac).unwrap_err().code,
            "E-SIG-004"
        );

        let tr_reg = TransformRegistry;
        assert!(tr_reg.is_supported("jsonMinify"));
        assert!(!tr_reg.is_supported("bogus"));

        let bad_ts = TransformStep::FormatTimestamp {
            format: TimestampFormat::Iso8601Offset,
            tz_offset_minutes: 2000,
        };
        assert_eq!(tr_reg.validate_step(&bad_ts).unwrap_err().code, "E-SIG-005");
    }
}
