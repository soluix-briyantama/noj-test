//! Local-only API environment current values (SQLite) and secret-safe initial-only YAML save.
use std::collections::BTreeMap;

use noj_core::{EnvironmentFile, FileSystem};
use rusqlite::{params, Connection};

use crate::api_db::with_wal_retry;
use crate::environments::save_environment;
use crate::history::migrations::map_sqlite;
use crate::{StoreError, WorkspaceRoot};

/// Persistence wrapper for `api_env_current_values` in `.noj-test/noj-test.db`.
/// Current values stay local to the machine and are never written to shared YAML files.
pub struct ApiEnvCurrentStore;

impl ApiEnvCurrentStore {
    pub fn get_all(
        conn: &Connection,
        env_name: &str,
    ) -> Result<BTreeMap<String, String>, StoreError> {
        let mut stmt = conn
            .prepare(
                "SELECT var_name, current_value FROM api_env_current_values WHERE env_name = ?1 ORDER BY var_name",
            )
            .map_err(map_sqlite)?;
        let rows = stmt
            .query_map(params![env_name], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(map_sqlite)?;
        let mut out = BTreeMap::new();
        for row in rows {
            let (k, v) = row.map_err(map_sqlite)?;
            out.insert(k, v);
        }
        Ok(out)
    }

    pub fn set(
        conn: &Connection,
        env_name: &str,
        var_name: &str,
        value: &str,
        updated_at: &str,
    ) -> Result<(), StoreError> {
        with_wal_retry(|| {
            conn.execute(
                "INSERT INTO api_env_current_values (env_name, var_name, current_value, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(env_name, var_name) DO UPDATE SET
                   current_value = excluded.current_value,
                   updated_at = excluded.updated_at",
                params![env_name, var_name, value, updated_at],
            )
        })?;
        Ok(())
    }

    pub fn delete(conn: &Connection, env_name: &str, var_name: &str) -> Result<(), StoreError> {
        with_wal_retry(|| {
            conn.execute(
                "DELETE FROM api_env_current_values WHERE env_name = ?1 AND var_name = ?2",
                params![env_name, var_name],
            )
        })?;
        Ok(())
    }

    pub fn clear_env(conn: &Connection, env_name: &str) -> Result<(), StoreError> {
        with_wal_retry(|| {
            conn.execute(
                "DELETE FROM api_env_current_values WHERE env_name = ?1",
                params![env_name],
            )
        })?;
        Ok(())
    }
}

/// Saves an environment YAML file containing only initial values and secret *names*.
/// Rejects any environment where a declared secret name also carries a non-empty value in
/// `env.variables`, and strips any stray `currentValues` / `current_values` fields from `extra`.
pub fn save_environment_initial_only(
    root: &WorkspaceRoot,
    fs: &dyn FileSystem,
    env: &EnvironmentFile,
) -> Result<(), StoreError> {
    for secret_name in &env.secrets {
        if let Some(val) = env.variables.get(secret_name) {
            if !val.is_empty() {
                return Err(StoreError::InvalidArgument(format!(
                    "secret '{secret_name}' must not have a value in environment variables"
                )));
            }
        }
    }

    let mut sanitized = env.clone();
    for secret_name in &sanitized.secrets {
        sanitized.variables.remove(secret_name);
    }
    sanitized.extra.remove("currentValues");
    sanitized.extra.remove("current_values");
    save_environment(root, fs, &sanitized)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::api_db::open_workspace_db;
    use crate::environments::read_environment;
    use crate::StdFileSystem;

    #[test]
    fn current_values_crud_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let root = WorkspaceRoot::open(dir.path()).unwrap();
        let conn = open_workspace_db(&root).unwrap();

        assert!(ApiEnvCurrentStore::get_all(&conn, "staging")
            .unwrap()
            .is_empty());

        ApiEnvCurrentStore::set(&conn, "staging", "token", "abc", "2026-12-29T00:00:00Z").unwrap();
        ApiEnvCurrentStore::set(
            &conn,
            "staging",
            "host",
            "api.local",
            "2026-12-29T00:00:00Z",
        )
        .unwrap();
        ApiEnvCurrentStore::set(&conn, "prod", "host", "api.prod", "2026-12-29T00:00:00Z").unwrap();

        // Upsert updates existing value
        ApiEnvCurrentStore::set(&conn, "staging", "token", "xyz", "2026-12-29T00:01:00Z").unwrap();

        let staging = ApiEnvCurrentStore::get_all(&conn, "staging").unwrap();
        assert_eq!(staging.len(), 2);
        assert_eq!(staging.get("token").map(String::as_str), Some("xyz"));
        assert_eq!(staging.get("host").map(String::as_str), Some("api.local"));

        ApiEnvCurrentStore::delete(&conn, "staging", "token").unwrap();
        let staging = ApiEnvCurrentStore::get_all(&conn, "staging").unwrap();
        assert_eq!(staging.len(), 1);
        assert!(!staging.contains_key("token"));

        ApiEnvCurrentStore::clear_env(&conn, "staging").unwrap();
        assert!(ApiEnvCurrentStore::get_all(&conn, "staging")
            .unwrap()
            .is_empty());
        // Other environments untouched
        assert_eq!(ApiEnvCurrentStore::get_all(&conn, "prod").unwrap().len(), 1);
    }

    #[test]
    fn save_initial_only_rejects_secret_values_and_strips_current_values() {
        let dir = tempfile::tempdir().unwrap();
        let root = WorkspaceRoot::open(dir.path()).unwrap();

        let mut bad = EnvironmentFile::new("staging".into());
        bad.secrets.insert("API_KEY".into());
        bad.variables
            .insert("API_KEY".into(), "super-secret".into());
        let err = save_environment_initial_only(&root, &StdFileSystem, &bad).unwrap_err();
        assert!(matches!(err, StoreError::InvalidArgument(_)));

        let mut good = EnvironmentFile::new("staging".into());
        good.secrets.insert("API_KEY".into());
        good.variables.insert("API_KEY".into(), String::new());
        good.variables
            .insert("BASE".into(), "https://example.test".into());
        good.extra.insert(
            "currentValues".into(),
            serde_json::json!({ "BASE": "https://override.test" }),
        );
        save_environment_initial_only(&root, &StdFileSystem, &good).unwrap();

        let loaded = read_environment(&root, &StdFileSystem, "staging").unwrap();
        assert!(loaded.secrets.contains("API_KEY"));
        assert!(!loaded.variables.contains_key("API_KEY"));
        assert_eq!(
            loaded.variables.get("BASE").map(String::as_str),
            Some("https://example.test")
        );
        assert!(!loaded.extra.contains_key("currentValues"));
    }
}
