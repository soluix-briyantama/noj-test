//! Cryptographic signing, hashing, verification, and signature encoding (`#837`, `#838`).

use base64::engine::general_purpose::{STANDARD as BASE64_STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use ring::digest::{digest, SHA1_FOR_LEGACY_USE_ONLY, SHA256, SHA384, SHA512};
use ring::hmac;
use ring::rand::SystemRandom;
use ring::signature::{
    KeyPair, RsaKeyPair, UnparsedPublicKey, RSA_PKCS1_2048_8192_SHA256, RSA_PKCS1_2048_8192_SHA384,
    RSA_PKCS1_2048_8192_SHA512, RSA_PKCS1_SHA256, RSA_PKCS1_SHA384, RSA_PKCS1_SHA512,
};
use thiserror::Error;
use zeroize::Zeroizing;

use crate::api::signing::keys::{KeyFormat, KeyParseError, ParsedRsaKey};
use crate::api::signing::md5::{hmac_md5, md5};
use crate::api::signing::model::{HashAlgo, HmacKeyEncoding, RsaHashAlgo, SignatureEncoding};
use crate::api::signing::transforms::{hex_encode, TransformError};

/// Errors produced during signing key decoding, signing execution, or placement.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SigningError {
    #[error("{0}")]
    KeyParse(#[from] KeyParseError),
    #[error("missing signing secret or private key: {0}")]
    MissingSigningSecret(String),
    #[error("signing transform failed: {0}")]
    TransformFailed(#[from] TransformError),
    #[error("HMAC secret is not valid Base64")]
    InvalidBase64Key,
    #[error("RSA PKCS#1 v1.5 signing failed")]
    RsaSignFailed,
    #[error("body signature placement requires valid JSON object: {0}")]
    BodyPlacementInvalidJson(String),
}

impl SigningError {
    /// Returns the canonical `E-SIG-*` error code for this failure.
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::KeyParse(KeyParseError::InvalidPem) | Self::RsaSignFailed => "E-SIG-001",
            Self::KeyParse(KeyParseError::WrongPassphrase) => "E-SIG-002",
            Self::KeyParse(KeyParseError::UnsupportedKeyType) => "E-SIG-003",
            Self::MissingSigningSecret(_) => "E-SIG-004",
            Self::TransformFailed(_) | Self::InvalidBase64Key => "E-SIG-005",
            Self::BodyPlacementInvalidJson(_) => "E-SIG-006",
        }
    }
}

/// Computes a raw cryptographic digest for `algo`.
pub fn compute_hash(algo: HashAlgo, data: &[u8]) -> Vec<u8> {
    match algo {
        HashAlgo::Md5 => md5(data).to_vec(),
        HashAlgo::Sha1 => digest(&SHA1_FOR_LEGACY_USE_ONLY, data).as_ref().to_vec(),
        HashAlgo::Sha256 => digest(&SHA256, data).as_ref().to_vec(),
        HashAlgo::Sha384 => digest(&SHA384, data).as_ref().to_vec(),
        HashAlgo::Sha512 => digest(&SHA512, data).as_ref().to_vec(),
    }
}

/// Decodes raw HMAC secret bytes according to `encoding`.
pub fn decode_hmac_key(
    secret: &[u8],
    encoding: HmacKeyEncoding,
) -> Result<Zeroizing<Vec<u8>>, SigningError> {
    match encoding {
        HmacKeyEncoding::PlainText => Ok(Zeroizing::new(secret.to_vec())),
        HmacKeyEncoding::Base64Decoded => {
            let trimmed = std::str::from_utf8(secret)
                .map_err(|_| SigningError::InvalidBase64Key)?
                .trim();
            let decoded = BASE64_STANDARD
                .decode(trimmed.as_bytes())
                .map_err(|_| SigningError::InvalidBase64Key)?;
            Ok(Zeroizing::new(decoded))
        }
    }
}

/// Computes an HMAC tag for `message` using `algo` and `key_bytes`.
pub fn compute_hmac(algo: HashAlgo, key_bytes: &[u8], message: &[u8]) -> Vec<u8> {
    match algo {
        HashAlgo::Md5 => hmac_md5(key_bytes, message).to_vec(),
        HashAlgo::Sha1 => {
            let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, key_bytes);
            hmac::sign(&key, message).as_ref().to_vec()
        }
        HashAlgo::Sha256 => {
            let key = hmac::Key::new(hmac::HMAC_SHA256, key_bytes);
            hmac::sign(&key, message).as_ref().to_vec()
        }
        HashAlgo::Sha384 => {
            let key = hmac::Key::new(hmac::HMAC_SHA384, key_bytes);
            hmac::sign(&key, message).as_ref().to_vec()
        }
        HashAlgo::Sha512 => {
            let key = hmac::Key::new(hmac::HMAC_SHA512, key_bytes);
            hmac::sign(&key, message).as_ref().to_vec()
        }
    }
}

fn load_rsa_key_pair(key: &ParsedRsaKey) -> Result<RsaKeyPair, SigningError> {
    match key.format() {
        KeyFormat::Pkcs1 => {
            RsaKeyPair::from_der(key.der()).map_err(|_| SigningError::RsaSignFailed)
        }
        KeyFormat::Pkcs8 => {
            RsaKeyPair::from_pkcs8(key.der()).map_err(|_| SigningError::RsaSignFailed)
        }
    }
}

/// Signs `message` with RSA PKCS#1 v1.5 using `algo` and a validated `ParsedRsaKey`.
pub fn compute_rsa_pkcs1_v15(
    algo: RsaHashAlgo,
    key: &ParsedRsaKey,
    message: &[u8],
) -> Result<Vec<u8>, SigningError> {
    let key_pair = load_rsa_key_pair(key)?;
    let padding = match algo {
        RsaHashAlgo::Sha256 => &RSA_PKCS1_SHA256,
        RsaHashAlgo::Sha384 => &RSA_PKCS1_SHA384,
        RsaHashAlgo::Sha512 => &RSA_PKCS1_SHA512,
    };
    let rng = SystemRandom::new();
    let mut sig = vec![0u8; key_pair.public().modulus_len()];
    key_pair
        .sign(padding, &rng, message, &mut sig)
        .map_err(|_| SigningError::RsaSignFailed)?;
    Ok(sig)
}

/// Extracts the PKCS#1 RSAPublicKey DER bytes from a validated `ParsedRsaKey`.
pub fn extract_rsa_public_key_der(key: &ParsedRsaKey) -> Result<Vec<u8>, SigningError> {
    let key_pair = load_rsa_key_pair(key)?;
    Ok(key_pair.public_key().as_ref().to_vec())
}

/// Verifies an RSA PKCS#1 v1.5 `signature` over `message` against `public_key_der` (PKCS#1 DER).
pub fn verify_rsa_pkcs1_v15(
    algo: RsaHashAlgo,
    public_key_der: &[u8],
    message: &[u8],
    signature: &[u8],
) -> bool {
    let alg = match algo {
        RsaHashAlgo::Sha256 => &RSA_PKCS1_2048_8192_SHA256,
        RsaHashAlgo::Sha384 => &RSA_PKCS1_2048_8192_SHA384,
        RsaHashAlgo::Sha512 => &RSA_PKCS1_2048_8192_SHA512,
    };
    UnparsedPublicKey::new(alg, public_key_der)
        .verify(message, signature)
        .is_ok()
}

/// Encodes raw signature bytes into the configured text representation.
pub fn encode_signature(bytes: &[u8], encoding: SignatureEncoding) -> String {
    match encoding {
        SignatureEncoding::HexLower => hex_encode(bytes, false),
        SignatureEncoding::HexUpper => hex_encode(bytes, true),
        SignatureEncoding::Base64 => BASE64_STANDARD.encode(bytes),
        SignatureEncoding::Base64Url => URL_SAFE_NO_PAD.encode(bytes),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn rfc_2202_hmac_sha1_and_md5_vectors() {
        // RFC 2202 Case 1 (SHA-1)
        assert_eq!(
            encode_signature(
                &compute_hmac(HashAlgo::Sha1, &[0x0b; 20], b"Hi There"),
                SignatureEncoding::HexLower
            ),
            "b617318655057264e28bc0b6fb378c8ef146be00"
        );
        // RFC 2202 Case 2 (SHA-1)
        assert_eq!(
            encode_signature(
                &compute_hmac(HashAlgo::Sha1, b"Jefe", b"what do ya want for nothing?"),
                SignatureEncoding::HexLower
            ),
            "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"
        );
        // RFC 2202 Case 2 (MD5)
        assert_eq!(
            encode_signature(
                &compute_hmac(HashAlgo::Md5, b"Jefe", b"what do ya want for nothing?"),
                SignatureEncoding::HexLower
            ),
            "750c783e6ab0b503eaa86e310a5db738"
        );
    }

    #[test]
    fn rfc_4231_hmac_sha256_sha384_sha512_cases_1_and_2() {
        // Case 1: key = 0x0b * 20, data = "Hi There"
        assert_eq!(
            encode_signature(
                &compute_hmac(HashAlgo::Sha256, &[0x0b; 20], b"Hi There"),
                SignatureEncoding::HexLower
            ),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        assert_eq!(
            encode_signature(
                &compute_hmac(HashAlgo::Sha384, &[0x0b; 20], b"Hi There"),
                SignatureEncoding::HexLower
            ),
            "afd03944d84895626b0825f4ab46907f15f9dadbe4101ec682aa034c7cebc59cfaea9ea9076ede7f4af152e8b2fa9cb6"
        );
        assert_eq!(
            encode_signature(
                &compute_hmac(HashAlgo::Sha512, &[0x0b; 20], b"Hi There"),
                SignatureEncoding::HexLower
            ),
            "87aa7cdea5ef619d4ff0b4241a1d6cb02379f4e2ce4ec2787ad0b30545e17cdedaa833b7d6b8a702038b274eaea3f4e4be9d914eeb61f1702e696c203a126854"
        );

        // Case 2: key = "Jefe", data = "what do ya want for nothing?"
        assert_eq!(
            encode_signature(
                &compute_hmac(HashAlgo::Sha256, b"Jefe", b"what do ya want for nothing?"),
                SignatureEncoding::HexLower
            ),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(
            encode_signature(
                &compute_hmac(HashAlgo::Sha512, b"Jefe", b"what do ya want for nothing?"),
                SignatureEncoding::HexLower
            ),
            "164b7a7bfcf819e2e395fbe73b56e0a387bd64222e831fd610270cd7ea2505549758bf75c05a994a6d034f65f8f0e6fdcaeab1a34d4a6b4b636e070a38bce737"
        );
    }

    #[test]
    fn signature_encodings_work() {
        let bytes = [0xde, 0xad, 0xbe, 0xef];
        assert_eq!(
            encode_signature(&bytes, SignatureEncoding::HexLower),
            "deadbeef"
        );
        assert_eq!(
            encode_signature(&bytes, SignatureEncoding::HexUpper),
            "DEADBEEF"
        );
        assert_eq!(
            encode_signature(&bytes, SignatureEncoding::Base64),
            "3q2+7w=="
        );
        assert_eq!(
            encode_signature(&bytes, SignatureEncoding::Base64Url),
            "3q2-7w"
        );
    }
}
