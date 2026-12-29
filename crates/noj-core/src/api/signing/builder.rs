//! End-to-end `CustomSignatureBuilder` executing `sources -> transforms -> signer/hash -> encoding` (`#838`).

use crate::api::signing::assembly::{assemble_signing_string, AssembledSigningString};
use crate::api::signing::keys::ParsedRsaKey;
use crate::api::signing::model::{SignatureAlgorithm, SignatureProfileSpec};
use crate::api::signing::signers::{
    compute_hash, compute_hmac, compute_rsa_pkcs1_v15, decode_hmac_key, encode_signature,
    SigningError,
};
use crate::api::signing::sources::SigningRequestContext;

/// Secret material supplied to `CustomSignatureBuilder::build`.
#[derive(Debug, Clone, Copy)]
pub enum SigningSecretInput<'a> {
    /// Used by keyless `Custom` hash-only profiles.
    None,
    /// Raw secret bytes for `Hmac` or keyed `Custom` profiles.
    HmacSecret(&'a [u8]),
    /// Validated RSA private key for `RsaPkcs1v15` profiles.
    RsaPrivateKey(&'a ParsedRsaKey),
}

/// Complete output of computing a signature for a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputedSignature {
    pub assembled: AssembledSigningString,
    pub raw_signature: Vec<u8>,
    pub encoded_signature: String,
}

/// Executes the full signing pipeline (`sources -> transforms -> signer/hash -> encoding`).
#[derive(Debug, Clone, Copy, Default)]
pub struct CustomSignatureBuilder;

impl CustomSignatureBuilder {
    pub fn build(
        spec: &SignatureProfileSpec,
        ctx: &SigningRequestContext<'_>,
        secret: SigningSecretInput<'_>,
    ) -> Result<ComputedSignature, SigningError> {
        let assembled = assemble_signing_string(spec, ctx)?;
        let msg = assembled.signing_string.as_bytes();

        let raw_signature = match &spec.algorithm {
            SignatureAlgorithm::Hmac {
                hash,
                secret_ref,
                key_encoding,
            } => {
                let raw_secret = match secret {
                    SigningSecretInput::HmacSecret(bytes) if !bytes.is_empty() => bytes,
                    _ => return Err(SigningError::MissingSigningSecret(secret_ref.name.clone())),
                };
                let key = decode_hmac_key(raw_secret, *key_encoding)?;
                compute_hmac(*hash, &key, msg)
            }
            SignatureAlgorithm::RsaPkcs1v15 {
                hash,
                private_key_ref,
            } => {
                let rsa_key = match secret {
                    SigningSecretInput::RsaPrivateKey(k) => k,
                    _ => {
                        return Err(SigningError::MissingSigningSecret(
                            private_key_ref.name.clone(),
                        ))
                    }
                };
                compute_rsa_pkcs1_v15(*hash, rsa_key, msg)?
            }
            SignatureAlgorithm::Custom {
                hash,
                secret_ref,
                key_encoding,
            } => match (hash, secret_ref) {
                (Some(h), Some(sref)) => {
                    let raw_secret = match secret {
                        SigningSecretInput::HmacSecret(bytes) if !bytes.is_empty() => bytes,
                        _ => return Err(SigningError::MissingSigningSecret(sref.name.clone())),
                    };
                    let key = decode_hmac_key(raw_secret, *key_encoding)?;
                    compute_hmac(*h, &key, msg)
                }
                (Some(h), None) => compute_hash(*h, msg),
                (None, _) => msg.to_vec(),
            },
        };

        let encoded_signature = encode_signature(&raw_signature, spec.output_encoding);
        Ok(ComputedSignature {
            assembled,
            raw_signature,
            encoded_signature,
        })
    }
}
