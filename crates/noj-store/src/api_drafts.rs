//! API request draft auto-save and crash recovery session markers (#606, #607).

use rusqlite::{params, Connection, OptionalExtension};

use crate::api_db::with_wal_retry;
use crate::history::migrations::map_sqlite;
use crate::StoreError;

/// Stored auto-saved draft for an in-progress API request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiDraftRecord {
    pub request_id: String,
    pub rel_path: Option<String>,
    pub payload_json: String,
    pub dirty: bool,
    pub updated_at: String,
}

/// SQLite-backed store for `api_draft_autosaves` and `app_session_markers`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ApiDraftStore;

impl ApiDraftStore {
    /// Inserts or updates a draft auto-save entry for `request_id`.
    pub fn save_draft(
        conn: &Connection,
        request_id: &str,
        rel_path: Option<&str>,
        payload_json: &str,
        dirty: bool,
        updated_at: &str,
    ) -> Result<(), StoreError> {
        let dirty_int: i64 = i64::from(dirty);
        with_wal_retry(|| {
            conn.execute(
                "INSERT INTO api_draft_autosaves (request_id, rel_path, payload_json, dirty, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(request_id) DO UPDATE SET
                    rel_path = excluded.rel_path,
                    payload_json = excluded.payload_json,
                    dirty = excluded.dirty,
                    updated_at = excluded.updated_at",
                params![request_id, rel_path, payload_json, dirty_int, updated_at],
            )
            .map(|_| ())
        })
    }

    /// Reads a single draft by `request_id`.
    pub fn get_draft(
        conn: &Connection,
        request_id: &str,
    ) -> Result<Option<ApiDraftRecord>, StoreError> {
        conn.query_row(
            "SELECT request_id, rel_path, payload_json, dirty, updated_at
             FROM api_draft_autosaves
             WHERE request_id = ?1",
            params![request_id],
            row_to_draft,
        )
        .optional()
        .map_err(map_sqlite)
    }

    /// Deletes a draft by `request_id`; returns `true` if a row was removed.
    pub fn delete_draft(conn: &Connection, request_id: &str) -> Result<bool, StoreError> {
        let changed = with_wal_retry(|| {
            conn.execute(
                "DELETE FROM api_draft_autosaves WHERE request_id = ?1",
                params![request_id],
            )
        })?;
        Ok(changed > 0)
    }

    /// Lists all dirty drafts available for crash recovery, newest first.
    pub fn list_recovery_drafts(conn: &Connection) -> Result<Vec<ApiDraftRecord>, StoreError> {
        let mut stmt = conn
            .prepare(
                "SELECT request_id, rel_path, payload_json, dirty, updated_at
                 FROM api_draft_autosaves
                 WHERE dirty != 0
                 ORDER BY updated_at DESC, request_id ASC",
            )
            .map_err(map_sqlite)?;
        let rows = stmt.query_map([], row_to_draft).map_err(map_sqlite)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_sqlite)?);
        }
        Ok(out)
    }

    /// Records the start of an app session with `clean_exit = 0`.
    pub fn mark_session_started(
        conn: &Connection,
        session_id: &str,
        started_at: &str,
    ) -> Result<(), StoreError> {
        with_wal_retry(|| {
            conn.execute(
                "INSERT INTO app_session_markers (session_id, started_at, clean_exit)
                 VALUES (?1, ?2, 0)
                 ON CONFLICT(session_id) DO UPDATE SET
                    started_at = excluded.started_at,
                    clean_exit = 0",
                params![session_id, started_at],
            )
            .map(|_| ())
        })
    }

    /// Marks the given session as having exited cleanly (`clean_exit = 1`).
    pub fn mark_session_clean_exit(conn: &Connection, session_id: &str) -> Result<(), StoreError> {
        with_wal_retry(|| {
            conn.execute(
                "UPDATE app_session_markers SET clean_exit = 1 WHERE session_id = ?1",
                params![session_id],
            )
            .map(|_| ())
        })
    }

    /// Returns `true` if any recorded session (other than `current_session_id`, when provided)
    /// did not exit cleanly.
    pub fn had_unclean_exit(
        conn: &Connection,
        current_session_id: Option<&str>,
    ) -> Result<bool, StoreError> {
        let count: i64 = match current_session_id {
            Some(cur) => conn
                .query_row(
                    "SELECT count(*) FROM app_session_markers WHERE clean_exit = 0 AND session_id != ?1",
                    params![cur],
                    |r| r.get(0),
                )
                .map_err(map_sqlite)?,
            None => conn
                .query_row(
                    "SELECT count(*) FROM app_session_markers WHERE clean_exit = 0",
                    [],
                    |r| r.get(0),
                )
                .map_err(map_sqlite)?,
        };
        Ok(count > 0)
    }
}

fn row_to_draft(row: &rusqlite::Row<'_>) -> rusqlite::Result<ApiDraftRecord> {
    let dirty: i64 = row.get(3)?;
    Ok(ApiDraftRecord {
        request_id: row.get(0)?,
        rel_path: row.get(1)?,
        payload_json: row.get(2)?,
        dirty: dirty != 0,
        updated_at: row.get(4)?,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::history::migrations::{apply, MIGRATIONS};

    fn mem_db() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, MIGRATIONS).unwrap();
        conn
    }

    #[test]
    fn draft_crud_and_recovery_listing() {
        let conn = mem_db();
        ApiDraftStore::save_draft(
            &conn,
            "req-1",
            Some("collections/demo/get.request.yml"),
            r#"{"method":"GET","url":"https://api.example.com/1"}"#,
            true,
            "2026-12-29T10:00:00.000Z",
        )
        .unwrap();
        ApiDraftStore::save_draft(
            &conn,
            "req-2",
            None,
            r#"{"method":"POST","url":"https://api.example.com/2"}"#,
            true,
            "2026-12-29T10:05:00.000Z",
        )
        .unwrap();
        ApiDraftStore::save_draft(
            &conn,
            "req-clean",
            None,
            r#"{"method":"GET","url":"https://api.example.com/clean"}"#,
            false,
            "2026-12-29T10:06:00.000Z",
        )
        .unwrap();

        let got = ApiDraftStore::get_draft(&conn, "req-1").unwrap().unwrap();
        assert_eq!(
            got.rel_path.as_deref(),
            Some("collections/demo/get.request.yml")
        );
        assert!(got.dirty);

        // Upsert updates payload and dirty flag.
        ApiDraftStore::save_draft(
            &conn,
            "req-1",
            Some("collections/demo/get.request.yml"),
            r#"{"method":"PUT","url":"https://api.example.com/1"}"#,
            true,
            "2026-12-29T10:10:00.000Z",
        )
        .unwrap();

        let recovery = ApiDraftStore::list_recovery_drafts(&conn).unwrap();
        assert_eq!(recovery.len(), 2);
        assert_eq!(recovery[0].request_id, "req-1");
        assert_eq!(recovery[1].request_id, "req-2");

        assert!(ApiDraftStore::delete_draft(&conn, "req-1").unwrap());
        assert!(!ApiDraftStore::delete_draft(&conn, "req-1").unwrap());
        assert!(ApiDraftStore::get_draft(&conn, "req-1").unwrap().is_none());
    }

    #[test]
    fn session_markers_detect_unclean_exit() {
        let conn = mem_db();
        assert!(!ApiDraftStore::had_unclean_exit(&conn, None).unwrap());

        ApiDraftStore::mark_session_started(&conn, "sess-1", "2026-12-29T09:00:00.000Z").unwrap();
        assert!(ApiDraftStore::had_unclean_exit(&conn, None).unwrap());
        assert!(!ApiDraftStore::had_unclean_exit(&conn, Some("sess-1")).unwrap());
        // A new session starting sees sess-1 did not exit cleanly.
        ApiDraftStore::mark_session_started(&conn, "sess-2", "2026-12-29T09:05:00.000Z").unwrap();
        assert!(ApiDraftStore::had_unclean_exit(&conn, Some("sess-2")).unwrap());

        ApiDraftStore::mark_session_clean_exit(&conn, "sess-1").unwrap();
        assert!(!ApiDraftStore::had_unclean_exit(&conn, Some("sess-2")).unwrap());

        ApiDraftStore::mark_session_clean_exit(&conn, "sess-2").unwrap();
        assert!(!ApiDraftStore::had_unclean_exit(&conn, None).unwrap());
    }
}
