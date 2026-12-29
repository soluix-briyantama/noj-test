//! Passphrase-encrypted secret backup export and restore (#657).

use std::collections::BTreeMap;
use std::path::PathBuf;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use noj_core::api::secrets::{open_envelope, seal_envelope, EnvelopePayload};
use serde::{Deserialize, Serialize};

use crate::secrets_vault::{derive_key_pbkdf2, random_bytes, DEFAULT_PBKDF2_ITERATIONS, VAULT_KDF};
use crate::StoreError;

pub const SECRET_BACKUP_FORMAT: &str = "noj-test-secret-backup";
pub const SECRET_BACKUP_VERSION: u8 = 1;

const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SecretBackupFile {
    format: String,
    version: u8,
    kdf: String,
    iterations: u32,
    salt_b64: String,
    envelope: EnvelopePayload,
}

fn backup_aad(format: &str, version: u8, kdf: &str, iterations: u32, salt_b64: &str) -> Vec<u8> {
    format!("{format}:{version}:{kdf}:{iterations}:{salt_b64}").into_bytes()
}

/// Exports `entries` into a versioned, passphrase-encrypted backup payload
/// using PBKDF2-HMAC-SHA256 + AES-256-GCM.
pub fn export_encrypted_backup(
    entries: &BTreeMap<String, String>,
    passphrase: &str,
) -> Result<Vec<u8>, StoreError> {
    export_encrypted_backup_with_iterations(entries, passphrase, DEFAULT_PBKDF2_ITERATIONS)
}

/// Exports `entries` with an explicit PBKDF2 iteration count (for fast unit tests).
pub fn export_encrypted_backup_with_iterations(
    entries: &BTreeMap<String, String>,
    passphrase: &str,
    iterations: u32,
) -> Result<Vec<u8>, StoreError> {
    let salt = random_bytes::<SALT_LEN>()?;
    let nonce = random_bytes::<NONCE_LEN>()?;
    let key = derive_key_pbkdf2(passphrase, &salt, iterations)?;
    let salt_b64 = BASE64_STANDARD.encode(salt);
    let aad = backup_aad(
        SECRET_BACKUP_FORMAT,
        SECRET_BACKUP_VERSION,
        VAULT_KDF,
        iterations,
        &salt_b64,
    );

    let plaintext = serde_json::to_vec(entries).map_err(|e| {
        StoreError::InvalidArgument(format!("failed to serialize backup entries: {e}"))
    })?;
    let envelope = seal_envelope(&key, &nonce, &plaintext, &aad).map_err(|e| {
        StoreError::SecretStoreUnavailable {
            reason: format!("failed to seal backup envelope: {e}"),
        }
    })?;

    let payload = SecretBackupFile {
        format: SECRET_BACKUP_FORMAT.to_owned(),
        version: SECRET_BACKUP_VERSION,
        kdf: VAULT_KDF.to_owned(),
        iterations,
        salt_b64,
        envelope,
    };
    serde_json::to_vec_pretty(&payload).map_err(|e| {
        StoreError::InvalidArgument(format!("failed to serialize encrypted backup: {e}"))
    })
}

/// Decrypts and authenticates an encrypted secret backup payload.
/// Rejects wrong passphrases, unsupported versions, and any tampered header or ciphertext bytes.
pub fn import_encrypted_backup(
    bytes: &[u8],
    passphrase: &str,
) -> Result<BTreeMap<String, String>, StoreError> {
    if passphrase.is_empty() {
        return Err(StoreError::InvalidArgument(
            "passphrase must not be empty".into(),
        ));
    }
    let backup: SecretBackupFile =
        serde_json::from_slice(bytes).map_err(|e| StoreError::Corrupt {
            path: PathBuf::from("<secret-backup>"),
            message: format!("invalid backup JSON: {e}"),
        })?;
    if backup.format != SECRET_BACKUP_FORMAT {
        return Err(StoreError::Corrupt {
            path: PathBuf::from("<secret-backup>"),
            message: format!("unexpected backup format: {}", backup.format),
        });
    }
    if backup.version != SECRET_BACKUP_VERSION {
        return Err(StoreError::UnsupportedSchemaVersion {
            path: "<secret-backup>".into(),
            found: u32::from(backup.version),
            supported: u32::from(SECRET_BACKUP_VERSION),
        });
    }
    if backup.kdf != VAULT_KDF {
        return Err(StoreError::Corrupt {
            path: PathBuf::from("<secret-backup>"),
            message: format!("unsupported backup KDF: {}", backup.kdf),
        });
    }

    let salt_vec = BASE64_STANDARD
        .decode(&backup.salt_b64)
        .map_err(|e| StoreError::Corrupt {
            path: PathBuf::from("<secret-backup>"),
            message: format!("invalid backup salt base64: {e}"),
        })?;
    if salt_vec.len() != SALT_LEN {
        return Err(StoreError::Corrupt {
            path: PathBuf::from("<secret-backup>"),
            message: format!("invalid backup salt length: {}", salt_vec.len()),
        });
    }

    let key = derive_key_pbkdf2(passphrase, &salt_vec, backup.iterations)?;
    let aad = backup_aad(
        &backup.format,
        backup.version,
        &backup.kdf,
        backup.iterations,
        &backup.salt_b64,
    );
    let plaintext =
        open_envelope(&key, &backup.envelope, &aad).map_err(|_| StoreError::Corrupt {
            path: PathBuf::from("<secret-backup>"),
            message: "decryption failed: wrong passphrase or tampered backup".into(),
        })?;
    serde_json::from_slice(&plaintext).map_err(|e| StoreError::Corrupt {
        path: PathBuf::from("<secret-backup>"),
        message: format!("invalid decrypted backup payload: {e}"),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn sample_entries() -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert(
            "noj-test/ws1/prod/api_key".into(),
            "sk-live-secret-12345".into(),
        );
        map.insert(
            "noj-test/ws1/prod/oauth_secret".into(),
            "oauth-very-secret".into(),
        );
        map
    }

    #[test]
    fn export_import_round_trip_and_no_plaintext() {
        let entries = sample_entries();
        let bytes =
            export_encrypted_backup_with_iterations(&entries, "backup-pass-42", 1_000).unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(!text.contains("sk-live-secret-12345"));
        assert!(!text.contains("oauth-very-secret"));

        let restored = import_encrypted_backup(&bytes, "backup-pass-42").unwrap();
        assert_eq!(restored, entries);
    }

    #[test]
    fn rejects_wrong_passphrase_and_tampered_bytes() {
        let entries = sample_entries();
        let bytes =
            export_encrypted_backup_with_iterations(&entries, "backup-pass-42", 1_000).unwrap();

        // Wrong passphrase
        assert!(import_encrypted_backup(&bytes, "wrong-pass").is_err());

        // Tamper ciphertext byte inside JSON envelope
        let mut val: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let ct = val["envelope"]["ciphertextB64"]
            .as_str()
            .unwrap()
            .to_owned();
        let mut raw = BASE64_STANDARD.decode(&ct).unwrap();
        raw[0] ^= 0xFF;
        val["envelope"]["ciphertextB64"] = serde_json::Value::String(BASE64_STANDARD.encode(&raw));
        let tampered = serde_json::to_vec(&val).unwrap();
        assert!(import_encrypted_backup(&tampered, "backup-pass-42").is_err());

        // Tamper header field (iterations) bound by AAD
        let mut val2: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        val2["iterations"] = serde_json::Value::from(1_001u64);
        let tampered_header = serde_json::to_vec(&val2).unwrap();
        assert!(import_encrypted_backup(&tampered_header, "backup-pass-42").is_err());
    }
}
