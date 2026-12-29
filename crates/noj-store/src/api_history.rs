//! SQLite API history store with FTS5 full-text search and retention pruning (#610, #613, #616).

use std::collections::BTreeSet;

use rusqlite::{params, types::Value as SqlValue, Connection, OptionalExtension};

use crate::api_db::with_wal_retry;
use crate::history::migrations::map_sqlite;
use crate::StoreError;

/// Default retention limit: 1,000 history entries.
pub const DEFAULT_HISTORY_MAX_ENTRIES: usize = 1000;
/// Default retention age: 30 days.
pub const DEFAULT_HISTORY_MAX_AGE_DAYS: u32 = 30;
/// Default retention storage budget: 500 MiB.
pub const DEFAULT_HISTORY_MAX_BYTES: u64 = 500 * 1024 * 1024;

/// Persisted API request/response history row (already secret-masked before insert).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiHistoryEntry {
    pub id: String,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub duration_ms: u64,
    pub request_headers_json: String,
    pub raw_request_masked: String,
    pub response_headers_json: String,
    pub response_body_masked: Option<String>,
    pub response_size_bytes: u64,
    pub pinned: bool,
    pub created_at: String,
    pub verification_json: Option<String>,
}

/// Filter and pagination parameters for `ApiHistoryStore::search`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistorySearchQuery {
    pub text: Option<String>,
    pub method: Option<String>,
    pub status_min: Option<u16>,
    pub status_max: Option<u16>,
    pub pinned_only: bool,
    pub limit: usize,
    pub offset: usize,
}

impl Default for HistorySearchQuery {
    fn default() -> Self {
        Self {
            text: None,
            method: None,
            status_min: None,
            status_max: None,
            pinned_only: false,
            limit: 50,
            offset: 0,
        }
    }
}

/// Retention pruning policy for API history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HistoryPrunePolicy {
    pub max_entries: usize,
    pub max_age_days: u32,
    pub max_bytes: u64,
}

impl Default for HistoryPrunePolicy {
    fn default() -> Self {
        Self {
            max_entries: DEFAULT_HISTORY_MAX_ENTRIES,
            max_age_days: DEFAULT_HISTORY_MAX_AGE_DAYS,
            max_bytes: DEFAULT_HISTORY_MAX_BYTES,
        }
    }
}

/// Summary returned by `ApiHistoryStore::prune`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HistoryPruneReport {
    pub deleted_count: usize,
    pub pinned_bytes: u64,
    pub pinned_exceeds_budget: bool,
}

/// SQLite + FTS5 repository for API request/response history.
#[derive(Debug, Default, Clone, Copy)]
pub struct ApiHistoryStore;

impl ApiHistoryStore {
    /// Inserts (or replaces) a masked history entry and updates its FTS5 index row atomically.
    pub fn insert(conn: &mut Connection, entry: &ApiHistoryEntry) -> Result<(), StoreError> {
        let tx = conn.transaction().map_err(map_sqlite)?;
        let status_i64 = entry.status.map(i64::from);
        let duration_i64 = i64::try_from(entry.duration_ms).unwrap_or(i64::MAX);
        let size_i64 = i64::try_from(entry.response_size_bytes).unwrap_or(i64::MAX);
        let pinned_i64 = i64::from(entry.pinned);

        tx.execute(
            "INSERT OR REPLACE INTO api_history (
                id, method, url, status, duration_ms,
                request_headers_json, raw_request_masked,
                response_headers_json, response_body_masked,
                response_size_bytes, pinned, created_at, verification_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                &entry.id,
                &entry.method,
                &entry.url,
                status_i64,
                duration_i64,
                &entry.request_headers_json,
                &entry.raw_request_masked,
                &entry.response_headers_json,
                entry.response_body_masked.as_deref(),
                size_i64,
                pinned_i64,
                &entry.created_at,
                entry.verification_json.as_deref(),
            ],
        )
        .map_err(map_sqlite)?;

        tx.execute(
            "DELETE FROM api_history_fts WHERE id = ?1",
            params![&entry.id],
        )
        .map_err(map_sqlite)?;

        tx.execute(
            "INSERT INTO api_history_fts (id, method, url, raw_request_masked, response_body_masked)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                &entry.id,
                &entry.method,
                &entry.url,
                &entry.raw_request_masked,
                entry.response_body_masked.as_deref().unwrap_or(""),
            ],
        )
        .map_err(map_sqlite)?;

        tx.commit().map_err(map_sqlite)
    }

    /// Searches API history with optional FTS5 full-text query, method, status range, and pin filter.
    pub fn search(
        conn: &Connection,
        query: &HistorySearchQuery,
    ) -> Result<Vec<ApiHistoryEntry>, StoreError> {
        let fts_match = query.text.as_deref().and_then(escape_fts5_query);

        let mut sql = String::from(
            "SELECT h.id, h.method, h.url, h.status, h.duration_ms,
                    h.request_headers_json, h.raw_request_masked,
                    h.response_headers_json, h.response_body_masked,
                    h.response_size_bytes, h.pinned, h.created_at,
                    h.verification_json
             FROM api_history h",
        );
        let mut conditions: Vec<String> = Vec::new();
        let mut values: Vec<SqlValue> = Vec::new();

        if let Some(fts) = fts_match {
            sql.push_str(" INNER JOIN api_history_fts f ON f.id = h.id");
            values.push(SqlValue::Text(fts));
            conditions.push(format!("api_history_fts MATCH ?{}", values.len()));
        }
        if let Some(method) = query
            .method
            .as_deref()
            .map(str::trim)
            .filter(|m| !m.is_empty())
        {
            values.push(SqlValue::Text(method.to_ascii_uppercase()));
            conditions.push(format!("UPPER(h.method) = ?{}", values.len()));
        }
        if let Some(min) = query.status_min {
            values.push(SqlValue::Integer(i64::from(min)));
            conditions.push(format!("h.status >= ?{}", values.len()));
        }
        if let Some(max) = query.status_max {
            values.push(SqlValue::Integer(i64::from(max)));
            conditions.push(format!("h.status <= ?{}", values.len()));
        }
        if query.pinned_only {
            conditions.push("h.pinned = 1".to_owned());
        }

        if !conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conditions.join(" AND "));
        }

        let limit = i64::try_from(query.limit.max(1)).unwrap_or(100);
        let offset = i64::try_from(query.offset).unwrap_or(0);
        values.push(SqlValue::Integer(limit));
        let limit_idx = values.len();
        values.push(SqlValue::Integer(offset));
        let offset_idx = values.len();
        sql.push_str(&format!(
            " ORDER BY h.created_at DESC, h.rowid DESC LIMIT ?{limit_idx} OFFSET ?{offset_idx}"
        ));

        let mut stmt = conn.prepare(&sql).map_err(map_sqlite)?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(values.iter()), row_to_entry)
            .map_err(map_sqlite)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_sqlite)?);
        }
        Ok(out)
    }

    /// Fetches a single history entry by ID.
    pub fn get(conn: &Connection, id: &str) -> Result<Option<ApiHistoryEntry>, StoreError> {
        conn.query_row(
            "SELECT id, method, url, status, duration_ms,
                    request_headers_json, raw_request_masked,
                    response_headers_json, response_body_masked,
                    response_size_bytes, pinned, created_at,
                    verification_json
             FROM api_history
             WHERE id = ?1",
            params![id],
            row_to_entry,
        )
        .optional()
        .map_err(map_sqlite)
    }

    /// Attaches a secret-redacted verification JSON payload to an existing history row (`#912`).
    /// Returns `Ok(true)` if the row existed and was updated, `Ok(false)` if `id` was not found.
    pub fn attach_verification(
        conn: &mut Connection,
        id: &str,
        verification_json: &str,
    ) -> Result<bool, StoreError> {
        let changed = with_wal_retry(|| {
            conn.execute(
                "UPDATE api_history SET verification_json = ?1 WHERE id = ?2",
                params![verification_json, id],
            )
        })?;
        Ok(changed > 0)
    }

    /// Updates the `pinned` flag for an entry; returns `true` if the entry existed.
    pub fn set_pinned(conn: &Connection, id: &str, pinned: bool) -> Result<bool, StoreError> {
        let pinned_i64 = i64::from(pinned);
        let changed = with_wal_retry(|| {
            conn.execute(
                "UPDATE api_history SET pinned = ?1 WHERE id = ?2",
                params![pinned_i64, id],
            )
        })?;
        Ok(changed > 0)
    }

    /// Deletes a single entry from both `api_history` and `api_history_fts`.
    pub fn delete(conn: &mut Connection, id: &str) -> Result<bool, StoreError> {
        let tx = conn.transaction().map_err(map_sqlite)?;
        tx.execute("DELETE FROM api_history_fts WHERE id = ?1", params![id])
            .map_err(map_sqlite)?;
        let changed = tx
            .execute("DELETE FROM api_history WHERE id = ?1", params![id])
            .map_err(map_sqlite)?;
        tx.commit().map_err(map_sqlite)?;
        Ok(changed > 0)
    }

    /// Deletes all unpinned entries while keeping pinned entries intact.
    pub fn clear_unpinned(conn: &mut Connection) -> Result<usize, StoreError> {
        let tx = conn.transaction().map_err(map_sqlite)?;
        tx.execute(
            "DELETE FROM api_history_fts WHERE id IN (SELECT id FROM api_history WHERE pinned = 0)",
            [],
        )
        .map_err(map_sqlite)?;
        let changed = tx
            .execute("DELETE FROM api_history WHERE pinned = 0", [])
            .map_err(map_sqlite)?;
        tx.commit().map_err(map_sqlite)?;
        Ok(changed)
    }

    /// Deletes all entries, including pinned ones.
    pub fn clear_all(conn: &mut Connection) -> Result<usize, StoreError> {
        let tx = conn.transaction().map_err(map_sqlite)?;
        tx.execute("DELETE FROM api_history_fts", [])
            .map_err(map_sqlite)?;
        let changed = tx
            .execute("DELETE FROM api_history", [])
            .map_err(map_sqlite)?;
        tx.commit().map_err(map_sqlite)?;
        Ok(changed)
    }

    /// Enforces retention limits (`max_entries`, `max_age_days`, `max_bytes`) by deleting the
    /// oldest unpinned entries. Pinned entries are NEVER deleted; if pinned entries alone exceed
    /// `policy.max_bytes`, `pinned_exceeds_budget` is set to `true`.
    pub fn prune(
        conn: &mut Connection,
        policy: &HistoryPrunePolicy,
        now_iso: &str,
    ) -> Result<HistoryPruneReport, StoreError> {
        let tx = conn.transaction().map_err(map_sqlite)?;

        let mut pinned_count: usize = 0;
        let mut pinned_bytes: u64 = 0;
        let mut unpinned: Vec<(String, u64, bool)> = Vec::new();
        let max_age_secs = f64::from(policy.max_age_days) * 86_400.0;

        {
            let mut stmt = tx
                .prepare(
                    "SELECT id, pinned, response_size_bytes,
                            length(url) + length(request_headers_json) + length(raw_request_masked)
                            + length(response_headers_json) + COALESCE(length(response_body_masked), 0),
                            (unixepoch(?1, 'subsec') - unixepoch(created_at, 'subsec')) > ?2
                     FROM api_history
                     ORDER BY created_at ASC, rowid ASC",
                )
                .map_err(map_sqlite)?;
            let rows = stmt
                .query_map(params![now_iso, max_age_secs], |r| {
                    let id: String = r.get(0)?;
                    let pinned: i64 = r.get(1)?;
                    let resp_size: i64 = r.get(2)?;
                    let text_size: i64 = r.get(3)?;
                    let expired: Option<i64> = r.get(4)?;
                    let size = u64::try_from(resp_size.max(0))
                        .unwrap_or(0)
                        .max(u64::try_from(text_size.max(0)).unwrap_or(0));
                    Ok((id, pinned != 0, size, expired.unwrap_or(0) != 0))
                })
                .map_err(map_sqlite)?;

            for row in rows {
                let (id, is_pinned, size, is_expired) = row.map_err(map_sqlite)?;
                if is_pinned {
                    pinned_count += 1;
                    pinned_bytes = pinned_bytes.saturating_add(size);
                } else {
                    unpinned.push((id, size, is_expired));
                }
            }
        }

        let pinned_exceeds_budget = pinned_bytes > policy.max_bytes;
        let mut to_delete = BTreeSet::new();

        // 1. Delete age-expired unpinned entries first.
        if policy.max_age_days > 0 {
            for (id, _, expired) in &unpinned {
                if *expired {
                    to_delete.insert(id.clone());
                }
            }
        }

        // Compute remaining totals after age pruning.
        let mut remaining_count = pinned_count
            + unpinned
                .iter()
                .filter(|(id, _, _)| !to_delete.contains(id))
                .count();
        let mut remaining_bytes = pinned_bytes
            + unpinned
                .iter()
                .filter(|(id, _, _)| !to_delete.contains(id))
                .map(|(_, sz, _)| *sz)
                .fold(0u64, u64::saturating_add);

        // 2. Delete oldest remaining unpinned entries until count & byte budgets hold.
        for (id, size, _) in &unpinned {
            if to_delete.contains(id) {
                continue;
            }
            let over_count = remaining_count > policy.max_entries;
            let over_bytes = remaining_bytes > policy.max_bytes;
            if !over_count && !over_bytes {
                break;
            }
            to_delete.insert(id.clone());
            remaining_count = remaining_count.saturating_sub(1);
            remaining_bytes = remaining_bytes.saturating_sub(*size);
        }

        let deleted_count = to_delete.len();
        for id in &to_delete {
            tx.execute("DELETE FROM api_history_fts WHERE id = ?1", params![id])
                .map_err(map_sqlite)?;
            tx.execute("DELETE FROM api_history WHERE id = ?1", params![id])
                .map_err(map_sqlite)?;
        }

        tx.commit().map_err(map_sqlite)?;

        Ok(HistoryPruneReport {
            deleted_count,
            pinned_bytes,
            pinned_exceeds_budget,
        })
    }
}

/// Escapes arbitrary user search text into a safe FTS5 `MATCH` expression.
/// Each whitespace-delimited token is wrapped in double quotes with internal quotes doubled,
/// preventing FTS5 syntax errors from punctuation or operators (`-`, `*`, `:`, `OR`, `NEAR`, etc.).
pub fn escape_fts5_query(input: &str) -> Option<String> {
    let tokens: Vec<String> = input
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{}\"", t.replace('"', "\"\"")))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

fn row_to_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<ApiHistoryEntry> {
    let status_i64: Option<i64> = row.get(3)?;
    let duration_i64: i64 = row.get(4)?;
    let size_i64: i64 = row.get(9)?;
    let pinned_i64: i64 = row.get(10)?;
    Ok(ApiHistoryEntry {
        id: row.get(0)?,
        method: row.get(1)?,
        url: row.get(2)?,
        status: status_i64.and_then(|v| u16::try_from(v).ok()),
        duration_ms: u64::try_from(duration_i64.max(0)).unwrap_or(0),
        request_headers_json: row.get(5)?,
        raw_request_masked: row.get(6)?,
        response_headers_json: row.get(7)?,
        response_body_masked: row.get(8)?,
        response_size_bytes: u64::try_from(size_i64.max(0)).unwrap_or(0),
        pinned: pinned_i64 != 0,
        created_at: row.get(11)?,
        verification_json: row.get(12)?,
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

    fn sample_entry(
        id: &str,
        method: &str,
        url: &str,
        status: Option<u16>,
        created_at: &str,
    ) -> ApiHistoryEntry {
        ApiHistoryEntry {
            id: id.to_owned(),
            method: method.to_owned(),
            url: url.to_owned(),
            status,
            duration_ms: 42,
            request_headers_json: r#"[["accept","application/json"]]"#.to_owned(),
            raw_request_masked: format!("{method} {url} HTTP/1.1\r\nAuthorization: ***"),
            response_headers_json: r#"[["content-type","application/json"]]"#.to_owned(),
            response_body_masked: Some(r#"{"ok":true,"user":"alice"}"#.to_owned()),
            response_size_bytes: 26,
            pinned: false,
            created_at: created_at.to_owned(),
            verification_json: None,
        }
    }

    #[test]
    fn insert_get_pin_delete_and_clear() {
        let mut conn = mem_db();
        let e1 = sample_entry(
            "h1",
            "GET",
            "https://api.example.com/users",
            Some(200),
            "2026-12-29T10:00:00.000Z",
        );
        let e2 = sample_entry(
            "h2",
            "POST",
            "https://api.example.com/orders",
            Some(201),
            "2026-12-29T10:01:00.000Z",
        );
        ApiHistoryStore::insert(&mut conn, &e1).unwrap();
        ApiHistoryStore::insert(&mut conn, &e2).unwrap();

        assert_eq!(ApiHistoryStore::get(&conn, "h1").unwrap().unwrap(), e1);
        assert!(ApiHistoryStore::set_pinned(&conn, "h1", true).unwrap());
        assert!(ApiHistoryStore::get(&conn, "h1").unwrap().unwrap().pinned);

        let cleared = ApiHistoryStore::clear_unpinned(&mut conn).unwrap();
        assert_eq!(cleared, 1);
        assert!(ApiHistoryStore::get(&conn, "h1").unwrap().is_some());
        assert!(ApiHistoryStore::get(&conn, "h2").unwrap().is_none());

        assert!(ApiHistoryStore::delete(&mut conn, "h1").unwrap());
        assert!(ApiHistoryStore::get(&conn, "h1").unwrap().is_none());
    }

    #[test]
    fn fts5_search_and_query_escaping() {
        let mut conn = mem_db();
        let mut e1 = sample_entry(
            "h1",
            "GET",
            "https://api.example.com/v2/invoices",
            Some(200),
            "2026-12-29T10:00:00.000Z",
        );
        e1.response_body_masked = Some(r#"{"invoice":"INV-9981","status":"paid"}"#.to_owned());
        let mut e2 = sample_entry(
            "h2",
            "POST",
            "https://api.example.com/v2/customers",
            Some(500),
            "2026-12-29T10:01:00.000Z",
        );
        e2.response_body_masked = Some(r#"{"error":"upstream timeout"}"#.to_owned());
        ApiHistoryStore::insert(&mut conn, &e1).unwrap();
        ApiHistoryStore::insert(&mut conn, &e2).unwrap();

        // FTS5 search by body token with special characters (-, :, ", OR).
        let res = ApiHistoryStore::search(
            &conn,
            &HistorySearchQuery {
                text: Some("INV-9981".to_owned()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].id, "h1");

        // Unsafe FTS5 punctuation must not error.
        let safe = ApiHistoryStore::search(
            &conn,
            &HistorySearchQuery {
                text: Some(r#""upstream" OR (timeout:*) -nonexistent"#.to_owned()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(safe.is_empty());

        // Method + status range filter.
        let errs = ApiHistoryStore::search(
            &conn,
            &HistorySearchQuery {
                method: Some("post".to_owned()),
                status_min: Some(500),
                status_max: Some(599),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].id, "h2");
    }

    #[test]
    fn prune_enforces_limits_and_never_deletes_pinned() {
        let mut conn = mem_db();
        // Old pinned entry (45 days old, 600 bytes) — must NEVER be deleted!
        let mut pinned = sample_entry(
            "p1",
            "GET",
            "https://api.example.com/pinned",
            Some(200),
            "2026-11-10T00:00:00.000Z",
        );
        pinned.pinned = true;
        pinned.response_size_bytes = 600;
        ApiHistoryStore::insert(&mut conn, &pinned).unwrap();

        // Old unpinned entry (45 days old).
        let old = sample_entry(
            "u-old",
            "GET",
            "https://api.example.com/old",
            Some(200),
            "2026-11-10T00:00:00.000Z",
        );
        ApiHistoryStore::insert(&mut conn, &old).unwrap();

        // Two recent unpinned entries.
        let u1 = sample_entry(
            "u1",
            "GET",
            "https://api.example.com/1",
            Some(200),
            "2026-12-28T10:00:00.000Z",
        );
        let u2 = sample_entry(
            "u2",
            "GET",
            "https://api.example.com/2",
            Some(200),
            "2026-12-29T10:00:00.000Z",
        );
        ApiHistoryStore::insert(&mut conn, &u1).unwrap();
        ApiHistoryStore::insert(&mut conn, &u2).unwrap();

        // Policy: max_entries = 2, max_age_days = 30, max_bytes = 500 (pinned alone is 600 > 500!).
        let report = ApiHistoryStore::prune(
            &mut conn,
            &HistoryPrunePolicy {
                max_entries: 2,
                max_age_days: 30,
                max_bytes: 500,
            },
            "2026-12-29T12:00:00.000Z",
        )
        .unwrap();

        assert!(report.pinned_exceeds_budget);
        assert_eq!(report.pinned_bytes, 600);
        // All 3 unpinned entries pruned (1 by age, 2 by byte budget); pinned entry preserved!
        assert_eq!(report.deleted_count, 3);
        assert!(ApiHistoryStore::get(&conn, "p1").unwrap().is_some());
        assert!(ApiHistoryStore::get(&conn, "u-old").unwrap().is_none());
        assert!(ApiHistoryStore::get(&conn, "u1").unwrap().is_none());
        assert!(ApiHistoryStore::get(&conn, "u2").unwrap().is_none());
    }

    #[test]
    fn attach_verification_updates_column_only_and_unverified_rows_stay_none() {
        let mut conn = mem_db();
        let e1 = sample_entry(
            "v1",
            "POST",
            "https://api.example.com/pay",
            Some(200),
            "2026-12-30T01:00:00.000Z",
        );
        let e2 = sample_entry(
            "v2",
            "GET",
            "https://api.example.com/status",
            Some(200),
            "2026-12-30T01:01:00.000Z",
        );
        ApiHistoryStore::insert(&mut conn, &e1).unwrap();
        ApiHistoryStore::insert(&mut conn, &e2).unwrap();

        let payload = r#"{"schemaVersion":1,"verdict":"match","mode":"signatureOnly"}"#;
        assert!(ApiHistoryStore::attach_verification(&mut conn, "v1", payload).unwrap());
        assert!(!ApiHistoryStore::attach_verification(&mut conn, "missing", payload).unwrap());

        let loaded_v1 = ApiHistoryStore::get(&conn, "v1").unwrap().unwrap();
        assert_eq!(loaded_v1.verification_json.as_deref(), Some(payload));
        assert_eq!(loaded_v1.method, e1.method);
        assert_eq!(loaded_v1.url, e1.url);
        assert_eq!(loaded_v1.status, e1.status);
        assert_eq!(loaded_v1.raw_request_masked, e1.raw_request_masked);
        assert_eq!(loaded_v1.pinned, e1.pinned);

        let loaded_v2 = ApiHistoryStore::get(&conn, "v2").unwrap().unwrap();
        assert_eq!(loaded_v2.verification_json, None);

        let found = ApiHistoryStore::search(&conn, &HistorySearchQuery::default()).unwrap();
        assert_eq!(found.len(), 2);
        let found_v1 = found.iter().find(|r| r.id == "v1").unwrap();
        let found_v2 = found.iter().find(|r| r.id == "v2").unwrap();
        assert_eq!(found_v1.verification_json.as_deref(), Some(payload));
        assert_eq!(found_v2.verification_json, None);
    }
}
