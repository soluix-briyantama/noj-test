//! Per-request authentication secret persistence via `SecretStore` (#718).
//! Ensures auth passwords, bearer tokens, and API keys are stored in the OS keyring
//! using `auth_secret_key` and never written to YAML files.

use std::collections::BTreeMap;

use noj_core::{Secret, SecretStore, WorkspaceId};

use crate::error::StoreError;
use crate::secrets::auth_secret_key;

const AUTH_SECRET_ENV: &str = "auth";

fn auth_store_slot(
    workspace_id: &WorkspaceId,
    request_id: &str,
    field: &str,
) -> Result<(&'static str, String), StoreError> {
    if request_id.trim().is_empty() || request_id.contains('/') {
        return Err(StoreError::InvalidArgument(format!(
            "invalid auth request_id '{request_id}'"
        )));
    }
    if field.trim().is_empty() || field.contains('/') {
        return Err(StoreError::InvalidArgument(format!(
            "invalid auth secret field '{field}'"
        )));
    }

    let full_key = auth_secret_key(workspace_id, request_id, field);
    let prefix = format!("noj-test/{workspace_id}/{AUTH_SECRET_ENV}/");
    let scoped_name = full_key
        .strip_prefix(&prefix)
        .unwrap_or(&full_key)
        .to_owned();
    Ok((AUTH_SECRET_ENV, scoped_name))
}

/// Persists all auth secret fields for `request_id` into `store` under `auth_secret_key`.
pub fn save_auth_secrets(
    store: &dyn SecretStore,
    workspace_id: &WorkspaceId,
    request_id: &str,
    secrets: &BTreeMap<String, Secret>,
) -> Result<(), StoreError> {
    for (field, secret) in secrets {
        let (env, name) = auth_store_slot(workspace_id, request_id, field)?;
        store.set(workspace_id, env, &name, secret)?;
    }
    Ok(())
}

/// Loads the requested auth secret `fields` for `request_id` from `store`.
/// Fields that are not present in `store` are omitted from the returned map.
pub fn load_auth_secrets(
    store: &dyn SecretStore,
    workspace_id: &WorkspaceId,
    request_id: &str,
    fields: &[&str],
) -> Result<BTreeMap<String, Secret>, StoreError> {
    let mut loaded = BTreeMap::new();
    for &field in fields {
        let (env, name) = auth_store_slot(workspace_id, request_id, field)?;
        if let Some(secret) = store.get(workspace_id, env, &name)? {
            loaded.insert(field.to_owned(), secret);
        }
    }
    Ok(loaded)
}

/// Deletes the specified auth secret `fields` for `request_id` from `store`.
pub fn delete_auth_secrets(
    store: &dyn SecretStore,
    workspace_id: &WorkspaceId,
    request_id: &str,
    fields: &[&str],
) -> Result<(), StoreError> {
    for &field in fields {
        let (env, name) = auth_store_slot(workspace_id, request_id, field)?;
        store.delete(workspace_id, env, &name)?;
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use noj_core::secret_entry_key;

    use crate::secrets::MemorySecretStore;

    use super::*;

    fn ws(id: &str) -> WorkspaceId {
        WorkspaceId::parse(id).unwrap()
    }

    #[test]
    fn auth_store_slot_matches_canonical_auth_secret_key() {
        let w = ws("01ARZ3NDEKTSV4RRFFQ69G5FAV");
        let (env, name) = auth_store_slot(&w, "req-login", "password").unwrap();
        assert_eq!(
            secret_entry_key(&w, env, &name),
            auth_secret_key(&w, "req-login", "password")
        );
    }

    #[test]
    fn save_load_and_delete_auth_secrets_roundtrip() {
        let store = MemorySecretStore::new();
        let w = ws("01ARZ3NDEKTSV4RRFFQ69G5FAV");

        let mut secrets = BTreeMap::new();
        secrets.insert(
            "password".into(),
            Secret::new("S3cr3t!Pass".into()).unwrap(),
        );
        secrets.insert(
            "token".into(),
            Secret::new("tok_live_987654".into()).unwrap(),
        );
        secrets.insert(
            "api_key".into(),
            Secret::new("key_abc_12345".into()).unwrap(),
        );

        save_auth_secrets(&store, &w, "req-1", &secrets).unwrap();

        let loaded = load_auth_secrets(
            &store,
            &w,
            "req-1",
            &["password", "token", "api_key", "absent"],
        )
        .unwrap();
        assert_eq!(loaded.len(), 3);
        assert_eq!(loaded["password"].expose(), "S3cr3t!Pass");
        assert_eq!(loaded["token"].expose(), "tok_live_987654");
        assert_eq!(loaded["api_key"].expose(), "key_abc_12345");
        assert!(!loaded.contains_key("absent"));

        // Different request_id is isolated
        let other = load_auth_secrets(&store, &w, "req-2", &["password"]).unwrap();
        assert!(other.is_empty());

        delete_auth_secrets(&store, &w, "req-1", &["password", "token"]).unwrap();
        let after_del =
            load_auth_secrets(&store, &w, "req-1", &["password", "token", "api_key"]).unwrap();
        assert_eq!(after_del.len(), 1);
        assert_eq!(after_del["api_key"].expose(), "key_abc_12345");
    }

    #[test]
    fn rejects_empty_or_slash_segments() {
        let store = MemorySecretStore::new();
        let w = ws("01ARZ3NDEKTSV4RRFFQ69G5FAV");

        assert!(matches!(
            load_auth_secrets(&store, &w, "", &["password"]),
            Err(StoreError::InvalidArgument(_))
        ));
        assert!(matches!(
            load_auth_secrets(&store, &w, "a/b", &["password"]),
            Err(StoreError::InvalidArgument(_))
        ));
        assert!(matches!(
            delete_auth_secrets(&store, &w, "req-1", &["bad/field"]),
            Err(StoreError::InvalidArgument(_))
        ));
    }
}
