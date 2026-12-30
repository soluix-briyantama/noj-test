//! Pure domain signature generation engine (`E29`): models, registries,
//! component sources/transforms, HMAC & RSA PKCS#1 v1.5 signers, PEM key parser,
//! lossless body placement, and built-in Bank Indonesia SNAP templates.

pub mod aes_cbc;
pub mod assembly;
pub mod builder;
pub mod keys;
pub mod md5;
pub mod model;
pub mod placement;
pub mod signers;
pub mod sources;
pub mod templates;
pub mod timestamp_nonce;
pub mod transforms;

pub use assembly::{assemble_signing_string, AssembledSigningString, ResolvedComponentValue};
pub use builder::{ComputedSignature, CustomSignatureBuilder, SigningSecretInput};
pub use keys::{parse_rsa_private_key_pem, KeyFormat, KeyParseError, ParsedRsaKey};
pub use model::{
    ComponentSource, HashAlgo, HmacKeyEncoding, NonceConfig, NonceFormat, RsaHashAlgo,
    SignatureAlgorithm, SignatureAttachment, SignatureEncoding, SignaturePlacement,
    SignatureProfileFile, SignatureProfileSpec, SigningComponent, TimestampConfig, TimestampFormat,
    TrailingNewline, TransformStep, UrlEncodeMode, SIGNATURE_PROFILE_SCHEMA_VERSION,
};
pub use placement::{apply_placements, prepare_body_for_signing, PlacementTarget};
pub use signers::{
    compute_hash, compute_hmac, compute_rsa_pkcs1_v15, decode_hmac_key, encode_signature,
    extract_rsa_public_key_der, verify_rsa_pkcs1_v15, SigningError,
};
pub use sources::{resolve_source, SigningRequestContext};
pub use templates::{built_in_signature_templates, find_signature_template, SignatureTemplate};
pub use timestamp_nonce::{format_timestamp, generate_nonce, timestamp_from_clock};
pub use transforms::{apply_transform, apply_transforms, TransformError};

/// Validates a `SignatureAlgorithm` configuration.
pub fn validate_algorithm(alg: &SignatureAlgorithm) -> Result<(), String> {
    match alg {
        SignatureAlgorithm::Hmac { secret_ref, .. } if secret_ref.name.trim().is_empty() => {
            Err("HMAC algorithm requires a non-empty secret reference name".to_owned())
        }
        SignatureAlgorithm::RsaPkcs1v15 {
            private_key_ref, ..
        } if private_key_ref.name.trim().is_empty() => Err(
            "RSA PKCS#1 v1.5 algorithm requires a non-empty private key reference name".to_owned(),
        ),
        SignatureAlgorithm::Custom {
            secret_ref: Some(r),
            ..
        } if r.name.trim().is_empty() => {
            Err("Custom algorithm secret reference name must not be empty".to_owned())
        }
        _ => Ok(()),
    }
}

/// Validates a `TransformStep` configuration.
pub fn validate_transform_step(step: &TransformStep) -> Result<(), String> {
    if let TransformStep::FormatTimestamp {
        tz_offset_minutes, ..
    } = step
    {
        if !(-1439..=1439).contains(tz_offset_minutes) {
            return Err(format!(
                "timezone offset {tz_offset_minutes} minutes is outside -1439..=1439"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::api::secrets::SecretRef;

    #[test]
    fn validates_algorithms_and_transform_steps() {
        let bad_hmac = SignatureAlgorithm::Hmac {
            hash: HashAlgo::Sha256,
            secret_ref: SecretRef::new("  "),
            key_encoding: HmacKeyEncoding::PlainText,
        };
        assert!(validate_algorithm(&bad_hmac).is_err());

        let bad_ts = TransformStep::FormatTimestamp {
            format: TimestampFormat::Iso8601Offset,
            tz_offset_minutes: 2000,
        };
        assert!(validate_transform_step(&bad_ts).is_err());
    }
}
