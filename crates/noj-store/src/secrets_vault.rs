//! Passphrase-encrypted local secret vault (#656).
//!
//! Derives a 32-byte AES-256-GCM key via PBKDF2-HMAC-SHA256 from a user passphrase
//! and random 16-byte salt, sealing all secret entries into an authenticated envelope
//! written atomically to disk. Plaintext secrets are never written to disk.

use std::collections::BTreeMap;
use std::io;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use noj_core::api::secrets::{open_envelope, seal_envelope, EnvelopePayload};
use noj_core::{secret_entry_key, FileSystem, Secret, SecretError, SecretStore, WorkspaceId};
use ring::pbkdf2::{self, PBKDF2_HMAC_SHA256};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use crate::atomic::atomic_write;
use crate::StoreError;

pub const VAULT_FILE_NAME: &str = "secrets-vault.enc.json";
pub const VAULT_VERSION: u8 = 1;
pub const VAULT_KDF: &str = "pbkdf2-hmac-sha256";
pub const DEFAULT_PBKDF2_ITERATIONS: u32 = 100_000;

const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const VAULT_AAD: &[u8] = b"noj-test:passphrase-vault:v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VaultFile {
    version: u8,
    kdf: String,
    iterations: u32,
    salt_b64: String,
    envelope: EnvelopePayload,
}

struct UnlockedVault {
    key: [u8; 32],
    salt: [u8; SALT_LEN],
    iterations: u32,
    entries: BTreeMap<String, String>,
}

impl Drop for UnlockedVault {
    fn drop(&mut self) {
        self.key.fill(0);
    }
}

/// Derives a 32-byte key from `passphrase` and `salt` using PBKDF2-HMAC-SHA256.
pub(crate) fn derive_key_pbkdf2(
    passphrase: &str,
    salt: &[u8],
    iterations: u32,
) -> Result<[u8; 32], StoreError> {
    if passphrase.is_empty() {
        return Err(StoreError::InvalidArgument(
            "passphrase must not be empty".into(),
        ));
    }
    let iter = NonZeroU32::new(iterations).ok_or_else(|| {
        StoreError::InvalidArgument("PBKDF2 iterations must be greater than 0".into())
    })?;
    let mut key = [0u8; 32];
    pbkdf2::derive(
        PBKDF2_HMAC_SHA256,
        iter,
        salt,
        passphrase.as_bytes(),
        &mut key,
    );
    Ok(key)
}

pub(crate) fn random_bytes<const N: usize>() -> Result<[u8; N], StoreError> {
    let rng = SystemRandom::new();
    let mut buf = [0u8; N];
    rng.fill(&mut buf)
        .map_err(|_| StoreError::SecretStoreUnavailable {
            reason: "system CSPRNG failed to generate random bytes".into(),
        })?;
    Ok(buf)
}

/// Passphrase-protected local encrypted vault implementing `noj_core::SecretStore`.
pub struct PassphraseVaultStore {
    fs: Arc<dyn FileSystem>,
    path: PathBuf,
    iterations: u32,
    state: Mutex<Option<UnlockedVault>>,
}

impl PassphraseVaultStore {
    /// Creates a locked vault store backed by `path` using `DEFAULT_PBKDF2_ITERATIONS`.
    pub fn new(fs: Arc<dyn FileSystem>, path: impl Into<PathBuf>) -> Self {
        Self::with_iterations(fs, path, DEFAULT_PBKDF2_ITERATIONS)
    }

    /// Creates a locked vault store with a custom PBKDF2 iteration count (useful for fast tests).
    pub fn with_iterations(
        fs: Arc<dyn FileSystem>,
        path: impl Into<PathBuf>,
        iterations: u32,
    ) -> Self {
        Self {
            fs,
            path: path.into(),
            iterations,
            state: Mutex::new(None),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns `true` when the vault is currently unlocked in memory.
    pub fn is_unlocked(&self) -> bool {
        self.state.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    /// Locks the vault and zeroes the derived key in memory.
    pub fn lock(&self) {
        if let Ok(mut guard) = self.state.lock() {
            *guard = None;
        }
    }

    /// Unlocks an existing vault with `passphrase`, or initializes a new encrypted vault file
    /// if none exists yet. Rejects an incorrect passphrase cleanly.
    pub fn unlock(&self, passphrase: &str) -> Result<(), StoreError> {
        if passphrase.is_empty() {
            return Err(StoreError::InvalidArgument(
                "passphrase must not be empty".into(),
            ));
        }

        match self.fs.read(&self.path) {
            Ok(bytes) => {
                let vf: VaultFile =
                    serde_json::from_slice(&bytes).map_err(|e| StoreError::Corrupt {
                        path: self.path.clone(),
                        message: format!("invalid vault JSON: {e}"),
                    })?;
                if vf.version != VAULT_VERSION {
                    return Err(StoreError::UnsupportedSchemaVersion {
                        path: self.path.to_string_lossy().into_owned(),
                        found: u32::from(vf.version),
                        supported: u32::from(VAULT_VERSION),
                    });
                }
                if vf.kdf != VAULT_KDF {
                    return Err(StoreError::Corrupt {
                        path: self.path.clone(),
                        message: format!("unsupported vault KDF: {}", vf.kdf),
                    });
                }
                let salt_vec =
                    BASE64_STANDARD
                        .decode(&vf.salt_b64)
                        .map_err(|e| StoreError::Corrupt {
                            path: self.path.clone(),
                            message: format!("invalid vault salt base64: {e}"),
                        })?;
                let salt: [u8; SALT_LEN] =
                    salt_vec
                        .as_slice()
                        .try_into()
                        .map_err(|_| StoreError::Corrupt {
                            path: self.path.clone(),
                            message: format!("invalid vault salt length: {}", salt_vec.len()),
                        })?;

                let key = derive_key_pbkdf2(passphrase, &salt, vf.iterations)?;
                let plaintext = open_envelope(&key, &vf.envelope, VAULT_AAD).map_err(|_| {
                    StoreError::InvalidArgument(
                        "invalid vault passphrase or corrupted vault".into(),
                    )
                })?;
                let entries: BTreeMap<String, String> = serde_json::from_slice(&plaintext)
                    .map_err(|e| StoreError::Corrupt {
                        path: self.path.clone(),
                        message: format!("invalid decrypted vault payload: {e}"),
                    })?;

                let mut guard =
                    self.state
                        .lock()
                        .map_err(|_| StoreError::SecretStoreUnavailable {
                            reason: "vault lock poisoned".into(),
                        })?;
                *guard = Some(UnlockedVault {
                    key,
                    salt,
                    iterations: vf.iterations,
                    entries,
                });
                Ok(())
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let salt = random_bytes::<SALT_LEN>()?;
                let key = derive_key_pbkdf2(passphrase, &salt, self.iterations)?;
                let unlocked = UnlockedVault {
                    key,
                    salt,
                    iterations: self.iterations,
                    entries: BTreeMap::new(),
                };
                self.persist(&unlocked)?;
                let mut guard =
                    self.state
                        .lock()
                        .map_err(|_| StoreError::SecretStoreUnavailable {
                            reason: "vault lock poisoned".into(),
                        })?;
                *guard = Some(unlocked);
                Ok(())
            }
            Err(e) => Err(StoreError::io(&self.path, e)),
        }
    }

    /// Returns a copy of all currently stored secret entries when unlocked.
    pub fn snapshot(&self) -> Result<BTreeMap<String, String>, StoreError> {
        let guard = self
            .state
            .lock()
            .map_err(|_| StoreError::SecretStoreUnavailable {
                reason: "vault lock poisoned".into(),
            })?;
        let unlocked = guard
            .as_ref()
            .ok_or_else(|| StoreError::SecretStoreUnavailable {
                reason: "passphrase vault is locked".into(),
            })?;
        Ok(unlocked.entries.clone())
    }

    /// Replaces the vault's entries and persists them encrypted (requires unlocked vault).
    pub fn restore_entries(&self, entries: BTreeMap<String, String>) -> Result<(), StoreError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| StoreError::SecretStoreUnavailable {
                reason: "vault lock poisoned".into(),
            })?;
        let unlocked = guard
            .as_mut()
            .ok_or_else(|| StoreError::SecretStoreUnavailable {
                reason: "passphrase vault is locked".into(),
            })?;
        let prev = std::mem::replace(&mut unlocked.entries, entries);
        if let Err(e) = self.persist(unlocked) {
            unlocked.entries = prev;
            return Err(e);
        }
        Ok(())
    }

    fn persist(&self, unlocked: &UnlockedVault) -> Result<(), StoreError> {
        let plaintext = serde_json::to_vec(&unlocked.entries).map_err(|e| {
            StoreError::InvalidArgument(format!("failed to serialize vault map: {e}"))
        })?;
        let nonce = random_bytes::<NONCE_LEN>()?;
        let envelope =
            seal_envelope(&unlocked.key, &nonce, &plaintext, VAULT_AAD).map_err(|e| {
                StoreError::SecretStoreUnavailable {
                    reason: format!("failed to seal vault envelope: {e}"),
                }
            })?;
        let vf = VaultFile {
            version: VAULT_VERSION,
            kdf: VAULT_KDF.to_owned(),
            iterations: unlocked.iterations,
            salt_b64: BASE64_STANDARD.encode(unlocked.salt),
            envelope,
        };
        let bytes = serde_json::to_vec_pretty(&vf).map_err(|e| {
            StoreError::InvalidArgument(format!("failed to serialize vault file: {e}"))
        })?;
        atomic_write(self.fs.as_ref(), &self.path, &bytes)
    }
}

impl SecretStore for PassphraseVaultStore {
    fn get(
        &self,
        workspace_id: &WorkspaceId,
        env: &str,
        name: &str,
    ) -> Result<Option<Secret>, SecretError> {
        let guard = self
            .state
            .lock()
            .map_err(|_| SecretError::Unavailable("vault lock poisoned".into()))?;
        let unlocked = guard
            .as_ref()
            .ok_or_else(|| SecretError::Unavailable("passphrase vault is locked".into()))?;
        let key = secret_entry_key(workspace_id, env, name);
        match unlocked.entries.get(&key) {
            Some(v) => Ok(Some(Secret::new(v.clone())?)),
            None => Ok(None),
        }
    }

    fn set(
        &self,
        workspace_id: &WorkspaceId,
        env: &str,
        name: &str,
        value: &Secret,
    ) -> Result<(), SecretError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| SecretError::Unavailable("vault lock poisoned".into()))?;
        let unlocked = guard
            .as_mut()
            .ok_or_else(|| SecretError::Unavailable("passphrase vault is locked".into()))?;
        let key = secret_entry_key(workspace_id, env, name);
        let prev = unlocked
            .entries
            .insert(key.clone(), value.expose().to_owned());
        if let Err(e) = self.persist(unlocked) {
            match prev {
                Some(old) => {
                    unlocked.entries.insert(key, old);
                }
                None => {
                    unlocked.entries.remove(&key);
                }
            }
            return Err(SecretError::Io(e.to_string()));
        }
        Ok(())
    }

    fn delete(&self, workspace_id: &WorkspaceId, env: &str, name: &str) -> Result<(), SecretError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| SecretError::Unavailable("vault lock poisoned".into()))?;
        let unlocked = guard
            .as_mut()
            .ok_or_else(|| SecretError::Unavailable("passphrase vault is locked".into()))?;
        let key = secret_entry_key(workspace_id, env, name);
        let prev = unlocked.entries.remove(&key);
        if prev.is_some() {
            if let Err(e) = self.persist(unlocked) {
                if let Some(old) = prev {
                    unlocked.entries.insert(key, old);
                }
                return Err(SecretError::Io(e.to_string()));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::StdFileSystem;

    fn ws_id() -> WorkspaceId {
        WorkspaceId::parse("01ARZ3NDEKTSV4RRFFQ69G5FAV").unwrap()
    }

    #[test]
    fn locked_vault_returns_unavailable() {
        let dir = tempfile::tempdir().unwrap();
        let vault = PassphraseVaultStore::with_iterations(
            Arc::new(StdFileSystem),
            dir.path().join(VAULT_FILE_NAME),
            1_000,
        );
        let ws = ws_id();
        let sec = Secret::new("top-secret-token".into()).unwrap();

        assert!(!vault.is_unlocked());
        assert!(matches!(
            vault.get(&ws, "prod", "api_key"),
            Err(SecretError::Unavailable(_))
        ));
        assert!(matches!(
            vault.set(&ws, "prod", "api_key", &sec),
            Err(SecretError::Unavailable(_))
        ));
        assert!(matches!(
            vault.delete(&ws, "prod", "api_key"),
            Err(SecretError::Unavailable(_))
        ));
    }

    #[test]
    fn unlock_set_lock_reopen_and_reject_wrong_passphrase_without_plaintext_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(VAULT_FILE_NAME);
        let ws = ws_id();
        let secret_plain = "super-sensitive-api-key-98765";

        let vault = PassphraseVaultStore::with_iterations(Arc::new(StdFileSystem), &path, 1_000);
        vault.unlock("correct-horse-battery-staple").unwrap();
        assert!(vault.is_unlocked());

        let secret = Secret::new(secret_plain.into()).unwrap();
        vault.set(&ws, "staging", "api_key", &secret).unwrap();

        // Verify disk content NEVER contains plaintext secret or key name
        let on_disk = std::fs::read_to_string(&path).unwrap();
        assert!(!on_disk.contains(secret_plain));
        assert!(!on_disk.contains("api_key"));
        assert!(on_disk.contains("\"kdf\": \"pbkdf2-hmac-sha256\""));

        // Lock and verify Unavailable
        vault.lock();
        assert!(!vault.is_unlocked());
        assert!(matches!(
            vault.get(&ws, "staging", "api_key"),
            Err(SecretError::Unavailable(_))
        ));

        // Reopen with wrong passphrase must fail
        let vault2 = PassphraseVaultStore::with_iterations(Arc::new(StdFileSystem), &path, 1_000);
        assert!(vault2.unlock("wrong-passphrase").is_err());
        assert!(!vault2.is_unlocked());

        // Reopen with right passphrase recovers secret
        vault2.unlock("correct-horse-battery-staple").unwrap();
        let got = vault2.get(&ws, "staging", "api_key").unwrap().unwrap();
        assert_eq!(got.expose(), secret_plain);

        // Delete persists
        vault2.delete(&ws, "staging", "api_key").unwrap();
        assert_eq!(vault2.get(&ws, "staging", "api_key").unwrap(), None);

        let vault3 = PassphraseVaultStore::with_iterations(Arc::new(StdFileSystem), &path, 1_000);
        vault3.unlock("correct-horse-battery-staple").unwrap();
        assert_eq!(vault3.get(&ws, "staging", "api_key").unwrap(), None);
    }
}
