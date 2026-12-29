//! PEM/PKCS#1/PKCS#8 RSA private key parser with zero key leakage in `Display`/`Debug` (`#848`).

use std::fmt;
use std::num::NonZeroU32;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use ring::digest::{digest, SHA256};
use ring::pbkdf2;
use ring::signature::RsaKeyPair;
use thiserror::Error;
use zeroize::Zeroizing;

use crate::api::signing::aes_cbc::aes_cbc_decrypt_pkcs7;
use crate::api::signing::md5::md5;

/// Binary DER container format of a parsed RSA private key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyFormat {
    Pkcs1,
    Pkcs8,
}

/// Validated RSA private key stored in zeroizing memory.
/// Its `Debug` implementation never emits key bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct ParsedRsaKey {
    der: Zeroizing<Vec<u8>>,
    format: KeyFormat,
}

impl fmt::Debug for ParsedRsaKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ParsedRsaKey")
            .field("format", &self.format)
            .field("der_len", &self.der.len())
            .finish()
    }
}

impl ParsedRsaKey {
    pub fn der(&self) -> &[u8] {
        &self.der
    }

    pub fn format(&self) -> KeyFormat {
        self.format
    }

    /// Returns the lowercase hex SHA-256 fingerprint of the validated DER key bytes.
    pub fn sha256_fingerprint_hex(&self) -> String {
        let d = digest(&SHA256, &self.der);
        let mut out = String::with_capacity(64);
        for &b in d.as_ref() {
            out.push_str(&format!("{b:02x}"));
        }
        out
    }
}

/// Error returned by `parse_rsa_private_key_pem`.
/// Never interpolates input PEM or DER bytes into `Display` or `Debug`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum KeyParseError {
    #[error("invalid PEM private key")]
    InvalidPem,
    #[error("wrong private key passphrase")]
    WrongPassphrase,
    #[error("unsupported private key type or encryption cipher")]
    UnsupportedKeyType,
}

// ASN.1 OID value bytes (without tag/length)
const OID_RSA_ENCRYPTION: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];
const OID_PBES2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0d];
const OID_PBKDF2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0c];
const OID_HMAC_SHA1: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x07];
const OID_HMAC_SHA256: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x09];
const OID_HMAC_SHA384: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x0a];
const OID_HMAC_SHA512: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x0b];
const OID_AES128_CBC: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x01, 0x02];
const OID_AES256_CBC: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x01, 0x2a];

struct PemBlock {
    label: String,
    headers: Vec<(String, String)>,
    der: Zeroizing<Vec<u8>>,
}

fn parse_pem_block(pem: &str) -> Result<PemBlock, KeyParseError> {
    let mut lines = pem.lines().map(str::trim);
    let label = loop {
        let Some(line) = lines.next() else {
            return Err(KeyParseError::InvalidPem);
        };
        if let Some(rest) = line.strip_prefix("-----BEGIN ") {
            if let Some(lbl) = rest.strip_suffix("-----") {
                if !lbl.is_empty() {
                    break lbl.to_owned();
                }
            }
        }
    };
    let end_marker = format!("-----END {label}-----");

    let mut headers = Vec::new();
    let mut b64 = Zeroizing::new(String::new());
    let mut in_headers = true;
    let mut found_end = false;

    for line in lines {
        if line == end_marker {
            found_end = true;
            break;
        }
        if line.is_empty() {
            in_headers = false;
            continue;
        }
        if in_headers && line.contains(':') {
            if let Some((k, v)) = line.split_once(':') {
                headers.push((k.trim().to_ascii_lowercase(), v.trim().to_owned()));
                continue;
            }
        }
        in_headers = false;
        b64.push_str(line);
    }

    if !found_end || b64.is_empty() {
        return Err(KeyParseError::InvalidPem);
    }
    let decoded = BASE64_STANDARD
        .decode(b64.as_bytes())
        .map_err(|_| KeyParseError::InvalidPem)?;
    Ok(PemBlock {
        label,
        headers,
        der: Zeroizing::new(decoded),
    })
}

/// Minimal ASN.1 DER TLV reader.
struct DerReader<'a>(&'a [u8]);

impl<'a> DerReader<'a> {
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn peek_tag(&self) -> Option<u8> {
        self.0.first().copied()
    }

    fn read_tlv(&mut self, expected_tag: u8) -> Result<&'a [u8], KeyParseError> {
        if self.0.len() < 2 {
            return Err(KeyParseError::InvalidPem);
        }
        let tag = self.0[0];
        if tag != expected_tag {
            return Err(KeyParseError::InvalidPem);
        }
        let first_len = self.0[1];
        let (len, header_len) = if first_len & 0x80 == 0 {
            (usize::from(first_len), 2usize)
        } else {
            let num_bytes = usize::from(first_len & 0x7f);
            if num_bytes == 0 || num_bytes > 4 || self.0.len() < 2 + num_bytes {
                return Err(KeyParseError::InvalidPem);
            }
            let mut len = 0usize;
            for &b in &self.0[2..2 + num_bytes] {
                len = (len << 8) | usize::from(b);
            }
            (len, 2 + num_bytes)
        };
        let end = header_len
            .checked_add(len)
            .ok_or(KeyParseError::InvalidPem)?;
        if end > self.0.len() {
            return Err(KeyParseError::InvalidPem);
        }
        let body = &self.0[header_len..end];
        self.0 = &self.0[end..];
        Ok(body)
    }

    fn read_sequence(&mut self) -> Result<DerReader<'a>, KeyParseError> {
        Ok(DerReader(self.read_tlv(0x30)?))
    }

    fn read_oid(&mut self) -> Result<&'a [u8], KeyParseError> {
        self.read_tlv(0x06)
    }

    fn read_octet_string(&mut self) -> Result<&'a [u8], KeyParseError> {
        self.read_tlv(0x04)
    }

    fn read_u32_int(&mut self) -> Result<u32, KeyParseError> {
        let bytes = self.read_tlv(0x02)?;
        if bytes.is_empty() || bytes.len() > 5 || (bytes[0] & 0x80) != 0 {
            return Err(KeyParseError::InvalidPem);
        }
        let mut val = 0u64;
        for &b in bytes {
            val = (val << 8) | u64::from(b);
        }
        u32::try_from(val).map_err(|_| KeyParseError::InvalidPem)
    }
}

fn check_pkcs8_is_rsa(der: &[u8]) -> Result<(), KeyParseError> {
    let mut root = DerReader(der);
    let mut pki = root.read_sequence()?;
    let _version = pki.read_tlv(0x02)?;
    let mut alg_id = pki.read_sequence()?;
    let oid = alg_id.read_oid()?;
    if oid != OID_RSA_ENCRYPTION {
        return Err(KeyParseError::UnsupportedKeyType);
    }
    Ok(())
}

fn evp_bytes_to_key_md5(passphrase: &[u8], salt8: &[u8; 8], key_len: usize) -> Zeroizing<Vec<u8>> {
    let mut derived = Zeroizing::new(Vec::with_capacity(key_len + 16));
    let mut prev: Option<[u8; 16]> = None;
    while derived.len() < key_len {
        let mut buf = Zeroizing::new(Vec::with_capacity(16 + passphrase.len() + 8));
        if let Some(p) = prev {
            buf.extend_from_slice(&p);
        }
        buf.extend_from_slice(passphrase);
        buf.extend_from_slice(salt8);
        let d = md5(&buf);
        derived.extend_from_slice(&d);
        prev = Some(d);
    }
    derived.truncate(key_len);
    derived
}

fn decode_hex_16(hex: &str) -> Result<[u8; 16], KeyParseError> {
    if hex.len() != 32 {
        return Err(KeyParseError::InvalidPem);
    }
    let mut out = [0u8; 16];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)
            .map_err(|_| KeyParseError::InvalidPem)?;
    }
    Ok(out)
}

fn decrypt_traditional_pem(
    headers: &[(String, String)],
    ciphertext: &[u8],
    passphrase: Option<&str>,
) -> Result<ParsedRsaKey, KeyParseError> {
    let dek_info = headers
        .iter()
        .find(|(k, _)| k == "dek-info")
        .map(|(_, v)| v.as_str())
        .ok_or(KeyParseError::InvalidPem)?;
    let (cipher_name, iv_hex) = dek_info.split_once(',').ok_or(KeyParseError::InvalidPem)?;
    let key_len = match cipher_name.trim().to_ascii_uppercase().as_str() {
        "AES-128-CBC" => 16usize,
        "AES-256-CBC" => 32usize,
        _ => return Err(KeyParseError::UnsupportedKeyType),
    };
    let iv = decode_hex_16(iv_hex.trim())?;
    let pass = passphrase.ok_or(KeyParseError::WrongPassphrase)?;
    if pass.is_empty() {
        return Err(KeyParseError::WrongPassphrase);
    }
    let mut salt8 = [0u8; 8];
    salt8.copy_from_slice(&iv[..8]);
    let key = evp_bytes_to_key_md5(pass.as_bytes(), &salt8, key_len);
    let plain =
        aes_cbc_decrypt_pkcs7(&key, &iv, ciphertext).map_err(|_| KeyParseError::WrongPassphrase)?;
    RsaKeyPair::from_der(&plain).map_err(|_| KeyParseError::WrongPassphrase)?;
    Ok(ParsedRsaKey {
        der: plain,
        format: KeyFormat::Pkcs1,
    })
}

fn decrypt_pkcs8_pbes2(
    der: &[u8],
    passphrase: Option<&str>,
) -> Result<ParsedRsaKey, KeyParseError> {
    let mut root = DerReader(der);
    let mut epki = root.read_sequence()?;
    let mut enc_alg = epki.read_sequence()?;
    let enc_oid = enc_alg.read_oid()?;
    if enc_oid != OID_PBES2 {
        return Err(KeyParseError::UnsupportedKeyType);
    }

    let mut pbes2_params = enc_alg.read_sequence()?;
    let mut kdf_alg = pbes2_params.read_sequence()?;
    let kdf_oid = kdf_alg.read_oid()?;
    if kdf_oid != OID_PBKDF2 {
        return Err(KeyParseError::UnsupportedKeyType);
    }

    let mut pbkdf2_params = kdf_alg.read_sequence()?;
    let salt = pbkdf2_params.read_octet_string()?;
    let iterations = pbkdf2_params.read_u32_int()?;
    let nz_iter = NonZeroU32::new(iterations).ok_or(KeyParseError::InvalidPem)?;

    let mut explicit_key_len: Option<usize> = None;
    if pbkdf2_params.peek_tag() == Some(0x02) {
        explicit_key_len = Some(pbkdf2_params.read_u32_int()? as usize);
    }

    let prf_alg = if !pbkdf2_params.is_empty() && pbkdf2_params.peek_tag() == Some(0x30) {
        let mut prf_seq = pbkdf2_params.read_sequence()?;
        let prf_oid = prf_seq.read_oid()?;
        if prf_oid == OID_HMAC_SHA1 {
            pbkdf2::PBKDF2_HMAC_SHA1
        } else if prf_oid == OID_HMAC_SHA256 {
            pbkdf2::PBKDF2_HMAC_SHA256
        } else if prf_oid == OID_HMAC_SHA384 {
            pbkdf2::PBKDF2_HMAC_SHA384
        } else if prf_oid == OID_HMAC_SHA512 {
            pbkdf2::PBKDF2_HMAC_SHA512
        } else {
            return Err(KeyParseError::UnsupportedKeyType);
        }
    } else {
        pbkdf2::PBKDF2_HMAC_SHA1
    };

    let mut cipher_alg = pbes2_params.read_sequence()?;
    let cipher_oid = cipher_alg.read_oid()?;
    let cipher_key_len = if cipher_oid == OID_AES128_CBC {
        16usize
    } else if cipher_oid == OID_AES256_CBC {
        32usize
    } else {
        return Err(KeyParseError::UnsupportedKeyType);
    };
    if let Some(klen) = explicit_key_len {
        if klen != cipher_key_len {
            return Err(KeyParseError::InvalidPem);
        }
    }
    let iv_slice = cipher_alg.read_octet_string()?;
    let iv: [u8; 16] = iv_slice.try_into().map_err(|_| KeyParseError::InvalidPem)?;

    let ciphertext = epki.read_octet_string()?;

    let pass = passphrase.ok_or(KeyParseError::WrongPassphrase)?;
    if pass.is_empty() {
        return Err(KeyParseError::WrongPassphrase);
    }

    let mut derived_key = Zeroizing::new(vec![0u8; cipher_key_len]);
    pbkdf2::derive(prf_alg, nz_iter, salt, pass.as_bytes(), &mut derived_key);

    let plain = aes_cbc_decrypt_pkcs7(&derived_key, &iv, ciphertext)
        .map_err(|_| KeyParseError::WrongPassphrase)?;

    match check_pkcs8_is_rsa(&plain) {
        Ok(()) => {}
        Err(KeyParseError::UnsupportedKeyType) => return Err(KeyParseError::UnsupportedKeyType),
        Err(_) => return Err(KeyParseError::WrongPassphrase),
    }

    RsaKeyPair::from_pkcs8(&plain).map_err(|_| KeyParseError::WrongPassphrase)?;
    Ok(ParsedRsaKey {
        der: plain,
        format: KeyFormat::Pkcs8,
    })
}

/// Parses and validates an RSA private key in PEM format:
/// - Unencrypted PKCS#1 (`BEGIN RSA PRIVATE KEY`)
/// - Unencrypted PKCS#8 (`BEGIN PRIVATE KEY`)
/// - PKCS#8 PBES2 (`BEGIN ENCRYPTED PRIVATE KEY`, PBKDF2-HMAC-SHA1/256/384/512 + AES-128/256-CBC)
/// - Traditional OpenSSL PEM (`Proc-Type: 4,ENCRYPTED`, `DEK-Info: AES-128-CBC|AES-256-CBC,<iv>`)
pub fn parse_rsa_private_key_pem(
    pem: &str,
    passphrase: Option<&str>,
) -> Result<ParsedRsaKey, KeyParseError> {
    let block = parse_pem_block(pem)?;
    match block.label.as_str() {
        "RSA PRIVATE KEY" => {
            let is_encrypted = block
                .headers
                .iter()
                .any(|(k, v)| k == "proc-type" && v.to_ascii_uppercase().contains("ENCRYPTED"));
            if is_encrypted {
                decrypt_traditional_pem(&block.headers, &block.der, passphrase)
            } else {
                RsaKeyPair::from_der(&block.der).map_err(|_| KeyParseError::InvalidPem)?;
                Ok(ParsedRsaKey {
                    der: block.der,
                    format: KeyFormat::Pkcs1,
                })
            }
        }
        "PRIVATE KEY" => {
            check_pkcs8_is_rsa(&block.der)?;
            RsaKeyPair::from_pkcs8(&block.der).map_err(|_| KeyParseError::InvalidPem)?;
            Ok(ParsedRsaKey {
                der: block.der,
                format: KeyFormat::Pkcs8,
            })
        }
        "ENCRYPTED PRIVATE KEY" => decrypt_pkcs8_pbes2(&block.der, passphrase),
        "EC PRIVATE KEY" | "OPENSSH PRIVATE KEY" | "DSA PRIVATE KEY" => {
            Err(KeyParseError::UnsupportedKeyType)
        }
        _ => Err(KeyParseError::InvalidPem),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn invalid_and_unsupported_pem_never_leak_input_in_errors() {
        let secret_marker = "SUPER_SECRET_PEM_MARKER_991";
        let err = parse_rsa_private_key_pem(secret_marker, None).unwrap_err();
        assert_eq!(err, KeyParseError::InvalidPem);
        assert!(!err.to_string().contains(secret_marker));
        assert!(!format!("{err:?}").contains(secret_marker));

        let ec_pem = "-----BEGIN EC PRIVATE KEY-----\nQUFBQQ==\n-----END EC PRIVATE KEY-----";
        let err2 = parse_rsa_private_key_pem(ec_pem, None).unwrap_err();
        assert_eq!(err2, KeyParseError::UnsupportedKeyType);
        assert!(!err2.to_string().contains("QUFBQQ"));
    }
}
