//! Direct workspace SQLite helpers: WAL setup, migration apply, reset flow, and busy retry.
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use rusqlite::{Connection, ErrorCode};

use crate::history::migrations::{self, map_sqlite, with_db_path, MIGRATIONS};
use crate::state_dir::{ensure_state_dir, STATE_DIR};
use crate::{StdFileSystem, StoreError, WorkspaceRoot};

pub const WORKSPACE_DB_FILE: &str = "noj-test.db";
const WAL_RETRY_ATTEMPTS: u32 = 5;
const WAL_RETRY_BASE_MS: u64 = 10;

pub fn workspace_db_path(root: &WorkspaceRoot) -> Result<PathBuf, StoreError> {
    Ok(root
        .resolve(&format!("{STATE_DIR}/{WORKSPACE_DB_FILE}"))?
        .abs()
        .to_path_buf())
}

/// Opens `<workspace>/.noj-test/noj-test.db` in WAL mode with foreign keys enabled and applies
/// all pending migrations.
pub fn open_workspace_db(root: &WorkspaceRoot) -> Result<Connection, StoreError> {
    ensure_state_dir(&StdFileSystem, root)?;
    let db_path = workspace_db_path(root)?;
    open_workspace_db_inner(&db_path).map_err(|e| with_db_path(e, &db_path))
}

fn open_workspace_db_inner(db_path: &std::path::Path) -> Result<Connection, StoreError> {
    let mut conn = Connection::open(db_path).map_err(map_sqlite)?;
    let mode: String = conn
        .pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get(0))
        .map_err(map_sqlite)?;
    if !mode.eq_ignore_ascii_case("wal") {
        return Err(StoreError::HistoryUnavailable {
            reason: format!("journal_mode is {mode}, not wal (network share?)"),
        });
    }
    conn.pragma_update(None, "synchronous", "NORMAL")
        .map_err(map_sqlite)?;
    conn.pragma_update(None, "busy_timeout", 5000)
        .map_err(map_sqlite)?;
    conn.pragma_update(None, "foreign_keys", true)
        .map_err(map_sqlite)?;
    migrations::apply(&mut conn, MIGRATIONS)?;
    Ok(conn)
}

/// Removes a corrupt or stale workspace database together with its `-wal` and `-shm` sidecars
/// and recreates a fresh migrated database.
pub fn reset_workspace_db(root: &WorkspaceRoot) -> Result<Connection, StoreError> {
    ensure_state_dir(&StdFileSystem, root)?;
    let db_path = workspace_db_path(root)?;
    for suffix in ["", "-wal", "-shm"] {
        let mut os = db_path.as_os_str().to_os_string();
        os.push(suffix);
        let p = PathBuf::from(os);
        match std::fs::remove_file(&p) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(StoreError::io(&p, e)),
        }
    }
    open_workspace_db(root)
}

/// Retries `SQLITE_BUSY` / `SQLITE_LOCKED` with short exponential backoff (up to 5 attempts).
pub fn with_wal_retry<T, F>(mut f: F) -> Result<T, StoreError>
where
    F: FnMut() -> rusqlite::Result<T>,
{
    for attempt in 0..WAL_RETRY_ATTEMPTS {
        match f() {
            Ok(v) => return Ok(v),
            Err(e)
                if matches!(
                    e.sqlite_error_code(),
                    Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
                ) =>
            {
                if attempt + 1 >= WAL_RETRY_ATTEMPTS {
                    return Err(StoreError::DbLocked);
                }
                let backoff_ms = WAL_RETRY_BASE_MS.saturating_mul(1u64 << attempt);
                thread::sleep(Duration::from_millis(backoff_ms));
            }
            Err(e) => return Err(map_sqlite(e)),
        }
    }
    Err(StoreError::DbLocked)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::sync::{Arc, Barrier};

    #[test]
    fn open_applies_migration_6_and_wal_pragmas() {
        let dir = tempfile::tempdir().unwrap();
        let root = WorkspaceRoot::open(dir.path()).unwrap();
        let conn = open_workspace_db(&root).unwrap();

        let version: u32 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, 10);

        let mode: String = conn
            .pragma_query_value(None, "journal_mode", |r| r.get(0))
            .unwrap();
        assert_eq!(mode.to_ascii_lowercase(), "wal");

        let fk: i64 = conn
            .pragma_query_value(None, "foreign_keys", |r| r.get(0))
            .unwrap();
        assert_eq!(fk, 1);

        let count: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('api_env_current_values','api_request_drafts','api_workspace_meta')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 3);
    }

    #[test]
    fn reset_replaces_corrupt_db_and_sidecars() {
        let dir = tempfile::tempdir().unwrap();
        let root = WorkspaceRoot::open(dir.path()).unwrap();
        let state = ensure_state_dir(&StdFileSystem, &root).unwrap();
        let db = state.join(WORKSPACE_DB_FILE);
        std::fs::write(&db, b"not a valid sqlite file").unwrap();
        std::fs::write(state.join("noj-test.db-wal"), b"garbage-wal").unwrap();
        std::fs::write(state.join("noj-test.db-shm"), b"garbage-shm").unwrap();

        assert!(matches!(
            open_workspace_db(&root),
            Err(StoreError::Corrupt { .. })
        ));

        let conn = reset_workspace_db(&root).unwrap();
        let version: u32 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, 10);
    }

    #[test]
    fn wal_retry_succeeds_under_concurrent_writers() {
        let dir = tempfile::tempdir().unwrap();
        let root = WorkspaceRoot::open(dir.path()).unwrap();
        let _init = open_workspace_db(&root).unwrap();

        let barrier = Arc::new(Barrier::new(4));
        let mut handles = Vec::new();
        for t in 0..4 {
            let r = root.clone();
            let b = barrier.clone();
            handles.push(thread::spawn(move || {
                let conn = open_workspace_db(&r).unwrap();
                b.wait();
                for i in 0..15 {
                    let key = format!("k_{t}_{i}");
                    with_wal_retry(|| {
                        conn.execute(
                            "INSERT OR REPLACE INTO api_workspace_meta (key, value) VALUES (?1, ?2)",
                            rusqlite::params![&key, "v"],
                        )
                    })
                    .unwrap();
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }

        let conn = open_workspace_db(&root).unwrap();
        let total: i64 = conn
            .query_row("SELECT count(*) FROM api_workspace_meta", [], |r| r.get(0))
            .unwrap();
        assert_eq!(total, 60);
    }

    #[test]
    fn wal_retry_exhaustion_returns_db_locked() {
        let mut attempts = 0u32;
        let err = with_wal_retry::<(), _>(|| {
            attempts += 1;
            Err(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
                None,
            ))
        })
        .unwrap_err();
        assert!(matches!(err, StoreError::DbLocked));
        assert_eq!(attempts, WAL_RETRY_ATTEMPTS);
    }
}
