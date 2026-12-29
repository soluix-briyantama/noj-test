//! SecretStore implementations: OS keyring, environment variables, chain, and in-memory (E08-S01).
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use noj_core::{secret_entry_key, Secret, SecretError, SecretStore, WorkspaceId};

const KEYRING_SERVICE: &str = "noj-test";
pub const ENV_SECRET_PREFIX: &str = "NOJ_TEST_SECRET_";
/// Max UTF-8 byte length stored inline in a single OS keyring entry (Windows Credential Manager limit guard).
pub const KEYRING_INLINE_LIMIT: usize = 2560;
const CHUNK_MANIFEST_PREFIX: &str = "__noj_chunked__:";

/// Canonical keyring entry key for per-request authentication secrets.
pub fn auth_secret_key(workspace_id: &WorkspaceId, request_id: &str, field: &str) -> String {
    format!("noj-test/{workspace_id}/auth/{request_id}/{field}")
}

trait RawKeyValueBackend {
    fn get_raw(&self, key: &str) -> Result<Option<String>, SecretError>;
    fn set_raw(&self, key: &str, value: &str) -> Result<(), SecretError>;
    fn delete_raw(&self, key: &str) -> Result<(), SecretError>;
}

struct OsKeyringBackend;

impl RawKeyValueBackend for OsKeyringBackend {
    fn get_raw(&self, key: &str) -> Result<Option<String>, SecretError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, key).map_err(map_keyring_err)?;
        match entry.get_password() {
            Ok(pw) => Ok(Some(pw)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(map_keyring_err(e)),
        }
    }

    fn set_raw(&self, key: &str, value: &str) -> Result<(), SecretError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, key).map_err(map_keyring_err)?;
        entry.set_password(value).map_err(map_keyring_err)
    }

    fn delete_raw(&self, key: &str) -> Result<(), SecretError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, key).map_err(map_keyring_err)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(map_keyring_err(e)),
        }
    }
}

fn split_utf8_chunks(s: &str, max_bytes: usize) -> Vec<&str> {
    let mut chunks = Vec::new();
    let mut start = 0;
    while start < s.len() {
        let mut end = (start + max_bytes).min(s.len());
        while end > start && !s.is_char_boundary(end) {
            end -= 1;
        }
        chunks.push(&s[start..end]);
        start = end;
    }
    chunks
}

fn parse_chunk_count(raw: &str) -> Option<usize> {
    raw.strip_prefix(CHUNK_MANIFEST_PREFIX)
        .and_then(|n| n.parse::<usize>().ok())
}

fn chunk_key(base_key: &str, idx: usize) -> String {
    format!("{base_key}#chunk{idx}")
}

fn chunked_get<B: RawKeyValueBackend>(
    backend: &B,
    key: &str,
) -> Result<Option<Secret>, SecretError> {
    let Some(raw) = backend.get_raw(key)? else {
        return Ok(None);
    };
    if let Some(count) = parse_chunk_count(&raw) {
        let mut assembled = String::new();
        for idx in 0..count {
            let ck = chunk_key(key, idx);
            let Some(part) = backend.get_raw(&ck)? else {
                return Err(SecretError::Io(format!("missing secret chunk {ck}")));
            };
            assembled.push_str(&part);
        }
        Ok(Some(Secret::new(assembled)?))
    } else {
        Ok(Some(Secret::new(raw)?))
    }
}

fn chunked_delete<B: RawKeyValueBackend>(backend: &B, key: &str) -> Result<(), SecretError> {
    if let Some(raw) = backend.get_raw(key)? {
        if let Some(count) = parse_chunk_count(&raw) {
            for idx in 0..count {
                backend.delete_raw(&chunk_key(key, idx))?;
            }
        }
    }
    backend.delete_raw(key)
}

fn chunked_set<B: RawKeyValueBackend>(
    backend: &B,
    key: &str,
    value: &Secret,
) -> Result<(), SecretError> {
    // Clean up any previous chunk entries if overwriting a chunked secret.
    if let Some(existing) = backend.get_raw(key)? {
        if let Some(old_count) = parse_chunk_count(&existing) {
            for idx in 0..old_count {
                backend.delete_raw(&chunk_key(key, idx))?;
            }
        }
    }
    let raw = value.expose();
    if raw.len() <= KEYRING_INLINE_LIMIT {
        return backend.set_raw(key, raw);
    }
    let chunks = split_utf8_chunks(raw, KEYRING_INLINE_LIMIT);
    for (idx, chunk) in chunks.iter().enumerate() {
        backend.set_raw(&chunk_key(key, idx), chunk)?;
    }
    backend.set_raw(key, &format!("{CHUNK_MANIFEST_PREFIX}{}", chunks.len()))
}

/// OS-backed credential store using `keyring` (Windows Credential Manager / macOS Keychain / Linux Secret Service).
/// Values larger than `KEYRING_INLINE_LIMIT` bytes are transparently chunked across indexed entries.
#[derive(Debug, Default)]
pub struct KeyringSecretStore;

impl KeyringSecretStore {
    pub fn new() -> Self {
        Self
    }

    pub fn get_by_key(&self, key: &str) -> Result<Option<Secret>, SecretError> {
        chunked_get(&OsKeyringBackend, key)
    }

    pub fn set_by_key(&self, key: &str, value: &Secret) -> Result<(), SecretError> {
        chunked_set(&OsKeyringBackend, key, value)
    }

    pub fn delete_by_key(&self, key: &str) -> Result<(), SecretError> {
        chunked_delete(&OsKeyringBackend, key)
    }
}

fn map_keyring_err(e: keyring::Error) -> SecretError {
    match e {
        keyring::Error::NoStorageAccess(inner) => SecretError::Unavailable(inner.to_string()),
        keyring::Error::PlatformFailure(inner) => SecretError::Unavailable(inner.to_string()),
        other => SecretError::Io(other.to_string()),
    }
}

impl SecretStore for KeyringSecretStore {
    fn get(
        &self,
        workspace_id: &WorkspaceId,
        env: &str,
        name: &str,
    ) -> Result<Option<Secret>, SecretError> {
        let key = secret_entry_key(workspace_id, env, name);
        self.get_by_key(&key)
    }

    fn set(
        &self,
        workspace_id: &WorkspaceId,
        env: &str,
        name: &str,
        value: &Secret,
    ) -> Result<(), SecretError> {
        let key = secret_entry_key(workspace_id, env, name);
        self.set_by_key(&key, value)
    }

    fn delete(&self, workspace_id: &WorkspaceId, env: &str, name: &str) -> Result<(), SecretError> {
        let key = secret_entry_key(workspace_id, env, name);
        self.delete_by_key(&key)
    }
}

/// Read-only secret store populated from `NOJ_TEST_SECRET_<UPPER_NAME>` environment variables.
#[derive(Debug, Default, Clone)]
pub struct EnvSecretStore {
    values: BTreeMap<String, Secret>,
}

impl EnvSecretStore {
    /// Captures all valid `NOJ_TEST_SECRET_*` variables from the current process environment.
    pub fn from_process_env() -> Self {
        let mut values = BTreeMap::new();
        for (k, v) in std::env::vars() {
            if let Some(rest) = k.strip_prefix(ENV_SECRET_PREFIX) {
                if !rest.is_empty() {
                    if let Ok(secret) = Secret::new(v) {
                        values.insert(rest.to_ascii_uppercase(), secret);
                    }
                }
            }
        }
        Self { values }
    }

    /// Deterministic constructor for tests and CLI harnesses.
    pub fn from_map<I, K, V>(iter: I) -> Result<Self, SecretError>
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        let mut values = BTreeMap::new();
        for (k, v) in iter {
            let key = k.into();
            let stripped = key.strip_prefix(ENV_SECRET_PREFIX).unwrap_or(&key);
            values.insert(stripped.to_ascii_uppercase(), Secret::new(v.into())?);
        }
        Ok(Self { values })
    }
}

impl SecretStore for EnvSecretStore {
    fn get(
        &self,
        _workspace_id: &WorkspaceId,
        _env: &str,
        name: &str,
    ) -> Result<Option<Secret>, SecretError> {
        Ok(self.values.get(&name.to_ascii_uppercase()).cloned())
    }

    fn set(
        &self,
        _workspace_id: &WorkspaceId,
        _env: &str,
        _name: &str,
        _value: &Secret,
    ) -> Result<(), SecretError> {
        Err(SecretError::Unavailable(
            "environment secret store is read-only".into(),
        ))
    }

    fn delete(
        &self,
        _workspace_id: &WorkspaceId,
        _env: &str,
        _name: &str,
    ) -> Result<(), SecretError> {
        Err(SecretError::Unavailable(
            "environment secret store is read-only".into(),
        ))
    }
}

/// Layered store: `get` returns the first `Ok(Some(_))`, falling through on `None` or `Unavailable`;
/// `set` and `delete` target the primary store (`stores[0]`).
pub struct ChainSecretStore {
    stores: Vec<Arc<dyn SecretStore>>,
}

impl ChainSecretStore {
    pub fn new(stores: Vec<Arc<dyn SecretStore>>) -> Self {
        Self { stores }
    }
}

impl SecretStore for ChainSecretStore {
    fn get(
        &self,
        workspace_id: &WorkspaceId,
        env: &str,
        name: &str,
    ) -> Result<Option<Secret>, SecretError> {
        let mut last_unavail: Option<SecretError> = None;
        for store in &self.stores {
            match store.get(workspace_id, env, name) {
                Ok(Some(s)) => return Ok(Some(s)),
                Ok(None) => {}
                Err(e @ SecretError::Unavailable(_)) => last_unavail = Some(e),
                Err(e) => return Err(e),
            }
        }
        if let Some(e) = last_unavail {
            // If every store failed with Unavailable, surface it; otherwise None.
            if self.stores.len() == 1 {
                return Err(e);
            }
        }
        Ok(None)
    }

    fn set(
        &self,
        workspace_id: &WorkspaceId,
        env: &str,
        name: &str,
        value: &Secret,
    ) -> Result<(), SecretError> {
        let primary = self
            .stores
            .first()
            .ok_or_else(|| SecretError::Unavailable("no secret store configured".into()))?;
        primary.set(workspace_id, env, name, value)
    }

    fn delete(&self, workspace_id: &WorkspaceId, env: &str, name: &str) -> Result<(), SecretError> {
        let primary = self
            .stores
            .first()
            .ok_or_else(|| SecretError::Unavailable("no secret store configured".into()))?;
        primary.delete(workspace_id, env, name)
    }
}

/// In-memory secret store for tests and headless harnesses.
#[derive(Debug, Default)]
pub struct MemorySecretStore {
    entries: Mutex<BTreeMap<String, Secret>>,
}

impl MemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for MemorySecretStore {
    fn get(
        &self,
        workspace_id: &WorkspaceId,
        env: &str,
        name: &str,
    ) -> Result<Option<Secret>, SecretError> {
        let key = secret_entry_key(workspace_id, env, name);
        let guard = self
            .entries
            .lock()
            .map_err(|_| SecretError::Io("secret store mutex poisoned".into()))?;
        Ok(guard.get(&key).cloned())
    }

    fn set(
        &self,
        workspace_id: &WorkspaceId,
        env: &str,
        name: &str,
        value: &Secret,
    ) -> Result<(), SecretError> {
        let key = secret_entry_key(workspace_id, env, name);
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| SecretError::Io("secret store mutex poisoned".into()))?;
        guard.insert(key, value.clone());
        Ok(())
    }

    fn delete(&self, workspace_id: &WorkspaceId, env: &str, name: &str) -> Result<(), SecretError> {
        let key = secret_entry_key(workspace_id, env, name);
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| SecretError::Io("secret store mutex poisoned".into()))?;
        guard.remove(&key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use noj_core::DEFAULT_SECRET_ENV;

    fn ws() -> WorkspaceId {
        WorkspaceId::parse("01ARZ3NDEKTSV4RRFFQ69G5FAV").unwrap()
    }

    #[test]
    fn memory_store_roundtrip() {
        let store = MemorySecretStore::new();
        let w = ws();
        assert!(!store.exists(&w, DEFAULT_SECRET_ENV, "pass").unwrap());
        let sec = Secret::new("S3cr3t!Pass".into()).unwrap();
        store.set(&w, DEFAULT_SECRET_ENV, "pass", &sec).unwrap();
        assert!(store.exists(&w, DEFAULT_SECRET_ENV, "pass").unwrap());
        assert_eq!(
            store
                .get(&w, DEFAULT_SECRET_ENV, "pass")
                .unwrap()
                .unwrap()
                .expose(),
            "S3cr3t!Pass"
        );
        store.delete(&w, DEFAULT_SECRET_ENV, "pass").unwrap();
        assert!(!store.exists(&w, DEFAULT_SECRET_ENV, "pass").unwrap());
    }

    #[test]
    fn env_store_maps_case_insensitively_and_is_read_only() {
        let store =
            EnvSecretStore::from_map([("NOJ_TEST_SECRET_ADMIN_PASS", "Abcd!1234")]).unwrap();
        let w = ws();
        assert_eq!(
            store
                .get(&w, DEFAULT_SECRET_ENV, "admin_pass")
                .unwrap()
                .unwrap()
                .expose(),
            "Abcd!1234"
        );
        assert!(store
            .set(
                &w,
                DEFAULT_SECRET_ENV,
                "admin_pass",
                &Secret::new("xxxx".into()).unwrap()
            )
            .is_err());
    }

    #[test]
    fn chain_falls_through_to_env() {
        let mem = Arc::new(MemorySecretStore::new());
        let env = Arc::new(EnvSecretStore::from_map([("ADMIN_PASS", "EnvSecret1")]).unwrap());
        let chain = ChainSecretStore::new(vec![mem.clone(), env]);
        let w = ws();
        assert_eq!(
            chain
                .get(&w, DEFAULT_SECRET_ENV, "admin_pass")
                .unwrap()
                .unwrap()
                .expose(),
            "EnvSecret1"
        );
        chain
            .set(
                &w,
                DEFAULT_SECRET_ENV,
                "admin_pass",
                &Secret::new("MemSecret2".into()).unwrap(),
            )
            .unwrap();
        assert_eq!(
            chain
                .get(&w, DEFAULT_SECRET_ENV, "admin_pass")
                .unwrap()
                .unwrap()
                .expose(),
            "MemSecret2"
        );
    }

    #[derive(Default)]
    struct MapBackend {
        map: Mutex<BTreeMap<String, String>>,
    }

    impl RawKeyValueBackend for MapBackend {
        fn get_raw(&self, key: &str) -> Result<Option<String>, SecretError> {
            Ok(self.map.lock().unwrap().get(key).cloned())
        }
        fn set_raw(&self, key: &str, value: &str) -> Result<(), SecretError> {
            self.map
                .lock()
                .unwrap()
                .insert(key.to_owned(), value.to_owned());
            Ok(())
        }
        fn delete_raw(&self, key: &str) -> Result<(), SecretError> {
            self.map.lock().unwrap().remove(key);
            Ok(())
        }
    }

    #[test]
    fn auth_secret_key_format() {
        let w = ws();
        let k = auth_secret_key(&w, "req_42", "bearer_token");
        assert_eq!(k, format!("noj-test/{w}/auth/req_42/bearer_token"));
    }

    #[test]
    fn chunked_secret_round_trip_overwrite_and_delete() {
        let backend = MapBackend::default();
        let key = auth_secret_key(&ws(), "req_1", "private_key");

        // Large secret > KEYRING_INLINE_LIMIT with a 2-byte UTF-8 char straddling the 2560B boundary.
        let large = format!(
            "{}é{}",
            "a".repeat(KEYRING_INLINE_LIMIT - 1),
            "b".repeat(KEYRING_INLINE_LIMIT)
        );
        let secret = Secret::new(large.clone()).unwrap();
        chunked_set(&backend, &key, &secret).unwrap();

        let map = backend.map.lock().unwrap();
        assert_eq!(map.get(&key).map(String::as_str), Some("__noj_chunked__:3"));
        assert!(map.values().all(|v| v.len() <= KEYRING_INLINE_LIMIT));
        drop(map);

        let loaded = chunked_get(&backend, &key).unwrap().unwrap();
        assert_eq!(loaded.expose(), large);

        // Overwrite with small secret cleans up old chunks.
        let small = Secret::new("short-secret-123".into()).unwrap();
        chunked_set(&backend, &key, &small).unwrap();
        {
            let map = backend.map.lock().unwrap();
            assert_eq!(map.len(), 1);
            assert_eq!(map.get(&key).map(String::as_str), Some("short-secret-123"));
        }
        assert_eq!(
            chunked_get(&backend, &key).unwrap().unwrap().expose(),
            "short-secret-123"
        );

        // Re-write large and delete -> removes manifest and all chunks.
        chunked_set(&backend, &key, &secret).unwrap();
        chunked_delete(&backend, &key).unwrap();
        assert!(backend.map.lock().unwrap().is_empty());
        assert!(chunked_get(&backend, &key).unwrap().is_none());
    }
}
